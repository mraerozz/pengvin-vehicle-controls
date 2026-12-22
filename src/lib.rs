//! Native Vehicle Controls HUD & diegetic 3D car callouts for PengVIn (ABI v1.4).
//!
//! Queries live vehicle capabilities (convertible roof, nitrous, doors, seats, radio),
//! crash damage (broken headlights, blinkers, driver door, stuck roof), active states,
//! exact bone world positions, and live camera FOV. Press F7 (rebindable in
//! Pause -> Settings -> PengVIn -> Mods) to cycle: `2D HUD -> 3D Car -> Wheel HUD (Large) -> Off`.

mod render;
mod vehicle;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

use pengvin_mod::actions::{ActionId, KeyChord};
use pengvin_mod::config::ConfigId;
use pengvin_mod::input::VK_F7;
use pengvin_mod::overlay::Overlay;
use pengvin_mod::{Host, LogLevel, NativeMod, declare_mod};

use render::{SmoothAnchor, draw_card, draw_floating_3d, draw_wheel_large_card};
use vehicle::{
    Kind, SelectionTracker, VehicleCache, VehicleCaps, VehicleSnapshot, VehicleStatus,
    WheelTrigger, cycle_player_vehicle_headlights, headlight_state_label, poll_ui_context,
    query_vehicle,
};

const MODES: &[&str] = &["2D HUD", "3D Car", "Wheel HUD (Large)", "Off"];
const POSITIONS: &[&str] = &[
    "Right of Minimap",
    "Above Vehicle Card",
    "Bottom-Right",
    "Top-Right",
];

struct VehicleControlsMod {
    host: Host,
    base: usize,
    mode_cfg: AtomicU32,
    headlight_action_id: AtomicU32,
    headlight_cycle_req: AtomicBool,
    mode: AtomicU32,
    position: AtomicU32,
    opacity_bits: AtomicU64,
    scale_bits: AtomicU64,
    fov_bits: AtomicU64,
    hide_unavailable: AtomicBool,
    always_show: AtomicBool,
    cache: Mutex<VehicleCache>,
    snapshot: Mutex<Option<VehicleSnapshot>>,
    smooth_pos: Mutex<Vec<SmoothAnchor>>,
    sel_tracker: Mutex<SelectionTracker>,
}

impl VehicleControlsMod {
    fn headlight_key_label(&self) -> String {
        let id = self.headlight_action_id.load(Ordering::Acquire);
        if id != 0
            && let Some(raw) = self.host.actions_ext().format_binding(id)
        {
            let trimmed = raw.trim();
            if !trimmed.is_empty() && !trimmed.eq_ignore_ascii_case("unbound") {
                return trimmed.to_ascii_uppercase();
            }
        }
        "O".to_owned()
    }
}

impl NativeMod for VehicleControlsMod {
    const HAS_OVERLAY: bool = true;

    fn init(host: Host) -> Result<Self, String> {
        let base = host.title_base();
        host.log(
            LogLevel::Info,
            concat!(
                "vehicle-controls v",
                env!("CARGO_PKG_VERSION"),
                " initialized (F7 cycles mode)"
            ),
        );
        Ok(Self {
            host,
            base,
            mode_cfg: AtomicU32::new(0),
            headlight_action_id: AtomicU32::new(0),
            headlight_cycle_req: AtomicBool::new(false),
            mode: AtomicU32::new(0),
            position: AtomicU32::new(0),
            opacity_bits: AtomicU64::new(0.90_f64.to_bits()),
            scale_bits: AtomicU64::new(1.0_f64.to_bits()),
            fov_bits: AtomicU64::new(0.0_f64.to_bits()),
            hide_unavailable: AtomicBool::new(true),
            always_show: AtomicBool::new(false),
            cache: Mutex::new(VehicleCache::default()),
            snapshot: Mutex::new(None),
            smooth_pos: Mutex::new(Vec::new()),
            sel_tracker: Mutex::new(SelectionTracker::default()),
        })
    }

