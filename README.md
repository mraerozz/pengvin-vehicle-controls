# Vehicle Controls

> **PengVIn (Linux) Only:** This is a native Linux `.so` mod built specifically for **PengVIn** (`0.3.0` / `0.3.1+`, ABI v1.4+) targeting title build **`1.0.2.1`**. Other ports, Windows runners, and title builds are **not supported or tested**.

Native Linux overlay mod for **PengVIn** (ABI v1.4+) showing accurate **RICO** vehicle keybinds with live vehicle capability & damage detection in three layouts:

- **2D HUD:** Native matte translucent controls card anchored beside the minimap (configurable corner).
- **3D Car:** True 3D world-tracked floating key callouts anchored to live vehicle bones with leader lines, overlap solver, and live vehicle FOV tracking.
- **Wheel HUD (Large):** Stays hidden while driving and automatically shows a large contextual controls card when you open the Radio, Character, Weapon, or View wheel menus.
- **Off:** Hidden with zero drawing overhead.

## Features

- **Live capability & damage awareness:** Queries the current vehicle for convertible roof, nitrous, doors, seats, and lights — hides unavailable controls (optional) and flags damaged/broken indicators in red.
- **Optional direct headlight cycling:** Dedicated `Cycle Headlights` action (Off → Low → High) that is **unbound by default** so it never clashes with PengVIn's built-in `O` bind or other mods; bind it in **Pause → Settings → PengVIn → Mods** if you want forced daytime/direct cycling.
- **Auto-hides in menus:** Automatically hides during Pause/Settings menus so the overlay never clashes with UI screens.

## Installation (PengVIn Launcher)

1. Open **PengVIn Launcher → Mods → Browse → Sources**.
2. Paste this repository URL (`https://github.com/mraerozz/pengvin-vehicle-controls`) and add it.
3. Click **Install** (PengVIn builds it locally in ~1–2 seconds with zero external crate downloads), then toggle **Vehicle Controls** on.

## Controls

- **`F7`** (rebindable in **Pause → Settings → PengVIn → Mods**): Cycle `2D HUD → 3D Car → Wheel HUD (Large) → Off`.
- **`Cycle Headlights`** (unbound by default; bind in **Mods** settings if desired): Directly cycles Off → Low → High.
- Auto-shows only while inside a vehicle (override with **Always show** in the Mods tab).
- Displayed key labels reflect PengVIn's default RICO keybinds.

## Keybind Reference

### Ground Vehicles

| Key | Action | Key | Action |
|---|---|---|---|
| `W/S` | Gas / Brake | `O` | Headlights |
| `A/D` | Steer | `Y` | Convertible Roof |
| `SPACE` | Handbrake / Jump | `J / K` | L / R Blinker |
| `SHIFT` | Boost / Nitro | `HOLD X` | Radio Wheel (tap `X` toggles) |
| `CTRL` | Duck | `X + Q / E` | Radio Station |
| `G` | Horn | `X + PGUP / DN` | Radio Track |
| `LMB/RMB` | Fire / Aim | `H` | Change Seat |
| `TAB` | Weapons / Holster | `C` | Look Behind |
| `R` | Reload | `V / Z` | Camera / Cinematic |
| `F` | Door Hit | `E` | Exit Vehicle |

### Aircraft

| Key | Action | Key | Action |
|---|---|---|---|
| `W/S` | Throttle | `SPACE` | Parachute |
| `A/D` | Roll | `HOME` | VTOL / Hover |
| `SHIFT` | Nose Up | `O` | Lights |
| `CTRL` | Nose Down | `V` | Camera |
| `Z/C` | Yaw L / R | `E` | Exit |

## Live Settings (**Pause → Settings → PengVIn → Mods**)

- **Display mode:** `2D HUD` / `3D Car` / `Wheel HUD (Large)` / `Off`
- **Position:** Screen corner anchor for the 2D HUD card
- **Opacity:** `0.25` – `1.0` (default `0.90`)
- **Scale:** `0.7` – `1.6` (default `1.0`)
- **3D FOV (deg):** `0` = Auto live game FOV (or manual override up to `95°`)
- **Hide unavailable controls:** `true` by default
- **Always show (preview on foot):** `false` by default

## Building Manually

```sh
cargo build --release --locked
```

Copy `mod.toml`, `icon.svg`, `README.md`, and `target/release/libvehicle_controls.so` into `<your-mods-folder>/vehicle-controls/`.

## Compatibility

- Targets title build `1.0.2.1` on PengVIn `0.3.0` / `0.3.1+` (ABI v1.4–v1.6).
