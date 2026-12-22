//! Verified 1.0.2.1 vehicle native queries, bone caching, and 3D world projection math.

use std::time::{Duration, Instant};

use pengvin_mod::hooks::{Memory, Natives};
use pengvin_mod::input::{
    Input, PAD_DPAD_DOWN, PAD_DPAD_LEFT, PAD_DPAD_RIGHT, VK_DOWN, VK_E, VK_ESCAPE, VK_HOME,
    VK_LEFT, VK_LMENU, VK_MENU, VK_RETURN, VK_RIGHT, VK_RMENU, VK_SPACE, VK_T, VK_TAB, VK_X, VK_Z,
};

// Verified input-action table RVAs and hashes (matching PengVIn RICO & menu-mouse).
const ACTION_COUNT_RVA: usize = 0xab7_7bd4;
const ACTION_ARRAY_RVA: usize = 0xab7_7bd8;
const ACTION_STRIDE: usize = 0x160;
const ACTION_MAX: usize = 0x4000;

const PLAY_ACTIONS: [u32; 6] = [
    0x8fd0_15d8, // INPUT_MOVE_UP_ONLY
    joaat("INPUT_VEH_ACCELERATE"),
    joaat("INPUT_VEH_CAR_ACCELERATE"),
    joaat("INPUT_VEH_BOAT_ACCELERATE"),
    joaat("INPUT_VEH_FLY_THROTTLE_UP"),
    joaat("INPUT_VEH_PLANE_THROTTLE_UP"),
];
const MAP_ACTIONS: [u32; 2] = [0x6140_af6c, 0x8ddd_c16e];
const WHEEL_ACTIONS: [u32; 4] = [0xe71f_89b8, 0x93d6_723f, 0x77e5_6fb3, 0x7bf4_4e8b];
const WEAPON_WHEEL_TAB_ACTION: u32 = 0x7bf4_4e8b;
const RADIO_TRACK_ACTIONS: [u32; 2] = [0x69cf_4b1f, 0x7e8d_b55c];
const VIEW_SELECT_ACTIONS: [u32; 3] = [0x098c_0832, 0x088c_f0eb, 0x7358_e790];
const MENU_ACTIONS: [u32; 9] = [
    joaat("INPUT_FRONTEND_ACCEPT"),
    joaat("INPUT_FRONTEND_CANCEL"),
    joaat("INPUT_FRONTEND_UP"),
    joaat("INPUT_FRONTEND_DOWN"),
    joaat("INPUT_GAME_MENU_ACCEPT"),
    joaat("INPUT_GAME_MENU_CANCEL"),
    joaat("INPUT_GAME_MENU_UP"),
    joaat("INPUT_GAME_MENU_DOWN"),
    joaat("INPUT_CURSOR_ACCEPT"),
];

// Diagnostic action hashes logged on vehicle entry.
const ACT_VEH_HEADLIGHT: u32 = 0xf130_1666;
const ACT_VEH_HEADLIGHT_NEXT: u32 = 0xde54_e22b;
const ACT_VEH_ROOF: u32 = 0x3e7c_f9a4;
const ACT_VEH_SHUFFLE: u32 = 0xc708_3798;
const ACT_VEH_NEXT_RADIO: u32 = 0x22e0_f7e7;

const RADIO_HOLD_DURATION: Duration = Duration::from_millis(120);
const WEAPON_HOLD_DURATION: Duration = Duration::from_millis(80);
const VIEW_HOLD_DURATION: Duration = Duration::from_millis(80);
const RIGHT_HOLD_DURATION: Duration = Duration::from_millis(80);
const CHAR_TAP_DURATION: Duration = Duration::from_millis(250);
const PAD_CHAR_HOLD_DURATION: Duration = Duration::from_millis(160);

// Core pose & camera (verified build 1.0.2.1).
const H_PLAYER_PED_ID: u64 = 0x6471_F11F_F69D_8A77;
const H_GET_VEHICLE_PED_IS_USING: u64 = 0xE5D1_5782_9F6B_52FE;
const H_GET_ENTITY_COORDS: u64 = 0x6C66_0BB2_5792_A0F9;
const H_GET_ENTITY_HEADING: u64 = 0x91D0_AAF8_3DCF_226A;
const H_GET_ENTITY_MODEL: u64 = 0x6DEF_2C9A_2589_560C;
const H_GET_OFFSET_FROM_ENTITY_IN_WORLD_COORDS: u64 = 0x4F1E_D7B7_E766_0CD7;
const H_GET_FINAL_RENDERED_CAM_COORD: u64 = 0x13D4_BE90_ACAD_1FDA;
const H_GET_FINAL_RENDERED_CAM_ROT: u64 = 0x7A22_D935_9FD9_7A42;
const H_GET_FINAL_RENDERED_CAM_FOV: u64 = 0xE1AF_7095_FB50_8868;

// Vehicle kind.
const H_IS_THIS_MODEL_A_HELI: u64 = 0x6241_EB3F_464A_92E9;
const H_IS_THIS_MODEL_A_PLANE: u64 = 0x5350_7852_9427_C5E3;
const H_IS_THIS_MODEL_A_BIKE: u64 = 0xDEDA_3388_8CCE_42E0;
const H_IS_THIS_MODEL_A_BICYCLE: u64 = 0xD7CA_5AE9_D45F_5198;
const H_IS_THIS_MODEL_A_QUADBIKE: u64 = 0xEAFC_EB0E_8164_EABF;
const H_IS_THIS_MODEL_A_BOAT: u64 = 0xA48B_C4EA_8663_0383;

// Capabilities.
const H_IS_VEHICLE_A_CONVERTIBLE: u64 = 0x4393_C2F1_8484_220C;
const H_GET_CONVERTIBLE_ROOF_STATE: u64 = 0xB0FD_0B99_6326_BA85;
const H_HAS_NITROUS: u64 = 0xCAC4_3A3D_F623_52DD;
const H_DOES_VEHICLE_HAVE_DOOR: u64 = 0x668E_1BDB_C2DA_5019;
const H_GET_VEHICLE_MODEL_NUMBER_OF_SEATS: u64 = 0x00C5_E83C_65A8_78C9;
const H_DOES_PLAYER_VEH_HAVE_RADIO: u64 = 0x0045_375E_EF69_681D;