    fn register(&self, host: Host) -> Result<(), String> {
        let user = std::ptr::from_ref(self) as usize;
        let cfg = host.config();

        let mode_id = cfg
            .register_choice(
                "mode",
                "Display mode",
                "2D HUD card, 3D Car callouts, Wheel HUD (Large) only in Radio/Character/View menus, or Off.",
                MODES,
                0,
                Some(on_mode_change),
                user,
            )
            .ok_or_else(|| "failed to register 'mode'".to_owned())?;
        self.mode_cfg.store(mode_id, Ordering::Release);
        self.mode
            .store(cfg.get_choice(mode_id).min(3), Ordering::Release);

        let pos_id = cfg
            .register_choice(
                "position",
                "Position",
                "Where to anchor the 2D HUD card on screen.",
                POSITIONS,
                0,
                Some(on_position_change),
                user,
            )
            .ok_or_else(|| "failed to register 'position'".to_owned())?;
        self.position.store(
            cfg.get_choice(pos_id).min((POSITIONS.len() - 1) as u32),
            Ordering::Release,
        );

        let opacity_id = cfg
            .register_float(
                "opacity",
                "Opacity",
                "Translucent card and callout opacity.",
                0.90,
                0.25,
                1.0,
                0.05,
                Some(on_opacity_change),
                user,
            )
            .ok_or_else(|| "failed to register 'opacity'".to_owned())?;
        self.opacity_bits
            .store(cfg.get_float(opacity_id).to_bits(), Ordering::Release);

        let scale_id = cfg
            .register_float(
                "scale",
                "Scale",
                "Adjusts HUD card and 3D callout size.",
                1.0,
                0.7,
                1.6,
                0.05,
                Some(on_scale_change),
                user,
            )
            .ok_or_else(|| "failed to register 'scale'".to_owned())?;
        self.scale_bits
            .store(cfg.get_float(scale_id).to_bits(), Ordering::Release);

        let fov_id = cfg
            .register_float(
                "fov_deg",
                "3D FOV (deg)",
                "3D camera FOV override (0 = Auto live game FOV).",
                0.0,
                0.0,
                95.0,
                1.0,
                Some(on_fov_change),
                user,
            )
            .ok_or_else(|| "failed to register 'fov_deg'".to_owned())?;
        self.fov_bits
            .store(cfg.get_float(fov_id).to_bits(), Ordering::Release);

        let hide_id = cfg
            .register_bool(
                "hide_unavailable",
                "Hide unavailable controls",
                "Hides roof, nitrous, door, radio, or seat controls that the current vehicle lacks.",
                true,
                Some(on_hide_unavailable_change),
                user,
            )
            .ok_or_else(|| "failed to register 'hide_unavailable'".to_owned())?;
        self.hide_unavailable
            .store(cfg.get_bool(hide_id), Ordering::Release);

        let always_id = cfg
            .register_bool(
                "always_show",
                "Always show (preview on foot)",
                "Shows the 2D HUD card even when not inside a vehicle.",
                false,
                Some(on_always_change),
                user,
            )
            .ok_or_else(|| "failed to register 'always_show'".to_owned())?;
        self.always_show
            .store(cfg.get_bool(always_id), Ordering::Release);

        host.actions()
            .action("cycle_mode", "Cycle Vehicle Controls Mode")
            .description("Cycles 2D HUD -> 3D Car -> Wheel HUD (Large) -> Off.")
            .default_key(KeyChord::new(VK_F7, 0))
            .on_trigger(on_cycle_mode, user)
            .ok_or_else(|| "failed to register 'cycle_mode' action".to_owned())?;

        let hl_id = host
            .actions()
            .action("cycle_headlights", "Cycle Headlights")
            .description(
                "Optional direct headlight cycler (Off -> Low -> High). Unbound by default to avoid clashing with PengVIn's built-in O bind; bind here if desired.",
            )
            .consume(true)
            .on_trigger(on_cycle_headlights, user)
            .ok_or_else(|| "failed to register 'cycle_headlights' action".to_owned())?;
        self.headlight_action_id.store(hl_id, Ordering::Release);

        Ok(())
    }

