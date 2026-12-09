# Mac → Windows feature inventory

This is a new Windows implementation, not a Swift wrapper. “Implemented” describes
code present in this repository, not a hardware certification. A successful CI
build cannot certify your monitor, HDR mode, DDC controller, sensor, or audio device.

| Mac workflow | Windows implementation / status |
|---|---|
| Warmth 1200–6500 K | Win32 gamma ramp, composed with captured calibration; driver dependent |
| Very low brightness | Gamma above a 60% floor plus a click-through layered veil |
| Panel backlight | Optional DDC/CI on supported external monitors; laptop WMI not implemented |
| Contrast | Verified Windows desktop color matrix, independent of gamma; softer black lift or centered linear gain; desktop-wide and suspended if a connected display is excluded |
| Midpoint, black/white, shadows/highlights, sheen | Monotonic per-channel gamma tone curve, driver dependent |
| Paper, static grain, vignette | Premultiplied native layered-window texture, redrawn on changes |
| Backdrop diffusion | Not implemented; no pretend blur control |
| Colour Paper / Ink Paper | Paper profile, optional true Windows grayscale matrix |
| Dark Room | Deep red whitepoint |
| Grayscale | Windows Magnification API, composed with contrast and captured matrix; suspended if a connected monitor is excluded |
| Focus | Foreground window cutout; tracked only while effects are active |
| Per-display controls | Exclusion, warmth offset, own brightness, matte scale; Windows device names |
| Four daily phases | Editable Day/Sunset/Night/Bedtime profiles; continuous boundary fades |
| Solar schedule | Offline NOAA approximation, manual coordinates; polar fallback |
| OS location permission | Not implemented; coordinates are optional and stay local |
| Night Guard | Night/Bedtime caps after exceptions; temporary confirmed bypass |
| Ambient light | Windows LightSensor when hardware/driver supplies one; manual fallback |
| Automatic brightness | Lux comfort heuristic with manual-adjustment holdoff |
| Eye breaks | Configurable countdown and dimming; postponement during fullscreen/idle/exceptions |
| Global shortcuts | RegisterHotKey; emergency restore reserved even if regular shortcuts are disabled; conflicts reported |
| Shortcut feedback | In-window value receipt; not a separate global overlay HUD yet |
| Menu bar | Windows tray menu; main window remains directly accessible |
| Launch at login | Current-user Run key, opt-in; no administrator requirement |
| Named profiles, persistence | JSON settings, backup before atomic replacement; import/export |
| Process crash / hang recovery | Separate companion restores captured gamma, DDC levels, grayscale |
| Night Shift integration | Link/workaround through Windows settings; no private Night light toggle |
| Gamma conflict detection | Read-back warns and releases contested gamma; user refresh required; contrast remains independent |
| Hot-plug / wake | Automatic five-second topology checks; manual Refresh after wake if driver state changed |
| Capture exclusion | Overlay requests WDA_EXCLUDEFROMCAPTURE; supported Windows versions only |
| Screen-share detection | No reliable global signal: executable exceptions and manual pause |
| Output sound 0–100% | Windows endpoint volume |
| 100–500% sound boost | Not implemented. Needs a separate safe processing path; ordinary loopback can feed back |
| Black wallpaper / restore | Not implemented |
| English / Spanish UI | English currently; localization pending |
| My Apps launcher companion | Separate Mac utility; not bundled with the Windows display app |

## Platform limits

Windows may reject extreme gamma ramps or silently ignore them, especially with
HDR, games, driver color management, Remote Desktop, or Night light. A successful
return is not proof of a visible change. Disable conflicting effects yourself and
use the capability/diagnostics screen. Do not run two copies of a gamma-changing
application. Overlay effects do not alter monitor pixels in protected desktops;
secure desktop / UAC and exclusive fullscreen can bypass them.

Restoration captures the current calibration, not a presumed linear table.
Profiles identify displays by Windows display-device name, which can change after
port or driver changes. Verify per-display assignments after reconnecting hardware.