// Live crash damage & active states.
const H_GET_IS_LEFT_HEADLIGHT_DAMAGED: u64 = 0x91C3_DD27_4DB2_3C2B;
const H_GET_IS_RIGHT_HEADLIGHT_DAMAGED: u64 = 0xBC95_6B2B_F731_79A5;
const H_IS_VEHICLE_DOOR_BROKEN: u64 = 0xFD52_CBFD_1686_44A9;
const H_IS_NITROUS_ACTIVE: u64 = 0x6A3A_984C_13B3_B0E7;
const H_IS_VEHICLE_HANDBRAKE_ON: u64 = 0x2BDA_CD95_9D42_23F0;
const H_GET_LIGHTS_STATE: u64 = 0x67AB_7A08_3869_3A63;
const H_GET_HEADLIGHT_STATE: u64 = 0x869C_1F48_18C6_90F1;
const H_SET_HEADLIGHT_STATE_OF_VEHICLE: u64 = 0x4F5D_183C_846C_FE99;

// Light hashes extracted from SET_VEHICLE_INDICATOR_LIGHTS (0x4A9D340).
const LIGHT_IND_LEFT: u64 = 0xE91D_4563;
const LIGHT_IND_RIGHT: u64 = 0xF9C8_D7FC;

// Bones.
const H_GET_ENTITY_BONE_INDEX_BY_NAME: u64 = 0x3893_EDB1_4535_7016;
const H_GET_WORLD_POSITION_OF_ENTITY_BONE: u64 = 0xCB97_E35A_7D30_5AF1;
const H_IS_FRAGMENT_BONE_BROKEN: u64 = 0xD336_C479_8690_C1D2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Car,
    Bike,
    Boat,
    Aircraft,
}

#[derive(Clone, Copy, Debug)]
pub struct VehicleCaps {
    pub kind: Kind,
    pub model: u32,
    pub is_convertible: bool,
    pub has_nitrous: bool,
    pub has_driver_door: bool,
    pub seat_count: u32,
    pub has_radio: bool,
}