    fn tick(&self, _frame: u32, _dt: f64, player_ready: bool) {
        if player_ready && self.headlight_cycle_req.swap(false, Ordering::AcqRel)
            && let Some((prev, after)) = cycle_player_vehicle_headlights(self.host.natives())
        {
            let lbl = headlight_state_label(after);
            self.host.log(
                LogLevel::Info,
                &format!("headlights cycled: {prev} -> {after} ({lbl})"),
            );
            self.host.toast(&format!("Headlights: {lbl}"), 1100);
        }
        if !player_ready || self.mode.load(Ordering::Acquire) == 3 {
            let mut snap = self.snapshot.lock().unwrap_or_else(|e| e.into_inner());
            if snap.is_some() {
                *snap = None;
                self.cache.lock().unwrap_or_else(|e| e.into_inner()).clear();
                self.smooth_pos
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .clear();
                self.sel_tracker
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .clear();
            }
            return;
        }
        let hide_unavail = self.hide_unavailable.load(Ordering::Acquire);
        let (next, log_line) = {
            let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
            query_vehicle(
                self.host.natives(),
                self.host.memory(),
                self.base,
                &mut cache,
                hide_unavail,
            )
        };
        if let Some(msg) = log_line {
            self.host.log(LogLevel::Info, &msg);
        }
        let mut guard = self.snapshot.lock().unwrap_or_else(|e| e.into_inner());
        if next.is_none() && guard.is_some() {
            self.smooth_pos
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clear();
            self.sel_tracker
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clear();
        }
        *guard = next;
    }

    fn overlay(&self, surface: &Overlay) {
        let mode = self.mode.load(Ordering::Acquire);
        if mode == 3 {
            return;
        }
        let snap = self
            .snapshot
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let in_aircraft = snap
            .as_ref()
            .is_some_and(|s| s.caps.kind == Kind::Aircraft);
        let ui_ctx = {
            let mut tracker = self.sel_tracker.lock().unwrap_or_else(|e| e.into_inner());
            poll_ui_context(
                self.host.memory(),
                self.base,
                self.host.input(),
                self.host.input_ext().focus_held(),
                in_aircraft,
                &mut tracker,
            )
        };
        if ui_ctx.in_pause_or_map {
            return;
        }

        let always = self.always_show.load(Ordering::Acquire);
        let hide_unavail = self.hide_unavailable.load(Ordering::Acquire);
        let alpha = (f64::from_bits(self.opacity_bits.load(Ordering::Acquire)) as f32)
            .clamp(0.25, 1.0);
        let ui_scale = (f64::from_bits(self.scale_bits.load(Ordering::Acquire)) as f32)
            * (surface.height / 1440.0).clamp(0.65, 1.5);
        let position = self.position.load(Ordering::Acquire);
        let hl_key = self.headlight_key_label();

        match mode {
            0 => {
                let (caps, status) = match &snap {
                    Some(s) => (s.caps, s.status),
                    None if always => (VehicleCaps::default(), VehicleStatus::default()),
                    None => return,
                };
                draw_card(surface, caps, status, position, hide_unavail, alpha, ui_scale, &hl_key);
            }
            1 => {
                let Some(s) = snap else {
                    if always {
                        draw_card(
                            surface,
                            VehicleCaps::default(),
                            VehicleStatus::default(),
                            position,
                            hide_unavail,
                            alpha,
                            ui_scale,
                            &hl_key,
                        );
                    }
                    return;
                };
                let fov_override = f64::from_bits(self.fov_bits.load(Ordering::Acquire)) as f32;
                let mut smooth = self.smooth_pos.lock().unwrap_or_else(|e| e.into_inner());
                draw_floating_3d(
                    surface,
                    &s,
                    fov_override,
                    hide_unavail,
                    alpha,
                    ui_scale,
                    &mut smooth,
                    &hl_key,
                );
            }
            2 => {
                if let Some(trigger) = ui_ctx.trigger() {
                    let (caps, status) = match &snap {
                        Some(s) => (s.caps, s.status),
                        None if always => (VehicleCaps::default(), VehicleStatus::default()),
                        None => return,
                    };
                    draw_wheel_large_card(
                        surface,
                        caps,
                        status,
                        hide_unavail,
                        alpha,
                        ui_scale,
                        trigger,
                        &hl_key,
                    );
                } else if snap.is_none() && always {
                    draw_wheel_large_card(
                        surface,
                        VehicleCaps::default(),
                        VehicleStatus::default(),
                        hide_unavail,
                        alpha,
                        ui_scale,
                        WheelTrigger::Preview,
                        &hl_key,
                    );
                }
            }
            _ => {}
        }
    }

