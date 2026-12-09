# Penumbra for Windows

**A little less glare. A quieter place to work.**

A native Rust desktop companion inspired by Penumbra for Mac: warm display light,
gentle dimming, paper textures, focus, daily rhythms, and profiles. The interface
uses charcoal surfaces, ivory text, and one amber accent. No Electron, browser
runtime, online account, analytics, or cloud service.

> Version 0.1 is a Windows port in development, not full Mac feature parity.
> [Feature-by-feature status](docs/FEATURES.md) lists implemented features,
> hardware dependencies and remaining gaps. In particular, amplified audio above
> 100%, backdrop diffusion and wallpaper control are
> not available. Do not mistake a passing build for physical-display testing.

## Download / use

Download the portable ZIP from [Releases](https://github.com/cristiantorresf19191919/Penumbra-Windows/releases).
Unzip and run `Penumbra.exe`. This repository and release downloads are public.
Release binaries are not yet code-signed or SmartScreen-reputation certified.

Targets Windows 10 2004 or newer and Windows 11, x64. Use a supported Windows
release. OpenGL-capable graphics drivers are required by the native GUI renderer.
No administrator permission is requested. Gamma/DDC support varies by driver and
HDR mode; unsupported controls are reported rather than silently clamped.

## Build on Windows

Install Rust from [rustup.rs](https://rustup.rs) and Visual Studio Build Tools with
**Desktop development with C++** and the Windows SDK, then:

```powershell
git clone https://github.com/cristiantorresf19191919/Penumbra-Windows.git
cd Penumbra-Windows
cargo test --locked
cargo run --release --locked
# Make a portable zip:
powershell -ExecutionPolicy Bypass -File scripts/package.ps1
```

The packaging command only builds/copies/zips project files. It does not change
machine-wide PowerShell policy. Keep `Cargo.lock` to reproduce dependency versions.

## Controls

- **Now:** visible Contrast slider (−0.6 softer through 0 neutral to +0.5 crisper),
  dedicated contrast reset, verified Windows desktop color transform (independent of driver gamma), manual light, pause, a self-restoring eight-second night preview, Read,
  Ink Paper, Dark Room, Grayscale, and Focus.
- **Schedule:** local-clock or offline solar phases, fade lengths, per-phase
  profiles, and Night Guard evening caps.
- **Displays:** exclusions, DDC backlight where supported, monitor offsets and
  independent targets. Refresh after connecting a screen or resuming from sleep.
- **Comfort:** ambient sensor when available, eye breaks and app exceptions.
- **Profiles:** built-in looks and personal named profiles.
- **Settings:** shortcuts, startup, tray behavior, import/export, capabilities and
  diagnostics. The footer controls ordinary Windows output volume.

Close-to-tray keeps effects running; use **Quit and restore** to exit completely.
Ctrl+Alt+Shift+0 restores all effects. See [recovery behavior](docs/RECOVERY.md).

Settings live under the current user's configuration directory and are never
uploaded. Exports contain profiles and executable-name exceptions, not recordings
or screenshots. Import copies values into the local app; Windows startup remains
an explicit local setting. No Mac private APIs are used.

## Architecture and performance

- `model`: versioned, default-compatible settings with bounds validation.
- `tone`: pure calibration composition, Kelvin whitepoints, curve shaping.
- `schedule`: offline solar times and continuous circular-clock fades.
- `engine`: profile composition and capability-aware display dispatch.
- `runtime`: a dedicated display-owner worker, independent of UI/tray visibility.
- `platform/windows`: isolated unsafe Win32 calls, gamma/DDC, premultiplied layered
  overlays, foreground/idle state, sensor, endpoint volume, recovery companion.
- `ui`: egui/eframe native Rust interface and tray command routing.

No continuous animated texture. A texture redraw happens only after changed
settings/focus geometry; neutral displays have no overlay. UI uses timed wakeups
for schedule and recovery work rather than an unbounded render loop. Very large
monitors consume a full BGRA texture during an overlay redraw. This needs actual
hardware performance measurement before stable release.

On macOS/Linux, `cargo run` is a **design preview only**: it never changes display,
audio, or startup settings. This allows UI development without masquerading as a
working Windows display backend.

## Validation

```sh
cargo fmt --all -- --check
cargo test --locked
cargo clippy --all-targets --locked -- -D warnings
cargo check --target x86_64-pc-windows-gnu --locked
```

GitHub Actions builds/tests/lints the native Windows target and packages a portable
executable. Unit tests avoid changing the CI runner's real display or audio state.

Before calling this production-ready, physically test on Windows 10/11:

- neutral launch, warmth, dimming, each mode, per-monitor exclusion;
- calibrated SDR, HDR, laptop panel, DDC display, mixed-DPI multi-monitor;
- normal quit, forced parent termination, forced UI stall, recovery companion;
- tray reopen, shortcut conflicts, sleep/wake and unplug/replug;
- fullscreen, protected content, screen recording, idle break postponement;
- import/corrupt JSON, backup recovery, audio-device changes.

## Updates

Commit and push before changing computers. On the Windows PC, `git pull --ff-only`
and rebuild. Personal settings and installed binaries do not auto-sync with GitHub.

## License

All rights reserved for original Penumbra code. No license is granted for
redistribution or modification by third parties. Dependencies retain their own
licenses. This repository is a separate Windows implementation; the Mac app remains
at [Penumbra](https://github.com/cristiantorresf19191919/Penumbra).

## Windows glass refresh

App-selected dark/light themes now remain consistent when Windows uses another
appearance. Glass capsules have short hover, press and selection transitions;
reduced-motion preferences disable them. Filled slider tracks and readable value
controls improve precision. Original app icons are embedded in the executable
and window, with `app.ico` included for shortcuts. No idle decorative animation.

### Interface polish

Layered canvas lighting, illuminated native brand marks, animated tab indicators and finite content reveals share the app family design. Windows reduced-motion preference is respected; content reveals stop repainting after 320 ms.