impl Default for VehicleCaps {
    fn default() -> Self {
        Self {
            kind: Kind::Car,
            model: 0,
            is_convertible: false,
            has_nitrous: false,
            has_driver_door: true,
            seat_count: 4,
            has_radio: true,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct VehicleStatus {
    pub left_headlight_broken: bool,
    pub right_headlight_broken: bool,
    pub left_blinker_broken: bool,
    pub right_blinker_broken: bool,
    pub driver_door_broken: bool,
    pub roof_state: u32,
    pub roof_broken: bool,
    pub headlight_state: u32,
    pub headlights_on: bool,
    pub left_blinker_on: bool,
    pub right_blinker_on: bool,
    pub nitrous_active: bool,
    pub handbrake_on: bool,
}

impl VehicleStatus {
    pub fn broken_count(self, caps: VehicleCaps) -> usize {
        let mut n = 0usize;
        if self.left_headlight_broken && self.right_headlight_broken {
            n += 1;
        }
        if self.left_blinker_broken {
            n += 1;
        }
        if self.right_blinker_broken {
            n += 1;
        }
        if caps.has_driver_door && self.driver_door_broken {
            n += 1;
        }
        if caps.is_convertible && self.roof_broken {
            n += 1;
        }
        n
    }
}

#[derive(Clone, Copy, Debug)]
pub struct BoneIds {
    pub headlight_l: i32,
    pub headlight_r: i32,
    pub indicator_lf: i32,
    pub indicator_rf: i32,
    pub indicator_lr: i32,
    pub indicator_rr: i32,
    pub taillight_l: i32,
    pub taillight_r: i32,
    pub door_dside_f: i32,
    pub roof: i32,
    pub exhaust: i32,
    pub wheel_rr: i32,
}

impl Default for BoneIds {
    fn default() -> Self {
        Self {
            headlight_l: -1,
            headlight_r: -1,
            indicator_lf: -1,
            indicator_rf: -1,
            indicator_lr: -1,
            indicator_rr: -1,
            taillight_l: -1,
            taillight_r: -1,
            door_dside_f: -1,
            roof: -1,
            exhaust: -1,
            wheel_rr: -1,
        }
    }
}

impl BoneIds {
    pub fn resolved_summary(self) -> (i32, i32, i32, i32, i32) {
        (
            self.headlight_l,
            self.headlight_r,
            self.indicator_lf,
            self.door_dside_f,
            self.roof,
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnchorId {
    Headlights,
    Roof,
    LeftBlinker,
    RightBlinker,
    Boost,
    DoorHit,
    Exit,
    Handbrake,
    Radio,
    Throttle,
    Pitch,
    Roll,
    Yaw,
}

#[derive(Clone, Copy, Debug)]
pub struct ResolvedAnchor {
    pub id: AnchorId,
    pub part_world: [f32; 3],
    pub badge_world: [f32; 3],
    pub fallback: (f32, f32),
}

#[derive(Clone, Debug)]
pub struct VehicleSnapshot {
    pub caps: VehicleCaps,
    pub status: VehicleStatus,
    pub car_pos: [f32; 3],
    pub cam_pos: [f32; 3],
    /// `[up, right, forward]`
    pub cam_axes: [[f32; 3]; 3],
    pub cam_fov_deg: f32,
    pub anchors: Vec<ResolvedAnchor>,
}

#[derive(Default)]
pub struct VehicleCache {
    veh: [u64; 2],
    pub caps: VehicleCaps,
    pub bones: BoneIds,
    pub status: VehicleStatus,
    tick_counter: u32,
    logs_emitted: u32,
}

impl VehicleCache {
    pub fn clear(&mut self) {
        self.veh = [0, 0];
        self.tick_counter = 0;
        self.status = VehicleStatus::default();
        self.bones = BoneIds::default();
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ActionFlags {
    pub play_on: bool,
    pub menu_on: bool,
    pub map_on: bool,
    pub wheel_on: bool,
    pub weapon_wheel_tab_on: bool,
    pub radio_track_on: bool,
    pub view_select_on: bool,
    pub veh_headlight_on: bool,
    pub veh_headlight_next_on: bool,
    pub veh_roof_on: bool,
    pub veh_shuffle_on: bool,
    pub veh_next_radio_on: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KeySnapshot {
    pub x_down: bool,
    pub z_down: bool,
    pub alt_down: bool,
    pub tab_down: bool,
    pub left_down: bool,
    pub right_down: bool,
    pub down_down: bool,
    pub home_down: bool,
    pub rmb_down: bool,
    pub dismiss_down: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WheelTrigger {
    RadioWheel,
    WeaponWheel,
    CharSwap,
    ViewMenu,
    Preview,
}

impl WheelTrigger {
    pub fn label(self) -> &'static str {
        match self {
            Self::RadioWheel => "RADIO WHEEL",
            Self::WeaponWheel => "WEAPON WHEEL",
            Self::CharSwap => "CHARACTER / CONTEXT",
            Self::ViewMenu => "VIEW MENU",
            Self::Preview => "PREVIEW",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UiContext {
    pub in_pause_or_map: bool,
    pub in_radio_wheel: bool,
    pub in_weapon_wheel: bool,
    pub in_char_swap: bool,
    pub in_view_select: bool,
}

impl UiContext {
    pub fn trigger(self) -> Option<WheelTrigger> {
        if self.in_weapon_wheel {
            Some(WheelTrigger::WeaponWheel)
        } else if self.in_radio_wheel {
            Some(WheelTrigger::RadioWheel)
        } else if self.in_char_swap {
            Some(WheelTrigger::CharSwap)
        } else if self.in_view_select {
            Some(WheelTrigger::ViewMenu)
        } else {
            None
        }
    }
}

#[derive(Default)]
pub struct SelectionTracker {
    x_down_since: Option<Instant>,
    z_down_since: Option<Instant>,
    tab_down_since: Option<Instant>,
    left_down_since: Option<Instant>,
    right_down_since: Option<Instant>,
    down_down_since: Option<Instant>,
    home_down_since: Option<Instant>,
    alt_down_since: Option<Instant>,
    alt_was_down: bool,
    alt_other_key: bool,
    char_latched: bool,
    dpad_left_since: Option<Instant>,
    dpad_right_since: Option<Instant>,
    dpad_down_since: Option<Instant>,
}

impl SelectionTracker {
    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

fn read_u32(mem: Memory, addr: usize) -> Option<u32> {
    if addr < 0x10000 {
        return None;
    }
    // SAFETY: guarded by host memory read.
    unsafe { mem.read_val::<u32>(addr) }
}

fn read_usize(mem: Memory, addr: usize) -> Option<usize> {
    if addr < 0x10000 {
        return None;
    }
    unsafe { mem.read_val::<u64>(addr) }.map(|v| v as usize)
}

pub fn read_action_flags(mem: Memory, base: usize) -> ActionFlags {
    let mut flags = ActionFlags::default();
    if base == 0 {
        return flags;
    }
    let Some(count) = read_u32(mem, base + ACTION_COUNT_RVA) else {
        return flags;
    };
    let Some(array) = read_usize(mem, base + ACTION_ARRAY_RVA) else {
        return flags;
    };
    if array < 0x10000 {
        return flags;
    }
    let count = (count as usize).min(ACTION_MAX);
    for i in 0..count {
        let entry = array + i * ACTION_STRIDE;
        let Some(state) = read_u32(mem, entry + 0x158) else {
            break;
        };
        if state & 2 == 0 {
            continue;
        }
        let Some(hash) = read_u32(mem, entry + 0x128) else {
            break;
        };
        if PLAY_ACTIONS.contains(&hash) {
            flags.play_on = true;
        }
        if MENU_ACTIONS.contains(&hash) {
            flags.menu_on = true;
        }
        if MAP_ACTIONS.contains(&hash) {
            flags.map_on = true;
        }
        if WHEEL_ACTIONS.contains(&hash) {
            flags.wheel_on = true;
        }
        if hash == WEAPON_WHEEL_TAB_ACTION {
            flags.weapon_wheel_tab_on = true;
        }
        if RADIO_TRACK_ACTIONS.contains(&hash) {
            flags.radio_track_on = true;
        }
        if VIEW_SELECT_ACTIONS.contains(&hash) {
            flags.view_select_on = true;
        }
        if hash == ACT_VEH_HEADLIGHT {
            flags.veh_headlight_on = true;
        } else if hash == ACT_VEH_HEADLIGHT_NEXT {
            flags.veh_headlight_next_on = true;
        } else if hash == ACT_VEH_ROOF {
            flags.veh_roof_on = true;
        } else if hash == ACT_VEH_SHUFFLE {
            flags.veh_shuffle_on = true;
        } else if hash == ACT_VEH_NEXT_RADIO {
            flags.veh_next_radio_on = true;
        }
    }
    flags
}

fn track_hold(slot: &mut Option<Instant>, held: bool, now: Instant, threshold: Duration) -> bool {
    if held {
        let since = *slot.get_or_insert(now);
        now.duration_since(since) >= threshold
    } else {
        *slot = None;
        false
    }
}

pub fn evaluate_ui_context(
    flags: ActionFlags,
    keys: KeySnapshot,
    pad_buttons: u32,
    in_aircraft: bool,
    other_mod_focus: bool,
    now: Instant,
    tracker: &mut SelectionTracker,
) -> UiContext {
    let in_pause_or_map =
        (!flags.play_on && flags.menu_on && !flags.wheel_on) || flags.map_on || other_mod_focus;

    if in_pause_or_map {
        tracker.clear();
        return UiContext {
            in_pause_or_map: true,
            ..UiContext::default()
        };
    }

    // Mirror RICO's PanelLatch: holding Alt opens character swap immediately;
    // tapping Alt (< 250 ms) latches it open until Alt or a dismiss key is pressed.
    if keys.alt_down && !tracker.alt_was_down {
        if tracker.char_latched {
            tracker.char_latched = false;
            tracker.alt_down_since = None;
        } else {
            tracker.alt_down_since = Some(now);
            tracker.alt_other_key = false;
        }
    } else if keys.alt_down {
        if keys.dismiss_down || keys.x_down || keys.z_down || keys.tab_down {
            tracker.alt_other_key = true;
        }
    } else if tracker.alt_was_down {
        if let Some(since) = tracker.alt_down_since.take()
            && !tracker.alt_other_key
            && now.duration_since(since) < CHAR_TAP_DURATION
        {
            tracker.char_latched = true;
        }
        tracker.alt_other_key = false;
    } else if tracker.char_latched && keys.dismiss_down {
        tracker.char_latched = false;
    }
    tracker.alt_was_down = keys.alt_down;

    let x_held = track_hold(&mut tracker.x_down_since, keys.x_down, now, RADIO_HOLD_DURATION);
    let left_held = track_hold(
        &mut tracker.left_down_since,
        keys.left_down,
        now,
        RADIO_HOLD_DURATION,
    );
    let tab_held = track_hold(
        &mut tracker.tab_down_since,
        keys.tab_down,
        now,
        WEAPON_HOLD_DURATION,
    );
    let right_held = track_hold(
        &mut tracker.right_down_since,
        keys.right_down,
        now,
        RIGHT_HOLD_DURATION,
    );
    let home_held = track_hold(
        &mut tracker.home_down_since,
        keys.home_down,
        now,
        RIGHT_HOLD_DURATION,
    );
    let down_held = track_hold(
        &mut tracker.down_down_since,
        keys.down_down,
        now,
        VIEW_HOLD_DURATION,
    );
    let z_held = track_hold(
        &mut tracker.z_down_since,
        keys.z_down && !in_aircraft,
        now,
        VIEW_HOLD_DURATION,
    );
    let dpad_left = track_hold(
        &mut tracker.dpad_left_since,
        pad_buttons & PAD_DPAD_LEFT != 0,
        now,
        RADIO_HOLD_DURATION,
    );
    let dpad_right = track_hold(
        &mut tracker.dpad_right_since,
        pad_buttons & PAD_DPAD_RIGHT != 0,
        now,
        PAD_CHAR_HOLD_DURATION,
    );
    let dpad_down = track_hold(
        &mut tracker.dpad_down_since,
        pad_buttons & PAD_DPAD_DOWN != 0,
        now,
        VIEW_HOLD_DURATION,
    );

    let in_weapon_wheel =
        tab_held || (flags.wheel_on && keys.tab_down) || flags.weapon_wheel_tab_on;
    let in_radio_wheel = (!in_weapon_wheel
        && (flags.wheel_on || flags.radio_track_on)
        && !keys.rmb_down)
        || x_held
        || left_held
        || dpad_left;
    let in_char_swap =
        keys.alt_down || tracker.char_latched || right_held || home_held || dpad_right;
    let in_view_select = down_held
        || (!in_aircraft && (z_held || (flags.view_select_on && keys.z_down)))
        || (flags.view_select_on && keys.down_down)
        || dpad_down;

    UiContext {
        in_pause_or_map: false,
        in_radio_wheel,
        in_weapon_wheel,
        in_char_swap,
        in_view_select,
    }
}

pub fn poll_ui_context(
    mem: Memory,
    base: usize,
    input: Input,
    other_mod_focus: bool,
    in_aircraft: bool,
    tracker: &mut SelectionTracker,
) -> UiContext {
    let flags = read_action_flags(mem, base);
    let keys = KeySnapshot {
        x_down: input.is_key_down(VK_X),
        z_down: input.is_key_down(VK_Z),
        alt_down: input.is_key_down(VK_MENU)
            || input.is_key_down(VK_LMENU)
            || input.is_key_down(VK_RMENU),
        tab_down: input.is_key_down(VK_TAB),
        left_down: input.is_key_down(VK_LEFT),
        right_down: input.is_key_down(VK_RIGHT),
        down_down: input.is_key_down(VK_DOWN),
        home_down: input.is_key_down(VK_HOME),
        rmb_down: input.is_key_down(0x02),
        dismiss_down: input.is_key_down(VK_T)
            || input.is_key_down(VK_ESCAPE)
            || input.is_key_down(VK_RETURN)
            || input.is_key_down(VK_SPACE)
            || input.is_key_down(VK_E),
    };
    let pad_buttons = input.pad_state(0).map_or(0, |p| p.buttons);
    evaluate_ui_context(
        flags,
        keys,
        pad_buttons,
        in_aircraft,
        other_mod_focus,
        Instant::now(),
        tracker,
    )
}

/// Jenkins one-at-a-time hash used by RAGE bone and action lookups (lowercased).
pub const fn joaat(name: &str) -> u32 {
    let bytes = name.as_bytes();
    let mut h = 0u32;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        let lower = if b >= b'A' && b <= b'Z' { b + 32 } else { b };
        h = h.wrapping_add(lower as u32);
        h = h.wrapping_add(h << 10);
        h ^= h >> 6;
        i += 1;
    }
    h = h.wrapping_add(h << 3);
    h ^= h >> 11;
    h = h.wrapping_add(h << 15);
    h
}

pub fn pack_vec3(v: [f32; 3]) -> [u64; 2] {
    let c0 = u64::from(v[0].to_bits()) | (u64::from(v[1].to_bits()) << 32);
    let c1 = u64::from(v[2].to_bits());
    [c0, c1]
}

pub fn unpack_vec3(cells: [u64; 2]) -> [f32; 3] {
    [
        f32::from_bits(cells[0] as u32),
        f32::from_bits((cells[0] >> 32) as u32),
        f32::from_bits(cells[1] as u32),
    ]
}

/// Matches PengVIn `script_hook::axes([pitch, roll, heading])` (rotation order 2, radians).
pub fn camera_axes([pitch, roll, heading]: [f32; 3]) -> [[f32; 3]; 3] {
    let (sp, cp) = pitch.sin_cos();
    let (sr, cr) = roll.sin_cos();
    let (sh, ch) = heading.sin_cos();
    let forward = [-sh * cp, ch * cp, sp];
    let right = [ch * cr - sh * sp * sr, sh * cr + ch * sp * sr, -cp * sr];
    let up = [ch * sr + sh * sp * cr, sh * sr - ch * sp * cr, cp * cr];
    [up, right, forward]
}

/// Transforms vehicle-local `(right, forward, up)` meters into world coordinates around the car.
pub fn car_local_to_world(car_pos: [f32; 3], heading_rad: f32, local: [f32; 3]) -> [f32; 3] {
    let (sh, ch) = heading_rad.sin_cos();
    let forward = [-sh, ch, 0.0];
    let right = [ch, sh, 0.0];
    [
        car_pos[0] + right[0] * local[0] + forward[0] * local[1],
        car_pos[1] + right[1] * local[0] + forward[1] * local[1],
        car_pos[2] + local[2],
    ]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn dist_sq(a: [f32; 3], b: [f32; 3]) -> f32 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let dz = a[2] - b[2];
    dx * dx + dy * dy + dz * dz
}

/// Projects a world point to output pixel coordinates and depth `(x, y, z)`.
pub fn project_world_to_screen(
    world: [f32; 3],
    cam_pos: [f32; 3],
    cam_axes: [[f32; 3]; 3],
    vfov_deg: f32,
    width: f32,
    height: f32,
) -> Option<(f32, f32, f32)> {
    let delta = [
        world[0] - cam_pos[0],
        world[1] - cam_pos[1],
        world[2] - cam_pos[2],
    ];
    let [up, right, forward] = cam_axes;
    let z = dot(delta, forward);
    if z <= 0.25 {
        return None;
    }
    let tan_half_v = (vfov_deg.clamp(25.0, 110.0).to_radians() * 0.5).tan();
    let aspect = (width / height.max(1.0)).max(0.1);
    let tan_half_h = tan_half_v * aspect;
    let ndc_x = dot(delta, right) / (z * tan_half_h);
    let ndc_y = dot(delta, up) / (z * tan_half_v);
    if !ndc_x.is_finite() || !ndc_y.is_finite() || ndc_x.abs() > 1.35 || ndc_y.abs() > 1.35 {
        return None;
    }
    let sx = (ndc_x * 0.5 + 0.5) * width;
    let sy = (0.5 - ndc_y * 0.5) * height;
    Some((sx, sy, z))
}

fn call_bool(natives: Natives, hash: u64, args: &[u64]) -> bool {
    if !natives.exists(hash) {
        return false;
    }
    // SAFETY: called only on script tick thread with verified 1.0.2.1 native hashes.
    unsafe { natives.call::<1>(hash, args) }.is_some_and(|c| c[0] & 0xFF != 0)
}

fn call_u32(natives: Natives, hash: u64, args: &[u64]) -> Option<u32> {
    if !natives.exists(hash) {
        return None;
    }
    // SAFETY: called only on script tick thread with verified 1.0.2.1 native hashes.
    unsafe { natives.call::<1>(hash, args) }.map(|c| c[0] as u32)
}

fn get_bone_index(natives: Natives, veh: [u64; 2], name: &str) -> i32 {
    if !natives.exists(H_GET_ENTITY_BONE_INDEX_BY_NAME) {
        return -1;
    }
    let hash = u64::from(joaat(name));
    // SAFETY: verified 1.0.2.1 native hash and argument layout.
    unsafe { natives.call::<1>(H_GET_ENTITY_BONE_INDEX_BY_NAME, &[veh[0], veh[1], hash]) }
        .map(|c| c[0] as i32)
        .unwrap_or(-1)
}

fn get_bone_world(
    natives: Natives,
    veh: [u64; 2],
    bone_idx: i32,
    car_pos: [f32; 3],
) -> Option<[f32; 3]> {
    if bone_idx < 0 || !natives.exists(H_GET_WORLD_POSITION_OF_ENTITY_BONE) {
        return None;
    }
    // SAFETY: verified 1.0.2.1 native hash and argument layout.
    let pos = unsafe {
        natives.call::<2>(
            H_GET_WORLD_POSITION_OF_ENTITY_BONE,
            &[veh[0], veh[1], bone_idx as u64],
        )
    }
    .map(unpack_vec3)?;
    if !pos.iter().all(|v| v.is_finite()) || dist_sq(pos, car_pos) > 12.0 * 12.0 {
        return None;
    }
    Some(pos)
}

fn is_bone_broken(natives: Natives, veh: [u64; 2], bone_idx: i32) -> bool {
    if bone_idx < 0 {
        return false;
    }
    call_bool(
        natives,
        H_IS_FRAGMENT_BONE_BROKEN,
        &[veh[0], veh[1], bone_idx as u64],
    )
}

fn offset_world(
    natives: Natives,
    veh: [u64; 2],
    car_pos: [f32; 3],
    heading_rad: f32,
    local: [f32; 3],
) -> [f32; 3] {
    if natives.exists(H_GET_OFFSET_FROM_ENTITY_IN_WORLD_COORDS) {
        let p = pack_vec3(local);
        // SAFETY: verified 1.0.2.1 native hash (4-cell argument frame: entity + Vector3).
        if let Some(pos) = unsafe {
            natives.call::<2>(
                H_GET_OFFSET_FROM_ENTITY_IN_WORLD_COORDS,
                &[veh[0], veh[1], p[0], p[1]],
            )
        }
        .map(unpack_vec3)
            && pos.iter().all(|v| v.is_finite())
            && dist_sq(pos, car_pos) <= 25.0 * 25.0
        {
            return pos;
        }
    }
    car_local_to_world(car_pos, heading_rad, local)
}

fn query_caps(natives: Natives, veh: [u64; 2]) -> VehicleCaps {
    let model = call_u32(natives, H_GET_ENTITY_MODEL, &[veh[0], veh[1]]).unwrap_or(0);
    let m64 = u64::from(model);
    let kind = if call_bool(natives, H_IS_THIS_MODEL_A_HELI, &[m64])
        || call_bool(natives, H_IS_THIS_MODEL_A_PLANE, &[m64])
    {
        Kind::Aircraft
    } else if call_bool(natives, H_IS_THIS_MODEL_A_BIKE, &[m64])
        || call_bool(natives, H_IS_THIS_MODEL_A_BICYCLE, &[m64])
        || call_bool(natives, H_IS_THIS_MODEL_A_QUADBIKE, &[m64])
    {
        Kind::Bike
    } else if call_bool(natives, H_IS_THIS_MODEL_A_BOAT, &[m64]) {
        Kind::Boat
    } else {
        Kind::Car
    };

    let is_convertible = kind == Kind::Car
        && call_bool(natives, H_IS_VEHICLE_A_CONVERTIBLE, &[veh[0], veh[1], 0]);
    let has_nitrous = call_bool(natives, H_HAS_NITROUS, &[veh[0], veh[1]]);
    let has_driver_door = if natives.exists(H_DOES_VEHICLE_HAVE_DOOR) {
        call_bool(natives, H_DOES_VEHICLE_HAVE_DOOR, &[veh[0], veh[1], 0])
    } else {
        kind == Kind::Car
    };
    let raw_seats = call_u32(natives, H_GET_VEHICLE_MODEL_NUMBER_OF_SEATS, &[m64]).unwrap_or(0);
    let seat_count = if raw_seats == 0 {
        match kind {
            Kind::Bike => 2,
            _ => 4,
        }
    } else {
        raw_seats
    };
    let has_radio = if natives.exists(H_DOES_PLAYER_VEH_HAVE_RADIO) {
        call_bool(natives, H_DOES_PLAYER_VEH_HAVE_RADIO, &[])
    } else {
        true
    };

    VehicleCaps {
        kind,
        model,
        is_convertible,
        has_nitrous,
        has_driver_door,
        seat_count,
        has_radio,
    }
}

fn query_bones(natives: Natives, veh: [u64; 2]) -> BoneIds {
    BoneIds {
        headlight_l: get_bone_index(natives, veh, "headlight_l"),
        headlight_r: get_bone_index(natives, veh, "headlight_r"),
        indicator_lf: get_bone_index(natives, veh, "indicator_lf"),
        indicator_rf: get_bone_index(natives, veh, "indicator_rf"),
        indicator_lr: get_bone_index(natives, veh, "indicator_lr"),
        indicator_rr: get_bone_index(natives, veh, "indicator_rr"),
        taillight_l: get_bone_index(natives, veh, "taillight_l"),
        taillight_r: get_bone_index(natives, veh, "taillight_r"),
        door_dside_f: get_bone_index(natives, veh, "door_dside_f"),
        roof: get_bone_index(natives, veh, "roof"),
        exhaust: get_bone_index(natives, veh, "exhaust"),
        wheel_rr: get_bone_index(natives, veh, "wheel_rr"),
    }
}

fn build_anchors(
    natives: Natives,
    veh: [u64; 2],
    car_pos: [f32; 3],
    heading_rad: f32,
    caps: VehicleCaps,
    bones: BoneIds,
    hide_unavailable: bool,
) -> Vec<ResolvedAnchor> {
    let mut out = Vec::with_capacity(9);
    let mut push = |id: AnchorId, bone_opt: Option<[f32; 3]>, part_local: [f32; 3], badge_local: [f32; 3], fallback: (f32, f32)| {
        let part_world = bone_opt
            .unwrap_or_else(|| offset_world(natives, veh, car_pos, heading_rad, part_local));
        let badge_world = offset_world(natives, veh, car_pos, heading_rad, badge_local);
        out.push(ResolvedAnchor {
            id,
            part_world,
            badge_world,
            fallback,
        });
    };

    match caps.kind {
        Kind::Car => {
            let hl = get_bone_world(natives, veh, bones.headlight_l, car_pos);
            let hr = get_bone_world(natives, veh, bones.headlight_r, car_pos);
            let hl_mid = match (hl, hr) {
                (Some(a), Some(b)) => Some([
                    (a[0] + b[0]) * 0.5,
                    (a[1] + b[1]) * 0.5,
                    (a[2] + b[2]) * 0.5,
                ]),
                (Some(a), None) => Some(a),
                (None, Some(b)) => Some(b),
                (None, None) => None,
            };
            push(AnchorId::Headlights, hl_mid, [0.0, 2.15, 0.45], [0.0, 3.10, 0.95], (0.50, 0.30));

            if caps.is_convertible || !hide_unavailable {
                let roof_b = get_bone_world(natives, veh, bones.roof, car_pos);
                push(AnchorId::Roof, roof_b, [0.0, -0.10, 1.15], [0.0, 0.10, 2.10], (0.50, 0.22));
            }

            let il_b = get_bone_world(natives, veh, bones.indicator_lf, car_pos).or(hl);
            push(AnchorId::LeftBlinker, il_b, [-0.85, 1.95, 0.45], [-2.15, 1.85, 0.68], (0.28, 0.42));

            let ir_b = get_bone_world(natives, veh, bones.indicator_rf, car_pos).or(hr);
            push(AnchorId::RightBlinker, ir_b, [0.85, 1.95, 0.45], [2.15, 1.85, 0.68], (0.72, 0.42));

            if caps.has_driver_door || !hide_unavailable {
                let door_b = get_bone_world(natives, veh, bones.door_dside_f, car_pos);
                push(AnchorId::DoorHit, door_b, [-0.95, 0.20, 0.50], [-2.25, 0.10, 0.85], (0.26, 0.54));
            }

            if caps.has_radio || !hide_unavailable {
                push(AnchorId::Radio, None, [0.0, 0.85, 0.72], [2.20, 0.65, 1.05], (0.74, 0.52));
            }

            push(AnchorId::Exit, None, [-0.95, -0.35, 0.65], [-2.20, -1.05, 0.85], (0.28, 0.66));

            let hb_b = get_bone_world(natives, veh, bones.wheel_rr, car_pos);
            push(AnchorId::Handbrake, hb_b, [0.95, -1.25, 0.15], [2.25, -1.35, 0.42], (0.72, 0.66));

            if caps.has_nitrous || !hide_unavailable {
                let ex_b = get_bone_world(natives, veh, bones.exhaust, car_pos);
                push(AnchorId::Boost, ex_b, [0.0, -2.20, 0.25], [0.0, -3.15, 0.60], (0.50, 0.78));
            }
        }
        Kind::Bike | Kind::Boat => {
            let hl = get_bone_world(natives, veh, bones.headlight_l, car_pos);
            push(AnchorId::Headlights, hl, [0.0, 1.25, 0.55], [0.0, 2.15, 1.05], (0.50, 0.34));
            if caps.has_nitrous || !hide_unavailable {
                let ex_b = get_bone_world(natives, veh, bones.exhaust, car_pos);
                push(AnchorId::Boost, ex_b, [0.0, -1.25, 0.25], [0.0, -2.10, 0.60], (0.50, 0.78));
            }
            if caps.has_radio || !hide_unavailable {
                push(AnchorId::Radio, None, [0.0, 0.40, 0.65], [1.65, 0.30, 0.90], (0.72, 0.48));
            }
            push(AnchorId::Handbrake, None, [0.0, -0.90, 0.20], [1.65, -0.95, 0.40], (0.72, 0.66));
            push(AnchorId::Exit, None, [-0.55, -0.20, 0.55], [-1.65, -0.30, 0.75], (0.28, 0.58));
        }
        Kind::Aircraft => {
            push(AnchorId::Throttle, None, [0.0, 2.20, 0.60], [0.0, 3.60, 1.20], (0.50, 0.30));
            push(AnchorId::Pitch, None, [-1.50, 0.30, 0.40], [-3.40, 0.30, 0.80], (0.26, 0.48));
            push(AnchorId::Roll, None, [1.50, 0.30, 0.40], [3.40, 0.30, 0.80], (0.74, 0.48));
            push(AnchorId::Yaw, None, [0.0, -2.60, 0.75], [0.0, -3.90, 1.20], (0.50, 0.76));
            push(AnchorId::Headlights, None, [0.0, 1.60, -0.10], [-2.60, 1.80, -0.20], (0.30, 0.66));
            push(AnchorId::Exit, None, [1.10, -0.50, 0.15], [2.70, -0.90, 0.25], (0.70, 0.66));
        }
    }

    out
}

/// Pure headlight cycle order: Off (0) -> Low Beam (1) -> High Beam (2) -> Off (0).
pub fn next_headlight_state(cur: u32) -> u32 {
    match cur & 7 {
        0 => 1,
        1 => 2,
        _ => 0,
    }
}

pub fn headlight_state_label(state: u32) -> &'static str {
    match state & 7 {
        0 => "OFF",
        1 => "LOW",
        2 => "HIGH",
        _ => "AUTO",
    }
}

/// Cycles the player's current vehicle headlights directly via `_SET_HEADLIGHT_STATE_OF_VEHICLE`.
/// Returns `Some((prev_state, new_state))` when the player is in a vehicle.
pub fn cycle_player_vehicle_headlights(natives: Natives) -> Option<(u32, u32)> {
    if !natives.exists(H_PLAYER_PED_ID)
        || !natives.exists(H_GET_VEHICLE_PED_IS_USING)
        || !natives.exists(H_SET_HEADLIGHT_STATE_OF_VEHICLE)
    {
        return None;
    }
    // SAFETY: invoked exclusively on the script tick thread with verified 1.0.2.1 native hashes.
    let ped = unsafe { natives.call::<2>(H_PLAYER_PED_ID, &[]) }?;
    if ped[0] == 0 && ped[1] == 0 {
        return None;
    }
    let veh = unsafe { natives.call::<2>(H_GET_VEHICLE_PED_IS_USING, &[ped[0], ped[1], 0]) }?;
    if veh[0] == 0 && veh[1] == 0 {
        return None;
    }
    let cur = call_u32(natives, H_GET_HEADLIGHT_STATE, &[veh[0], veh[1]]).unwrap_or(0) & 7;
    let next = next_headlight_state(cur);
    let _ = unsafe {
        natives.call::<0>(
            H_SET_HEADLIGHT_STATE_OF_VEHICLE,
            &[veh[0], veh[1], u64::from(next), 0, 1],
        )
    };
    let after = call_u32(natives, H_GET_HEADLIGHT_STATE, &[veh[0], veh[1]])
        .map(|v| v & 7)
        .unwrap_or(next);
    Some((cur, after))
}

/// Polls live vehicle capabilities, damage, active flags, camera pose, and 3D bone anchors.
/// Returns `(Option<VehicleSnapshot>, Option<String log_line>)`.
pub fn query_vehicle(
    natives: Natives,
    mem: Memory,
    base: usize,
    cache: &mut VehicleCache,
    hide_unavailable: bool,
) -> (Option<VehicleSnapshot>, Option<String>) {
    if !natives.exists(H_PLAYER_PED_ID) || !natives.exists(H_GET_VEHICLE_PED_IS_USING) {
        cache.clear();
        return (None, None);
    }
    // SAFETY: invoked exclusively on the title's script tick thread with verified 1.0.2.1 hashes.
    let Some(ped) = (unsafe { natives.call::<2>(H_PLAYER_PED_ID, &[]) }) else {
        cache.clear();
        return (None, None);
    };
    if ped[0] == 0 && ped[1] == 0 {
        cache.clear();
        return (None, None);
    }
    let Some(veh) = (unsafe { natives.call::<2>(H_GET_VEHICLE_PED_IS_USING, &[ped[0], ped[1], 0]) })
    else {
        cache.clear();
        return (None, None);
    };
    if veh[0] == 0 && veh[1] == 0 {
        cache.clear();
        return (None, None);
    }

    let mut log_line = None;
    let veh_changed = cache.veh != veh;
    if veh_changed {
        cache.veh = veh;
        cache.tick_counter = 0;
        cache.caps = query_caps(natives, veh);
        cache.bones = query_bones(natives, veh);
        if cache.logs_emitted < 10 {
            cache.logs_emitted += 1;
            let b = cache.bones.resolved_summary();
            let af = read_action_flags(mem, base);
            log_line = Some(format!(
                "veh enter: model={:#x} kind={:?} conv={} nitrous={} door={} seats={} radio={} bones=({},{},{},{},{}) acts=(hl={},hl2={},roof={},shuf={},nrad={})",
                cache.caps.model,
                cache.caps.kind,
                cache.caps.is_convertible,
                cache.caps.has_nitrous,
                cache.caps.has_driver_door,
                cache.caps.seat_count,
                cache.caps.has_radio,
                b.0,
                b.1,
                b.2,
                b.3,
                b.4,
                af.veh_headlight_on,
                af.veh_headlight_next_on,
                af.veh_roof_on,
                af.veh_shuffle_on,
                af.veh_next_radio_on,
            ));
        }
    } else {
        cache.tick_counter = cache.tick_counter.wrapping_add(1);
        // Periodically refresh nitrous capability in case the player installs it at a mod shop.
        if cache.tick_counter % 30 == 0 {
            cache.caps.has_nitrous = call_bool(natives, H_HAS_NITROUS, &[veh[0], veh[1]]);
        }
    }

    let car_pos = if natives.exists(H_GET_ENTITY_COORDS) {
        unsafe { natives.call::<2>(H_GET_ENTITY_COORDS, &[veh[0], veh[1], 0]) }
            .map(unpack_vec3)
            .unwrap_or([0.0; 3])
    } else {
        return (None, log_line);
    };
    let heading_deg = if natives.exists(H_GET_ENTITY_HEADING) {
        unsafe { natives.call::<1>(H_GET_ENTITY_HEADING, &[veh[0], veh[1]]) }
            .map(|c| f32::from_bits(c[0] as u32))
            .unwrap_or(0.0)
    } else {
        0.0
    };
    let heading_rad = heading_deg.to_radians();

    // Poll damage every 4 ticks (and immediately on enter) to keep overhead negligible.
    if veh_changed || cache.tick_counter % 4 == 0 {
        let left_hl = call_bool(natives, H_GET_IS_LEFT_HEADLIGHT_DAMAGED, &[veh[0], veh[1]]);
        let right_hl = call_bool(natives, H_GET_IS_RIGHT_HEADLIGHT_DAMAGED, &[veh[0], veh[1]]);
        let ind_lf_b = is_bone_broken(natives, veh, cache.bones.indicator_lf);
        let ind_rf_b = is_bone_broken(natives, veh, cache.bones.indicator_rf);
        let ind_lr_b = cache.bones.indicator_lr >= 0
            && is_bone_broken(natives, veh, cache.bones.indicator_lr)
            && is_bone_broken(natives, veh, cache.bones.taillight_l);
        let ind_rr_b = cache.bones.indicator_rr >= 0
            && is_bone_broken(natives, veh, cache.bones.indicator_rr)
            && is_bone_broken(natives, veh, cache.bones.taillight_r);

        cache.status.left_headlight_broken = left_hl;
        cache.status.right_headlight_broken = right_hl;
        cache.status.left_blinker_broken = left_hl || ind_lf_b || ind_lr_b;
        cache.status.right_blinker_broken = right_hl || ind_rf_b || ind_rr_b;
        cache.status.driver_door_broken = cache.caps.has_driver_door
            && call_bool(natives, H_IS_VEHICLE_DOOR_BROKEN, &[veh[0], veh[1], 0]);
        let roof_state = if cache.caps.is_convertible {
            call_u32(natives, H_GET_CONVERTIBLE_ROOF_STATE, &[veh[0], veh[1]]).unwrap_or(0)
        } else {
            0
        };
        cache.status.roof_state = roof_state;
        cache.status.roof_broken = cache.caps.is_convertible && roof_state >= 4;
    }

    // Active states update every tick for crisp live glow feedback.
    let hl_state = call_u32(natives, H_GET_HEADLIGHT_STATE, &[veh[0], veh[1]])
        .map(|v| v & 7)
        .unwrap_or(0);
    cache.status.headlight_state = hl_state;
    cache.status.headlights_on = hl_state != 0;
    cache.status.left_blinker_on =
        call_bool(natives, H_GET_LIGHTS_STATE, &[veh[0], veh[1], LIGHT_IND_LEFT]);
    cache.status.right_blinker_on =
        call_bool(natives, H_GET_LIGHTS_STATE, &[veh[0], veh[1], LIGHT_IND_RIGHT]);
    cache.status.nitrous_active = cache.caps.has_nitrous
        && call_bool(natives, H_IS_NITROUS_ACTIVE, &[veh[0], veh[1]]);
    cache.status.handbrake_on = call_bool(natives, H_IS_VEHICLE_HANDBRAKE_ON, &[veh[0], veh[1]]);

    let cam_pos = if natives.exists(H_GET_FINAL_RENDERED_CAM_COORD) {
        unsafe { natives.call::<2>(H_GET_FINAL_RENDERED_CAM_COORD, &[]) }
            .map(unpack_vec3)
            .unwrap_or([0.0; 3])
    } else {
        [0.0; 3]
    };
    let cam_rot = if natives.exists(H_GET_FINAL_RENDERED_CAM_ROT) {
        unsafe { natives.call::<2>(H_GET_FINAL_RENDERED_CAM_ROT, &[2]) }
            .map(unpack_vec3)
            .unwrap_or([0.0; 3])
    } else {
        [0.0; 3]
    };
    let cam_fov_deg = if natives.exists(H_GET_FINAL_RENDERED_CAM_FOV) {
        unsafe { natives.call::<1>(H_GET_FINAL_RENDERED_CAM_FOV, &[]) }
            .map(|c| f32::from_bits(c[0] as u32))
            .filter(|f| f.is_finite() && *f >= 20.0 && *f <= 120.0)
            .unwrap_or(50.0)
    } else {
        50.0
    };
    if !car_pos.iter().all(|v| v.is_finite()) || !cam_pos.iter().all(|v| v.is_finite()) {
        return (None, log_line);
    }

    let anchors = build_anchors(
        natives,
        veh,
        car_pos,
        heading_rad,
        cache.caps,
        cache.bones,
        hide_unavailable,
    );

    (
        Some(VehicleSnapshot {
            caps: cache.caps,
            status: cache.status,
            car_pos,
            cam_pos,
            cam_axes: camera_axes(cam_rot),
            cam_fov_deg,
            anchors,
        }),
        log_line,
    )
}