    fn shutdown(&self) {
        self.host.log(LogLevel::Info, "vehicle-controls stopped");
    }
}

extern "C" fn on_mode_change(user: usize, _id: ConfigId, index: u32) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let m = unsafe { &*(user as *const VehicleControlsMod) };
        m.mode.store(index.min(3), Ordering::Release);
        m.smooth_pos
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
        m.sel_tracker
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
    }));
}

extern "C" fn on_position_change(user: usize, _id: ConfigId, index: u32) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let m = unsafe { &*(user as *const VehicleControlsMod) };
        m.position
            .store(index.min((POSITIONS.len() - 1) as u32), Ordering::Release);
    }));
}

extern "C" fn on_opacity_change(user: usize, _id: ConfigId, value: f64) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let m = unsafe { &*(user as *const VehicleControlsMod) };
        m.opacity_bits.store(value.to_bits(), Ordering::Release);
    }));
}

extern "C" fn on_scale_change(user: usize, _id: ConfigId, value: f64) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let m = unsafe { &*(user as *const VehicleControlsMod) };
        m.scale_bits.store(value.to_bits(), Ordering::Release);
    }));
}

extern "C" fn on_fov_change(user: usize, _id: ConfigId, value: f64) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let m = unsafe { &*(user as *const VehicleControlsMod) };
        m.fov_bits.store(value.to_bits(), Ordering::Release);
    }));
}

extern "C" fn on_hide_unavailable_change(user: usize, _id: ConfigId, value: bool) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let m = unsafe { &*(user as *const VehicleControlsMod) };
        m.hide_unavailable.store(value, Ordering::Release);
    }));
}

extern "C" fn on_always_change(user: usize, _id: ConfigId, value: bool) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let m = unsafe { &*(user as *const VehicleControlsMod) };
        m.always_show.store(value, Ordering::Release);
    }));
}

extern "C" fn on_cycle_mode(user: usize, _id: ActionId) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let m = unsafe { &*(user as *const VehicleControlsMod) };
        let next = (m.mode.load(Ordering::Acquire) + 1) % 4;
        m.mode.store(next, Ordering::Release);
        let cfg_id = m.mode_cfg.load(Ordering::Acquire);
        m.host.config().set_choice(cfg_id, next);
        m.smooth_pos
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
        m.sel_tracker
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
        let label = match next {
            0 => "2D HUD",
            1 => "3D Car",
            2 => "Wheel HUD (Large)",
            _ => "Off",
        };
        m.host.toast(&format!("Vehicle Controls: {label}"), 1600);
    }));
}

extern "C" fn on_cycle_headlights(user: usize, _id: ActionId) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let m = unsafe { &*(user as *const VehicleControlsMod) };
        m.headlight_cycle_req.store(true, Ordering::Release);
    }));
}

declare_mod!(VehicleControlsMod);

#[cfg(test)]
mod tests {
    use super::*;
    use render::{
        ControlStatus, RowKey, ScreenRect, build_2d_rows, card_origin, headlights_status,
        resolve_anchor_style, resolve_overlaps, wheel_card_origin,
    };
    use vehicle::{
        ActionFlags, AnchorId, KeySnapshot, camera_axes, car_local_to_world, evaluate_ui_context,
        joaat, pack_vec3, project_world_to_screen, unpack_vec3,
    };
    use std::time::{Duration, Instant};

