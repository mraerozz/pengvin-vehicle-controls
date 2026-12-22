//! Matte-glass 2D HUD card and diegetic 3D car callouts with live capability & damage styling.

use pengvin_mod::overlay::Overlay;

use crate::vehicle::{
    AnchorId, Kind, VehicleCaps, VehicleSnapshot, VehicleStatus, WheelTrigger,
    project_world_to_screen,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Accent {
    Amber,
    Ice,
    Cyan,
}

impl Accent {
    fn rgb(self) -> [f32; 3] {
        match self {
            Accent::Amber => [1.0, 0.72, 0.20],
            Accent::Ice => [0.76, 0.89, 1.0],
            Accent::Cyan => [0.28, 0.86, 1.0],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlStatus {
    Normal,
    Active(Accent),
    Tag(&'static str),
    Warning(&'static str),
    Broken(&'static str),
    Unavailable,
}

#[derive(Clone, Copy, Debug)]
pub struct DualKeyStatus {
    pub left_key: &'static str,
    pub left_status: ControlStatus,
    pub right_key: &'static str,
    pub right_status: ControlStatus,
}

#[derive(Clone, Copy, Debug)]
pub enum RowKey<'a> {
    Single(&'a str),
    Dual(DualKeyStatus),
}

#[derive(Clone, Copy, Debug)]
pub struct CardRow<'a> {
    pub key: RowKey<'a>,
    pub label: &'static str,
    pub status: ControlStatus,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SmoothAnchor {
    pub id: Option<AnchorId>,
    pub part: (f32, f32),
    pub badge: (f32, f32),
}

#[derive(Clone, Copy, Debug)]
pub struct ScreenRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

struct PreparedCallout<'a> {
    part: (f32, f32),
    badge: ScreenRect,
    key: &'a str,
    label: &'static str,
    status: ControlStatus,
    s: f32,
}

const CRIMSON: [f32; 3] = [1.0, 0.24, 0.28];
const AMBER: [f32; 3] = [1.0, 0.74, 0.22];

pub fn card_origin(pos: u32, sw: f32, sh: f32, w: f32, h: f32, u: f32) -> (f32, f32) {
    match pos {
        // Right of Minimap: flush with minimap bottom edge, clears both minimap and vehicle card.
        0 => (
            (622.0 * u).min((sw - w - 16.0 * u).max(16.0 * u)),
            (sh - h - 36.0 * u).max(16.0 * u),
        ),
        // Above Vehicle Card
        1 => (44.0 * u, (sh - h - 505.0 * u).max(20.0 * u)),
        // Bottom-Right
        2 => (
            (sw - w - 36.0 * u).max(16.0 * u),
            (sh - h - 36.0 * u).max(16.0 * u),
        ),
        // Top-Right
        _ => ((sw - w - 36.0 * u).max(16.0 * u), 32.0 * u),
    }
}

pub fn wheel_card_origin(
    trigger: WheelTrigger,
    sw: f32,
    sh: f32,
    w: f32,
    h: f32,
    u: f32,
) -> (f32, f32) {
    match trigger {
        // Radio / Vehicle / On-Demand carousel sits across the top third; place card at bottom-center.
        WheelTrigger::RadioWheel => (
            ((sw - w) * 0.5).max(16.0 * u),
            (sh - h - 72.0 * u).max(16.0 * u),
        ),
        // Weapon wheel sits dead-center; place card cleanly on the right side.
        WheelTrigger::WeaponWheel => (
            (sw - w - 48.0 * u).max(16.0 * u),
            ((sh - h) * 0.5).max(16.0 * u),
        ),
        // Character swap (bottom-right), View/Radar (bottom-left), and Preview sit cleanly below top-center.
        WheelTrigger::CharSwap | WheelTrigger::ViewMenu | WheelTrigger::Preview => (
            ((sw - w) * 0.5).max(16.0 * u),
            (48.0 * u).min((sh - h - 16.0 * u).max(16.0 * u)),
        ),
    }
}

pub fn headlights_status(st: VehicleStatus) -> ControlStatus {
    match (st.left_headlight_broken, st.right_headlight_broken) {
        (true, true) => ControlStatus::Broken("OUT"),
        (true, false) | (false, true) => ControlStatus::Warning("1 OUT"),
        (false, false) => {
            if st.headlights_on {
                ControlStatus::Active(Accent::Ice)
            } else {
                ControlStatus::Normal
            }
        }
    }
}

pub fn roof_status(caps: VehicleCaps, st: VehicleStatus) -> ControlStatus {
    if !caps.is_convertible {
        return ControlStatus::Unavailable;
    }
    if st.roof_broken {
        return ControlStatus::Broken("STUCK");
    }
    match st.roof_state {
        0 => ControlStatus::Tag("UP"),
        1 | 3 => ControlStatus::Active(Accent::Ice),
        2 => ControlStatus::Tag("DOWN"),
        _ => ControlStatus::Broken("STUCK"),
    }
}

pub fn resolve_anchor_style<'a>(
    id: AnchorId,
    caps: VehicleCaps,
    st: VehicleStatus,
    hl_key: &'a str,
) -> (&'a str, &'static str, ControlStatus) {
    match id {
        AnchorId::Headlights => (hl_key, "Headlights", headlights_status(st)),
        AnchorId::Roof => ("Y", "Roof", roof_status(caps, st)),
        AnchorId::LeftBlinker => {
            let status = if st.left_blinker_broken {
                ControlStatus::Broken("OUT")
            } else if st.left_blinker_on {
                ControlStatus::Active(Accent::Amber)
            } else {
                ControlStatus::Normal
            };
            ("J", "L Blinker", status)
        }
        AnchorId::RightBlinker => {
            let status = if st.right_blinker_broken {
                ControlStatus::Broken("OUT")
            } else if st.right_blinker_on {
                ControlStatus::Active(Accent::Amber)
            } else {
                ControlStatus::Normal
            };
            ("K", "R Blinker", status)
        }
        AnchorId::Boost => {
            let status = if !caps.has_nitrous {
                ControlStatus::Unavailable
            } else if st.nitrous_active {
                ControlStatus::Active(Accent::Cyan)
            } else {
                ControlStatus::Normal
            };
            ("SHIFT", "Boost", status)
        }
        AnchorId::DoorHit => {
            let status = if !caps.has_driver_door {
                ControlStatus::Unavailable
            } else if st.driver_door_broken {
                ControlStatus::Broken("GONE")
            } else {
                ControlStatus::Normal
            };
            ("F", "Door Hit", status)
        }
        AnchorId::Exit => ("E", "Exit", ControlStatus::Normal),
        AnchorId::Handbrake => {
            let status = if st.handbrake_on {
                ControlStatus::Active(Accent::Amber)
            } else {
                ControlStatus::Normal
            };
            ("SPACE", "Handbrake", status)
        }
        AnchorId::Radio => {
            let status = if caps.has_radio {
                ControlStatus::Normal
            } else {
                ControlStatus::Unavailable
            };
            ("HOLD X", "Radio", status)
        }
        AnchorId::Throttle => ("W / S", "Throttle", ControlStatus::Normal),
        AnchorId::Pitch => ("SHIFT / CTRL", "Pitch", ControlStatus::Normal),
        AnchorId::Roll => ("A / D", "Roll", ControlStatus::Normal),
        AnchorId::Yaw => ("Z / C", "Yaw L / R", ControlStatus::Normal),
    }
}

pub fn build_2d_rows<'a>(
    caps: VehicleCaps,
    st: VehicleStatus,
    hide_unavailable: bool,
    hl_key: &'a str,
) -> (&'static str, Vec<CardRow<'a>>, Vec<CardRow<'a>>) {
    let mut left = Vec::with_capacity(9);
    let mut right = Vec::with_capacity(9);

    let push_if = |list: &mut Vec<CardRow<'a>>, row: CardRow<'a>| {
        if !hide_unavailable || row.status != ControlStatus::Unavailable {
            list.push(row);
        }
    };

    if caps.kind == Kind::Aircraft {
        let title = "AIRCRAFT CONTROLS";
        left.push(CardRow { key: RowKey::Single("W / S"), label: "Throttle", status: ControlStatus::Normal });
        left.push(CardRow { key: RowKey::Single("A / D"), label: "Roll", status: ControlStatus::Normal });
        left.push(CardRow { key: RowKey::Single("SHIFT"), label: "Nose Up", status: ControlStatus::Normal });
        left.push(CardRow { key: RowKey::Single("CTRL"), label: "Nose Down", status: ControlStatus::Normal });
        left.push(CardRow { key: RowKey::Single("Z / C"), label: "Yaw L / R", status: ControlStatus::Normal });

        right.push(CardRow { key: RowKey::Single("SPACE"), label: "Parachute", status: ControlStatus::Normal });
        right.push(CardRow { key: RowKey::Single("HOME"), label: "VTOL / Hover", status: ControlStatus::Normal });
        right.push(CardRow { key: RowKey::Single(hl_key), label: "Lights", status: headlights_status(st) });
        right.push(CardRow { key: RowKey::Single("V"), label: "Camera", status: ControlStatus::Normal });
        right.push(CardRow { key: RowKey::Single("E"), label: "Exit", status: ControlStatus::Normal });
        return (title, left, right);
    }

    let title = match caps.kind {
        Kind::Bike => "BIKE CONTROLS",
        Kind::Boat => "BOAT CONTROLS",
        _ => "VEHICLE CONTROLS",
    };

    let hb_status = if st.handbrake_on {
        ControlStatus::Active(Accent::Amber)
    } else {
        ControlStatus::Normal
    };
    left.push(CardRow {
        key: RowKey::Single("SPACE"),
        label: if caps.kind == Kind::Boat { "Trim / Brake" } else { "Handbrake" },
        status: hb_status,
    });
    push_if(
        &mut left,
        CardRow {
            key: RowKey::Single("SHIFT"),
            label: "Boost / Nitro",
            status: if !caps.has_nitrous {
                ControlStatus::Unavailable
            } else if st.nitrous_active {
                ControlStatus::Active(Accent::Cyan)
            } else {
                ControlStatus::Normal
            },
        },
    );
    left.push(CardRow { key: RowKey::Single("CTRL"), label: "Duck", status: ControlStatus::Normal });
    left.push(CardRow { key: RowKey::Single("G"), label: "Horn", status: ControlStatus::Normal });
    left.push(CardRow { key: RowKey::Single("LMB / RMB"), label: "Fire / Aim", status: ControlStatus::Normal });
    left.push(CardRow { key: RowKey::Single("TAB"), label: "Weapons", status: ControlStatus::Normal });
    left.push(CardRow { key: RowKey::Single("R"), label: "Reload", status: ControlStatus::Normal });
    push_if(
        &mut left,
        CardRow {
            key: RowKey::Single("F"),
            label: "Door Hit",
            status: if !caps.has_driver_door {
                ControlStatus::Unavailable
            } else if st.driver_door_broken {
                ControlStatus::Broken("GONE")
            } else {
                ControlStatus::Normal
            },
        },
    );
    left.push(CardRow { key: RowKey::Single("C"), label: "Look Behind", status: ControlStatus::Normal });

    right.push(CardRow {
        key: RowKey::Single(hl_key),
        label: "Headlights",
        status: headlights_status(st),
    });
    push_if(
        &mut right,
        CardRow {
            key: RowKey::Single("Y"),
            label: "Convertible Roof",
            status: roof_status(caps, st),
        },
    );
    if caps.kind == Kind::Car {
        let l_st = if st.left_blinker_broken {
            ControlStatus::Broken("OUT")
        } else if st.left_blinker_on {
            ControlStatus::Active(Accent::Amber)
        } else {
            ControlStatus::Normal
        };
        let r_st = if st.right_blinker_broken {
            ControlStatus::Broken("OUT")
        } else if st.right_blinker_on {
            ControlStatus::Active(Accent::Amber)
        } else {
            ControlStatus::Normal
        };
        let row_st = match (st.left_blinker_broken, st.right_blinker_broken) {
            (true, true) => ControlStatus::Broken("OUT"),
            (true, false) => ControlStatus::Warning("L OUT"),
            (false, true) => ControlStatus::Warning("R OUT"),
            (false, false) if st.left_blinker_on || st.right_blinker_on => {
                ControlStatus::Active(Accent::Amber)
            }
            _ => ControlStatus::Normal,
        };
        right.push(CardRow {
            key: RowKey::Dual(DualKeyStatus {
                left_key: "J",
                left_status: l_st,
                right_key: "K",
                right_status: r_st,
            }),
            label: "L / R Blinker",
            status: row_st,
        });
    }
    let radio_st = if caps.has_radio {
        ControlStatus::Normal
    } else {
        ControlStatus::Unavailable
    };
    push_if(
        &mut right,
        CardRow { key: RowKey::Single("HOLD/TAP X"), label: "Radio Wheel / Off", status: radio_st },
    );
    push_if(
        &mut right,
        CardRow { key: RowKey::Single("X + Q / E"), label: "Radio Station", status: radio_st },
    );
    push_if(
        &mut right,
        CardRow { key: RowKey::Single("X + PGUP/DN"), label: "Radio Track", status: radio_st },
    );
    push_if(
        &mut right,
        CardRow {
            key: RowKey::Single("H"),
            label: "Change Seat",
            status: if caps.seat_count > 1 {
                ControlStatus::Normal
            } else {
                ControlStatus::Unavailable
            },
        },
    );
    right.push(CardRow { key: RowKey::Single("V / Z"), label: "Camera / Cine", status: ControlStatus::Normal });
    right.push(CardRow { key: RowKey::Single("E"), label: "Exit Vehicle", status: ControlStatus::Normal });

    (title, left, right)
}

/// Pushes overlapping callout boxes apart iteratively while keeping them inside screen margins.
pub fn resolve_overlaps(rects: &mut [ScreenRect], sw: f32, sh: f32, min_gap: f32, margin: f32) {
    let n = rects.len();
    for _ in 0..4 {
        for i in 0..n {
            for j in (i + 1)..n {
                let ax = rects[i].x + rects[i].w * 0.5;
                let ay = rects[i].y + rects[i].h * 0.5;
                let bx = rects[j].x + rects[j].w * 0.5;
                let by = rects[j].y + rects[j].h * 0.5;

                let dx = bx - ax;
                let dy = by - ay;
                let req_x = (rects[i].w + rects[j].w) * 0.5 + min_gap;
                let req_y = (rects[i].h + rects[j].h) * 0.5 + min_gap;
                let ox = req_x - dx.abs();
                let oy = req_y - dy.abs();

                if ox > 0.0 && oy > 0.0 {
                    if oy <= ox {
                        let push = oy * 0.52;
                        let sign = if dy >= 0.0 { 1.0 } else { -1.0 };
                        rects[i].y -= sign * push;
                        rects[j].y += sign * push;
                    } else {
                        let push = ox * 0.52;
                        let sign = if dx >= 0.0 { 1.0 } else { -1.0 };
                        rects[i].x -= sign * push;
                        rects[j].x += sign * push;
                    }
                }
            }
        }
        for r in rects.iter_mut() {
            r.x = r.x.clamp(margin, (sw - r.w - margin).max(margin));
            r.y = r.y.clamp(margin, (sh - r.h - margin).max(margin));
        }
    }
}

fn draw_keycap(
    s: &Overlay,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    text: &str,
    scale: f32,
    status: ControlStatus,
    alpha: f32,
    u: f32,
) {
    let radius = 4.5 * u;
    let (bg, border, fg, bevel) = match status {
        ControlStatus::Broken(_) => (
            [0.42, 0.07, 0.09, 0.58 * alpha],
            [CRIMSON[0], CRIMSON[1], CRIMSON[2], 0.90 * alpha],
            [1.0, 0.80, 0.82, 0.95 * alpha],
            [CRIMSON[0], CRIMSON[1], CRIMSON[2], 0.45 * alpha],
        ),
        ControlStatus::Warning(_) => (
            [0.40, 0.28, 0.06, 0.44 * alpha],
            [AMBER[0], AMBER[1], AMBER[2], 0.78 * alpha],
            [1.0, 0.94, 0.80, 0.98 * alpha],
            [AMBER[0], AMBER[1], AMBER[2], 0.35 * alpha],
        ),
        ControlStatus::Active(acc) => {
            let c = acc.rgb();
            (
                [c[0] * 0.35, c[1] * 0.35, c[2] * 0.35, 0.52 * alpha],
                [c[0], c[1], c[2], 0.88 * alpha],
                [1.0, 1.0, 1.0, alpha],
                [c[0], c[1], c[2], 0.45 * alpha],
            )
        }
        ControlStatus::Unavailable => (
            [0.60, 0.62, 0.66, 0.10 * alpha],
            [1.0, 1.0, 1.0, 0.10 * alpha],
            [0.62, 0.65, 0.70, 0.42 * alpha],
            [1.0, 1.0, 1.0, 0.05 * alpha],
        ),
        ControlStatus::Normal | ControlStatus::Tag(_) => (
            [0.92, 0.95, 0.99, 0.17 * alpha],
            [1.0, 1.0, 1.0, 0.28 * alpha],
            [0.98, 0.99, 1.0, alpha],
            [1.0, 1.0, 1.0, 0.16 * alpha],
        ),
    };

    s.rect(x, y, w, h, bg, radius);
    s.outline(x, y, w, h, border, radius, 1.0 * u);
    // Subtle bottom keycap bevel line for tactile depth.
    s.line(x + 3.0 * u, y + h - 1.5 * u, x + w - 3.0 * u, y + h - 1.5 * u, bevel, 1.0 * u);
    s.text(x + w * 0.5, y + (h - 11.5 * u) * 0.5, text, scale, fg, 1);

    if matches!(status, ControlStatus::Broken(_)) {
        // Crisp crimson slash across broken mini keycap.
        s.line(
            x + 2.5 * u,
            y + h - 2.5 * u,
            x + w - 2.5 * u,
            y + 2.5 * u,
            [CRIMSON[0], CRIMSON[1], CRIMSON[2], 0.95 * alpha],
            1.4 * u,
        );
    }
}

fn draw_status_chip(
    s: &Overlay,
    x: f32,
    y: f32,
    text: &str,
    color: [f32; 3],
    bg_a: f32,
    scale: f32,
    alpha: f32,
    u: f32,
) -> f32 {
    let (tw, _) = s.measure(text, scale);
    let cw = tw + 8.0 * u;
    let ch = 14.0 * u;
    s.rect(x, y, cw, ch, [color[0] * 0.28, color[1] * 0.28, color[2] * 0.28, bg_a * alpha], 3.5 * u);
    s.outline(x, y, cw, ch, [color[0], color[1], color[2], 0.65 * alpha], 3.5 * u, 0.9 * u);
    s.text(x + cw * 0.5, y + 2.0 * u, text, scale, [color[0], color[1], color[2], 0.98 * alpha], 1);
    cw
}

#[allow(clippy::too_many_arguments)]
pub fn draw_card(
    s: &Overlay,
    caps: VehicleCaps,
    status: VehicleStatus,
    position: u32,
    hide_unavailable: bool,
    alpha: f32,
    u: f32,
    hl_key: &str,
) {
    draw_card_layout(
        s,
        caps,
        status,
        Some(position),
        hide_unavailable,
        alpha,
        u,
        None,
        "[F7] 3D",
        hl_key,
    );
}

#[allow(clippy::too_many_arguments)]
pub fn draw_wheel_large_card(
    s: &Overlay,
    caps: VehicleCaps,
    status: VehicleStatus,
    hide_unavailable: bool,
    alpha: f32,
    base_u: f32,
    trigger: WheelTrigger,
    hl_key: &str,
) {
    draw_card_layout(
        s,
        caps,
        status,
        None,
        hide_unavailable,
        alpha,
        base_u * 1.32,
        Some(trigger),
        "[F7] OFF",
        hl_key,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_card_layout(
    s: &Overlay,
    caps: VehicleCaps,
    status: VehicleStatus,
    position: Option<u32>,
    hide_unavailable: bool,
    alpha: f32,
    u: f32,
    trigger: Option<WheelTrigger>,
    hint_label: &str,
    hl_key: &str,
) {
    let (title, left, right) = build_2d_rows(caps, status, hide_unavailable, hl_key);
    let rows = left.len().max(right.len()).max(1);
    let pad_x = 16.0 * u;
    let pad_y = 12.0 * u;
    let header_h = 22.0 * u;
    let row_h = 24.0 * u;
    let col_w = 244.0 * u;
    let col_gap = 24.0 * u;
    let w = pad_x * 2.0 + col_w * 2.0 + col_gap;
    let h = pad_y + header_h + 6.0 * u + rows as f32 * row_h + pad_y;

    let (x, y) = match position {
        Some(pos) => card_origin(pos, s.width, s.height, w, h, u),
        None => wheel_card_origin(
            trigger.unwrap_or(WheelTrigger::Preview),
            s.width,
            s.height,
            w,
            h,
            u,
        ),
    };
    let broken_n = status.broken_count(caps);

    // Soft drop shadow + native GTA VI matte-glass rounded panel.
    s.rect(x, y + 3.0 * u, w, h, [0.0, 0.0, 0.0, 0.34 * alpha], 13.0 * u);
    s.rect(x, y, w, h, [0.05, 0.06, 0.08, if trigger.is_some() { 0.86 } else { 0.78 } * alpha], 12.0 * u);
    // Subtle top-edge glass sheen gradient.
    let sheen_top = [1.0, 1.0, 1.0, 0.065 * alpha];
    let sheen_zero = [1.0, 1.0, 1.0, 0.0];
    s.rect_gradient(x + 2.0 * u, y + 1.0 * u, w - 4.0 * u, 28.0 * u, &[sheen_top, sheen_top, sheen_zero, sheen_zero]);
    let outline_col = if trigger.is_some() {
        [0.28, 0.86, 1.0, 0.38 * alpha]
    } else {
        [1.0, 1.0, 1.0, 0.18 * alpha]
    };
    s.outline(x, y, w, h, outline_col, 12.0 * u, 1.0 * u);

    // Minimal header + optional wheel trigger badge + optional damage badge + F7 hint.
    let title_scale = 0.78 * u;
    s.text(x + pad_x, y + pad_y * 0.90, title, title_scale, [0.95, 0.96, 0.98, 0.94 * alpha], 0);
    if let Some(trig) = trigger {
        let (title_w, _) = s.measure(title, title_scale);
        draw_status_chip(
            s,
            x + pad_x + title_w + 10.0 * u,
            y + pad_y * 0.82,
            trig.label(),
            [0.28, 0.86, 1.0],
            0.42,
            0.52 * u,
            alpha,
            u,
        );
    }
    s.text(x + w - pad_x, y + pad_y * 0.95, hint_label, 0.66 * u, [0.72, 0.76, 0.82, 0.74 * alpha], 2);

    if broken_n > 0 {
        let chip_txt = if broken_n == 1 {
            "1 DAMAGED".to_owned()
        } else {
            format!("{broken_n} DAMAGED")
        };
        let cs = 0.56 * u;
        let (tw, _) = s.measure(&chip_txt, cs);
        let cw = tw + 8.0 * u;
        let (hw, _) = s.measure(hint_label, 0.66 * u);
        draw_status_chip(
            s,
            x + w - pad_x - hw - 10.0 * u - cw,
            y + pad_y * 0.82,
            &chip_txt,
            CRIMSON,
            0.55,
            cs,
            alpha,
            u,
        );
    }

    let div_y = y + pad_y + header_h - 2.0 * u;
    s.line(x + pad_x, div_y, x + w - pad_x, div_y, [1.0, 1.0, 1.0, 0.11 * alpha], 1.0 * u);

    let y0 = div_y + 8.0 * u;
    let vdiv_x = x + pad_x + col_w + col_gap * 0.5;
    s.line(
        vdiv_x,
        y0 + 2.0 * u,
        vdiv_x,
        y0 + rows as f32 * row_h - 6.0 * u,
        [1.0, 1.0, 1.0, 0.08 * alpha],
        1.0 * u,
    );

    let key_scale = 0.63 * u;
    let lbl_scale = 0.73 * u;
    let chip_scale = 0.52 * u;
    let pill_h = 18.0 * u;

    for (col_idx, list) in [&left, &right].iter().enumerate() {
        let cx = x + pad_x + col_idx as f32 * (col_w + col_gap);
        for (i, item) in list.iter().enumerate() {
            let ry = y0 + i as f32 * row_h;

            let (lbl_color, dot_color) = match item.status {
                ControlStatus::Broken(_) => ([1.0, 0.68, 0.70, 0.90 * alpha], Some(CRIMSON)),
                ControlStatus::Warning(_) => ([1.0, 0.88, 0.62, 0.94 * alpha], Some(AMBER)),
                ControlStatus::Active(acc) => ([0.98, 0.99, 1.0, 0.98 * alpha], Some(acc.rgb())),
                ControlStatus::Unavailable => ([0.62, 0.65, 0.70, 0.38 * alpha], None),
                ControlStatus::Normal | ControlStatus::Tag(_) => {
                    ([0.88, 0.90, 0.93, 0.92 * alpha], None)
                }
            };

            let mut tx = cx;
            if let Some(dc) = dot_color {
                s.circle(cx + 3.0 * u, ry + pill_h * 0.5, 2.5 * u, [dc[0], dc[1], dc[2], 0.95 * alpha], 0.0);
                tx += 9.5 * u;
            }
            s.text(tx, ry + 2.5 * u, item.label, lbl_scale, lbl_color, 0);
            let (lw, _) = s.measure(item.label, lbl_scale);

            if matches!(item.status, ControlStatus::Broken(_) | ControlStatus::Unavailable) {
                let sc = if matches!(item.status, ControlStatus::Broken(_)) {
                    [CRIMSON[0], CRIMSON[1], CRIMSON[2], 0.92 * alpha]
                } else {
                    [0.65, 0.68, 0.72, 0.36 * alpha]
                };
                s.line(tx - 1.0 * u, ry + pill_h * 0.52, tx + lw + 1.0 * u, ry + pill_h * 0.52, sc, 1.3 * u);
            }

            // Optional compact state tag immediately after the label.
            match item.status {
                ControlStatus::Broken(tag) => {
                    draw_status_chip(s, tx + lw + 6.0 * u, ry + 2.0 * u, tag, CRIMSON, 0.52, chip_scale, alpha, u);
                }
                ControlStatus::Warning(tag) => {
                    draw_status_chip(s, tx + lw + 6.0 * u, ry + 2.0 * u, tag, AMBER, 0.42, chip_scale, alpha, u);
                }
                ControlStatus::Tag(tag) => {
                    s.text(tx + lw + 6.0 * u, ry + 3.6 * u, tag, chip_scale, [0.70, 0.75, 0.82, 0.72 * alpha], 0);
                }
                _ => {}
            }

            // Keycap(s) right-aligned.
            match item.key {
                RowKey::Single(k) => {
                    let (kw, _) = s.measure(k, key_scale);
                    let pw = (kw + 11.0 * u).max(22.0 * u);
                    draw_keycap(s, cx + col_w - pw, ry, pw, pill_h, k, key_scale, item.status, alpha, u);
                }
                RowKey::Dual(d) => {
                    let (rw, _) = s.measure(d.right_key, key_scale);
                    let (lw_k, _) = s.measure(d.left_key, key_scale);
                    let rpw = (rw + 10.0 * u).max(20.0 * u);
                    let lpw = (lw_k + 10.0 * u).max(20.0 * u);
                    let gap = 4.0 * u;
                    let rx = cx + col_w - rpw;
                    let lx = rx - gap - lpw;
                    draw_keycap(s, lx, ry, lpw, pill_h, d.left_key, key_scale, d.left_status, alpha, u);
                    draw_keycap(s, rx, ry, rpw, pill_h, d.right_key, key_scale, d.right_status, alpha, u);
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw_floating_3d(
    s: &Overlay,
    snap: &VehicleSnapshot,
    fov_override: f32,
    hide_unavailable: bool,
    alpha: f32,
    u: f32,
    smooth: &mut Vec<SmoothAnchor>,
    hl_key: &str,
) {
    let vfov = if fov_override <= 0.5 {
        snap.cam_fov_deg
    } else {
        fov_override
    };

    let dx = snap.car_pos[0] - snap.cam_pos[0];
    let dy = snap.car_pos[1] - snap.cam_pos[1];
    let dz = snap.car_pos[2] - snap.cam_pos[2];
    let use_3d = dx * dx + dy * dy + dz * dz >= 1.8 * 1.8;

    let mut items: Vec<PreparedCallout<'_>> = Vec::with_capacity(snap.anchors.len());
    let mut next_smooth: Vec<SmoothAnchor> = Vec::with_capacity(snap.anchors.len());

    for a in &snap.anchors {
        let (key, label, status) = resolve_anchor_style(a.id, snap.caps, snap.status, hl_key);
        if hide_unavailable && status == ControlStatus::Unavailable {
            continue;
        }

        let (part_tgt, badge_tgt, depth) = if use_3d {
            let p_proj = project_world_to_screen(a.part_world, snap.cam_pos, snap.cam_axes, vfov, s.width, s.height);
            let b_proj = project_world_to_screen(a.badge_world, snap.cam_pos, snap.cam_axes, vfov, s.width, s.height);
            match (p_proj, b_proj) {
                (Some((px, py, pz)), Some((bx, by, _bz))) => ((px, py), (bx, by), pz),
                (Some((px, py, pz)), None) => ((px, py), (a.fallback.0 * s.width, a.fallback.1 * s.height), pz),
                _ => {
                    let fb = (a.fallback.0 * s.width, a.fallback.1 * s.height);
                    (fb, fb, 6.5)
                }
            }
        } else {
            let fb = (a.fallback.0 * s.width, a.fallback.1 * s.height);
            (fb, fb, 6.5)
        };

        let prev = smooth.iter().find(|e| e.id == Some(a.id)).copied();
        let (part_s, badge_s) = if let Some(pr) = prev {
            // Part dot tracks tightly to the car; badge floats smoothly without jitter.
            let tp = 0.65;
            let tb = 0.42;
            (
                (pr.part.0 + (part_tgt.0 - pr.part.0) * tp, pr.part.1 + (part_tgt.1 - pr.part.1) * tp),
                (pr.badge.0 + (badge_tgt.0 - pr.badge.0) * tb, pr.badge.1 + (badge_tgt.1 - pr.badge.1) * tb),
            )
        } else {
            (part_tgt, badge_tgt)
        };

        next_smooth.push(SmoothAnchor {
            id: Some(a.id),
            part: part_s,
            badge: badge_s,
        });

        let depth_scale = (6.5 / depth.clamp(3.0, 14.0)).clamp(0.84, 1.08);
        let su = u * depth_scale;
        let key_scale = 0.62 * su;
        let lbl_scale = 0.72 * su;
        let chip_scale = 0.52 * su;

        let (kw, _) = s.measure(key, key_scale);
        let (lw, _) = s.measure(label, lbl_scale);
        let tag_extra = match status {
            ControlStatus::Broken(t) | ControlStatus::Warning(t) => s.measure(t, chip_scale).0 + 14.0 * su,
            ControlStatus::Tag(t) => s.measure(t, chip_scale).0 + 8.0 * su,
            _ => 0.0,
        };
        let bw = (kw + 11.0 * su).max(22.0 * su);
        let pill_h = 28.0 * su;
        let pill_w = 8.0 * su + bw + 9.0 * su + lw + tag_extra + 11.0 * su;

        let bx = (badge_s.0 - pill_w * 0.5).clamp(16.0 * u, (s.width - pill_w - 16.0 * u).max(16.0 * u));
        let by = (badge_s.1 - pill_h * 0.5).clamp(16.0 * u, (s.height - pill_h - 16.0 * u).max(16.0 * u));

        items.push(PreparedCallout {
            part: part_s,
            badge: ScreenRect { x: bx, y: by, w: pill_w, h: pill_h },
            key,
            label,
            status,
            s: su,
        });
    }

    *smooth = next_smooth;

    // Prevent any two callout pills from overlapping.
    let mut rects: Vec<ScreenRect> = items.iter().map(|it| it.badge).collect();
    resolve_overlaps(&mut rects, s.width, s.height, 8.0 * u, 16.0 * u);
    for (it, r) in items.iter_mut().zip(rects.into_iter()) {
        it.badge = r;
    }

    // Pass 1: leader lines & anchor dots underneath all badges.
    for it in &items {
        let su = it.s;
        let (line_rgb, line_a) = match it.status {
            ControlStatus::Broken(_) => (CRIMSON, 0.88),
            ControlStatus::Warning(_) => (AMBER, 0.78),
            ControlStatus::Active(acc) => (acc.rgb(), 0.88),
            ControlStatus::Unavailable => ([0.6, 0.65, 0.72], 0.25),
            ControlStatus::Normal | ControlStatus::Tag(_) => ([0.92, 0.95, 1.0], 0.52),
        };

        let mid_y = it.badge.y + it.badge.h * 0.5;
        let (edge_x, elbow_x) = if it.part.0 < it.badge.x {
            (it.badge.x, (it.badge.x - 14.0 * su).max(it.part.0))
        } else if it.part.0 > it.badge.x + it.badge.w {
            (
                it.badge.x + it.badge.w,
                (it.badge.x + it.badge.w + 14.0 * su).min(it.part.0),
            )
        } else {
            (it.badge.x + it.badge.w * 0.5, it.part.0)
        };

        let shadow = [0.0, 0.0, 0.0, 0.45 * alpha];
        let col = [line_rgb[0], line_rgb[1], line_rgb[2], line_a * alpha];
        let thick = 1.25 * su;

        if use_3d {
            // 2-segment architectural leader line: anchor -> elbow -> badge edge.
            s.line(it.part.0, it.part.1, elbow_x, mid_y, shadow, thick + 1.4 * su);
            s.line(elbow_x, mid_y, edge_x, mid_y, shadow, thick + 1.4 * su);
            s.line(it.part.0, it.part.1, elbow_x, mid_y, col, thick);
            s.line(elbow_x, mid_y, edge_x, mid_y, col, thick);

            // Anchor halo ring + bright dot at the exact car part.
            s.circle(it.part.0, it.part.1, 6.2 * su, [0.04, 0.05, 0.07, 0.65 * alpha], 0.0);
            s.circle(it.part.0, it.part.1, 7.2 * su, [line_rgb[0], line_rgb[1], line_rgb[2], line_a * 0.72 * alpha], 1.15 * su);
            s.circle(it.part.0, it.part.1, 2.8 * su, [line_rgb[0], line_rgb[1], line_rgb[2], 0.98 * alpha], 0.0);

            if matches!(it.status, ControlStatus::Broken(_)) {
                let d = 4.4 * su;
                let xc = [CRIMSON[0], CRIMSON[1], CRIMSON[2], 0.98 * alpha];
                s.line(it.part.0 - d, it.part.1 - d, it.part.0 + d, it.part.1 + d, xc, 1.5 * su);
                s.line(it.part.0 - d, it.part.1 + d, it.part.0 + d, it.part.1 - d, xc, 1.5 * su);
            }
        }
    }

    // Pass 2: sleek matte-glass callout badges on top.
    for it in &items {
        let su = it.s;
        let r = it.badge;
        let (bg, border, bar_rgb, bar_a, lbl_col) = match it.status {
            ControlStatus::Broken(_) => (
                [0.22, 0.04, 0.05, 0.88 * alpha],
                [CRIMSON[0], CRIMSON[1], CRIMSON[2], 0.92 * alpha],
                CRIMSON,
                0.98,
                [1.0, 0.78, 0.80, 0.95 * alpha],
            ),
            ControlStatus::Warning(_) => (
                [0.14, 0.10, 0.04, 0.84 * alpha],
                [AMBER[0], AMBER[1], AMBER[2], 0.78 * alpha],
                AMBER,
                0.95,
                [1.0, 0.92, 0.74, 0.96 * alpha],
            ),
            ControlStatus::Active(acc) => {
                let c = acc.rgb();
                (
                    [0.05 + c[0] * 0.08, 0.06 + c[1] * 0.08, 0.08 + c[2] * 0.08, 0.86 * alpha],
                    [c[0], c[1], c[2], 0.86 * alpha],
                    c,
                    0.98,
                    [0.98, 0.99, 1.0, 0.98 * alpha],
                )
            }
            ControlStatus::Unavailable => (
                [0.05, 0.06, 0.08, 0.42 * alpha],
                [1.0, 1.0, 1.0, 0.10 * alpha],
                [0.6, 0.64, 0.70],
                0.30,
                [0.65, 0.68, 0.72, 0.40 * alpha],
            ),
            ControlStatus::Normal | ControlStatus::Tag(_) => (
                [0.05, 0.06, 0.08, 0.80 * alpha],
                [1.0, 1.0, 1.0, 0.22 * alpha],
                [0.88, 0.92, 0.98],
                0.55,
                [0.92, 0.94, 0.97, 0.95 * alpha],
            ),
        };

        let radius = 7.0 * su;
        // Soft drop shadow + matte-glass body + top sheen gradient + outline.
        s.rect(r.x, r.y + 2.5 * su, r.w, r.h, [0.0, 0.0, 0.0, 0.36 * alpha], radius);
        s.rect(r.x, r.y, r.w, r.h, bg, radius);
        let sheen_top = [1.0, 1.0, 1.0, 0.08 * alpha];
        let sheen_zero = [1.0, 1.0, 1.0, 0.0];
        s.rect_gradient(r.x + 2.0 * su, r.y + 1.0 * su, r.w - 4.0 * su, r.h * 0.48, &[sheen_top, sheen_top, sheen_zero, sheen_zero]);
        s.outline(r.x, r.y, r.w, r.h, border, radius, 1.0 * su);

        // Left vertical accent status bar.
        s.rect(
            r.x + 2.6 * su,
            r.y + 5.0 * su,
            2.6 * su,
            r.h - 10.0 * su,
            [bar_rgb[0], bar_rgb[1], bar_rgb[2], bar_a * alpha],
            1.3 * su,
        );

        // Elevated frosted keycap on the left.
        let key_scale = 0.62 * su;
        let lbl_scale = 0.72 * su;
        let chip_scale = 0.52 * su;
        let (kw, _) = s.measure(it.key, key_scale);
        let bw = (kw + 11.0 * su).max(22.0 * su);
        let kh = r.h - 9.6 * su;
        let kx = r.x + 8.5 * su;
        let ky = r.y + 4.8 * su;
        draw_keycap(s, kx, ky, bw, kh, it.key, key_scale, it.status, alpha, su);

        // Action label.
        let lx = kx + bw + 8.5 * su;
        let ly = r.y + (r.h - 12.2 * su) * 0.5;
        s.text(lx, ly, it.label, lbl_scale, lbl_col, 0);
        let (lw, _) = s.measure(it.label, lbl_scale);

        if matches!(it.status, ControlStatus::Broken(_)) {
            s.line(
                lx - 1.0 * su,
                r.y + r.h * 0.51,
                lx + lw + 1.0 * su,
                r.y + r.h * 0.51,
                [CRIMSON[0], CRIMSON[1], CRIMSON[2], 0.96 * alpha],
                1.45 * su,
            );
        }

        // Optional status chip (OUT / GONE / STUCK / 1 OUT / UP / DOWN).
        match it.status {
            ControlStatus::Broken(tag) => {
                draw_status_chip(s, lx + lw + 6.0 * su, r.y + (r.h - 14.0 * su) * 0.5, tag, CRIMSON, 0.55, chip_scale, alpha, su);
            }
            ControlStatus::Warning(tag) => {
                draw_status_chip(s, lx + lw + 6.0 * su, r.y + (r.h - 14.0 * su) * 0.5, tag, AMBER, 0.45, chip_scale, alpha, su);
            }
            ControlStatus::Tag(tag) => {
                s.text(lx + lw + 6.0 * su, r.y + (r.h - 9.0 * su) * 0.5, tag, chip_scale, [0.72, 0.77, 0.84, 0.75 * alpha], 0);
            }
            _ => {}
        }
    }
}
