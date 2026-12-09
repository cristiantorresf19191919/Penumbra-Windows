# Display recovery

**Ctrl + Alt + Shift + 0** restores display effects and pauses Penumbra. The tray
menu has the same restore action. Quit restores captured gamma, monitor backlight
levels changed by Penumbra, and the original Magnification color matrix (contrast and grayscale).

Before effects are applied, Penumbra records original display state and starts a
separate `Penumbra.exe --guardian <snapshot>` process. It waits for the parent
process to exit and checks a heartbeat. If the display-control worker stalls for over 15 seconds, the
companion restores the snapshot and disarms further changes until restart.
The companion does not run a render loop or collect screen contents.

This reduces crash risk; no user-space application can guarantee recovery from
power loss, GPU driver failure, a killed companion, or an OS crash. Windows
normally resets display state on sign-out/reboot. If needed, sign out or restart,
then restart Penumbra paused. Keep the executable available while it is running.

Recovery JSON and heartbeat files are stored beside settings in the per-user
configuration directory. Do not edit them while the app is running. The regular
settings file is separate and has a backup when overwritten.

Before testing on physical hardware, use a second display or keep the Windows
Settings display panel accessible. See the release checklist in README.md.