    #[test]
    fn car_local_projects_forward_to_center() {
        let car = [100.0, 200.0, 1.0];
        let cam = [100.0, 192.0, 3.0];
        let axes = camera_axes([-0.1, 0.0, 0.0]);
        let pt = car_local_to_world(car, 0.0, [0.0, 2.5, 0.5]);
        let (sx, sy, z) = project_world_to_screen(pt, cam, axes, 50.0, 3440.0, 1440.0).unwrap();
        assert!((sx - 1720.0).abs() < 2.0, "sx={sx}");
        assert!(sy > 0.0 && sy < 1440.0, "sy={sy}");
        assert!(z > 8.0, "z={z}");
    }

    #[test]
    fn car_local_rotates_with_heading() {
        let p = car_local_to_world([0.0, 0.0, 0.0], std::f32::consts::FRAC_PI_2, [0.0, 2.0, 0.0]);
        assert!((p[0] - (-2.0)).abs() < 1e-4 && p[1].abs() < 1e-4);
    }

    #[test]
    fn point_behind_camera_returns_none() {
        let axes = camera_axes([0.0, 0.0, 0.0]);
        assert!(
            project_world_to_screen(
                [0.0, -5.0, 0.0],
                [0.0, 0.0, 0.0],
                axes,
                50.0,
                1920.0,
                1080.0
            )
            .is_none()
        );
    }

    #[test]
    fn right_of_minimap_origin_clears_minimap_and_bottom() {
        let (x, y) = card_origin(0, 3440.0, 1440.0, 480.0, 259.0, 1.0);
        assert!(x > 600.0, "x={x}");
        assert!((y - (1440.0 - 259.0 - 36.0)).abs() < 0.01, "y={y}");
    }

    #[test]
    fn joaat_matches_known_vehicle_bones() {
        assert_eq!(joaat("headlight_l"), 0x8f40_3980);
        assert_eq!(joaat("indicator_rf"), 0x7a48_b711);
        assert_eq!(joaat("door_dside_f"), 0x6801_c9cc);
    }

    #[test]
    fn pack_unpack_vec3_round_trips() {
        let v = [-1.25, 3.5, 0.75];
        assert_eq!(unpack_vec3(pack_vec3(v)), v);
    }

    #[test]
    fn overlap_solver_separates_colliding_rects_inside_bounds() {
        let mut rects = [
            ScreenRect { x: 100.0, y: 100.0, w: 140.0, h: 28.0 },
            ScreenRect { x: 110.0, y: 106.0, w: 140.0, h: 28.0 },
        ];
        resolve_overlaps(&mut rects, 1920.0, 1080.0, 8.0, 16.0);
        let a = rects[0];
        let b = rects[1];
        let overlap_y = (a.y + a.h).min(b.y + b.h) - a.y.max(b.y);
        let overlap_x = (a.x + a.w).min(b.x + b.w) - a.x.max(b.x);
        assert!(overlap_y <= 0.0 || overlap_x <= 0.0, "still overlapping: {a:?} {b:?}");
        for r in rects {
            assert!(r.x >= 16.0 && r.y >= 16.0 && r.x + r.w <= 1904.0 && r.y + r.h <= 1064.0);
        }
    }

    #[test]
    fn capabilities_and_damage_states_update_controls() {
        let caps = VehicleCaps {
            is_convertible: false,
            has_nitrous: false,
            has_driver_door: true,
            ..VehicleCaps::default()
        };
        let st_one_hl = VehicleStatus {
            right_headlight_broken: true,
            right_blinker_broken: true,
            ..VehicleStatus::default()
        };
        let (_, left, right) = build_2d_rows(caps, st_one_hl, true, "O");
        assert!(!right.iter().any(|r| r.label == "Convertible Roof"));
        assert!(!left.iter().any(|r| r.label == "Boost / Nitro"));
        assert_eq!(headlights_status(st_one_hl), ControlStatus::Warning("1 OUT"));
        assert_eq!(
            resolve_anchor_style(AnchorId::RightBlinker, caps, st_one_hl, "O").2,
            ControlStatus::Broken("OUT")
        );
        assert_eq!(
            resolve_anchor_style(AnchorId::LeftBlinker, caps, st_one_hl, "O").2,
            ControlStatus::Normal
        );

        let st_both_hl = VehicleStatus {
            left_headlight_broken: true,
            right_headlight_broken: true,
            ..VehicleStatus::default()
        };
        assert_eq!(headlights_status(st_both_hl), ControlStatus::Broken("OUT"));

        // Verify corrected keybinds, dynamic headlight label, and seat count visibility.
        let has_single = |rows: &[render::CardRow<'_>], key: &str, label: &str| {
            rows.iter()
                .any(|r| r.label == label && matches!(r.key, RowKey::Single(k) if k == key))
        };
        assert!(has_single(&right, "O", "Headlights"));
        assert!(has_single(&right, "HOLD/TAP X", "Radio Wheel / Off"));
        assert!(has_single(&right, "X + Q / E", "Radio Station"));
        assert!(has_single(&right, "X + PGUP/DN", "Radio Track"));
        assert!(has_single(&right, "H", "Change Seat"));

        // Rebound headlight key propagates to HUD & 3D anchor.
        let (_, _, right_rebound) = build_2d_rows(caps, st_one_hl, true, "L");
        assert!(has_single(&right_rebound, "L", "Headlights"));
        assert_eq!(resolve_anchor_style(AnchorId::Headlights, caps, st_one_hl, "L").0, "L");
        assert_eq!(vehicle::next_headlight_state(0), 1);
        assert_eq!(vehicle::next_headlight_state(1), 2);
        assert_eq!(vehicle::next_headlight_state(2), 0);
        assert_eq!(vehicle::next_headlight_state(3), 0);
    }

    #[test]
    fn ui_context_hides_in_pause_and_detects_wheels() {
        let t0 = Instant::now();
        let mut tr = SelectionTracker::default();
        let none = KeySnapshot::default();

        // Pause menu hides everything.
        let pause = ActionFlags {
            play_on: false,
            menu_on: true,
            ..ActionFlags::default()
        };
        let ctx = evaluate_ui_context(pause, none, 0, false, false, t0, &mut tr);
        assert!(ctx.in_pause_or_map);
        assert_eq!(ctx.trigger(), None);

        // Driving with a menu action active does NOT false-trigger pause.
        let driving = ActionFlags {
            play_on: true,
            menu_on: true,
            ..ActionFlags::default()
        };
        let ctx = evaluate_ui_context(driving, none, 0, false, false, t0, &mut tr);
        assert!(!ctx.in_pause_or_map);
        assert_eq!(ctx.trigger(), None);

        // Hold X >= 120 ms opens Radio Wheel.
        let x_key = KeySnapshot { x_down: true, ..none };
        assert!(!evaluate_ui_context(driving, x_key, 0, false, false, t0, &mut tr).in_radio_wheel);
        let ctx = evaluate_ui_context(
            driving,
            x_key,
            0,
            false,
            false,
            t0 + Duration::from_millis(140),
            &mut tr,
        );
        assert!(ctx.in_radio_wheel);
        assert_eq!(ctx.trigger(), Some(WheelTrigger::RadioWheel));

        // Hold Tab >= 80 ms opens Weapon Wheel.
        let tab_key = KeySnapshot { tab_down: true, ..none };
        let _ = evaluate_ui_context(driving, tab_key, 0, false, false, t0 + Duration::from_millis(150), &mut tr);
        let ctx = evaluate_ui_context(driving, tab_key, 0, false, false, t0 + Duration::from_millis(240), &mut tr);
        assert!(ctx.in_weapon_wheel);
        assert_eq!(ctx.trigger(), Some(WheelTrigger::WeaponWheel));

        // Hold Right Arrow >= 80 ms opens Right-Arrow / Character-Context menu.
        let right_key = KeySnapshot { right_down: true, ..none };
        let _ = evaluate_ui_context(driving, right_key, 0, false, false, t0 + Duration::from_millis(260), &mut tr);
        let ctx = evaluate_ui_context(driving, right_key, 0, false, false, t0 + Duration::from_millis(350), &mut tr);
        assert!(ctx.in_char_swap);
        assert_eq!(ctx.trigger(), Some(WheelTrigger::CharSwap));

        // Hold Down Arrow >= 80 ms opens Down-Arrow / View menu.
        let down_key = KeySnapshot { down_down: true, ..none };
        let _ = evaluate_ui_context(driving, down_key, 0, false, false, t0 + Duration::from_millis(370), &mut tr);
        let ctx = evaluate_ui_context(driving, down_key, 0, false, false, t0 + Duration::from_millis(460), &mut tr);
        assert!(ctx.in_view_select);
        assert_eq!(ctx.trigger(), Some(WheelTrigger::ViewMenu));

        // Tap Alt (< 250 ms) latches Character Swap; Esc dismisses it.
        let alt = KeySnapshot { alt_down: true, ..none };
        let ctx = evaluate_ui_context(driving, alt, 0, false, false, t0 + Duration::from_millis(500), &mut tr);
        assert!(ctx.in_char_swap);
        assert_eq!(ctx.trigger(), Some(WheelTrigger::CharSwap));
        let ctx = evaluate_ui_context(driving, none, 0, false, false, t0 + Duration::from_millis(620), &mut tr);
        assert!(ctx.in_char_swap, "Alt tap should latch open");
        let esc = KeySnapshot { dismiss_down: true, ..none };
        let ctx = evaluate_ui_context(driving, esc, 0, false, false, t0 + Duration::from_millis(700), &mut tr);
        assert!(!ctx.in_char_swap, "dismiss key should close latched panel");

        // Hold Z >= 80 ms triggers View Menu in cars, NOT in aircraft.
        let z_key = KeySnapshot { z_down: true, ..none };
        let _ = evaluate_ui_context(driving, z_key, 0, false, false, t0 + Duration::from_millis(800), &mut tr);
        let ctx = evaluate_ui_context(driving, z_key, 0, false, false, t0 + Duration::from_millis(900), &mut tr);
        assert!(ctx.in_view_select);
        assert_eq!(ctx.trigger(), Some(WheelTrigger::ViewMenu));
        let ctx_air = evaluate_ui_context(driving, z_key, 0, true, false, t0 + Duration::from_millis(950), &mut tr);
        assert!(!ctx_air.in_view_select);
    }

    #[test]
    fn wheel_card_origin_avoids_each_menu_region() {
        // Radio carousel is at top-center -> card sits at bottom-center.
        let (rx, ry) = wheel_card_origin(WheelTrigger::RadioWheel, 3440.0, 1440.0, 680.0, 340.0, 1.32);
        assert!((rx - (3440.0 - 680.0) * 0.5).abs() < 0.01);
        assert!(ry > 900.0, "radio card should sit in lower half: y={ry}");

        // Weapon wheel is dead-center -> card sits on right-center.
        let (wx, wy) = wheel_card_origin(WheelTrigger::WeaponWheel, 3440.0, 1440.0, 680.0, 340.0, 1.32);
        assert!(wx > 2500.0, "weapon wheel card should sit on right: x={wx}");
        assert!((wy - (1440.0 - 340.0) * 0.5).abs() < 0.01);

        // View / Character panels sit at bottom corners -> card sits at top-center.
        let (vx, vy) = wheel_card_origin(WheelTrigger::ViewMenu, 3440.0, 1440.0, 680.0, 340.0, 1.32);
        assert!((vx - (3440.0 - 680.0) * 0.5).abs() < 0.01);
        assert!(vy >= 16.0 && vy < 120.0);
    }
}
