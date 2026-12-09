//! The only module allowed to call Win32. Handles never leave their owning thread.
use super::*;
use ::windows::Win32::{
    Media::Audio::{
        Endpoints::IAudioEndpointVolume, IMMDeviceEnumerator, MMDeviceEnumerator, eMultimedia,
        eRender,
    },
    System::Com::{CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx},
};
use std::{
    ffi::c_void,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};
type Handle = isize;
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct WinRect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}
impl From<WinRect> for Rect {
    fn from(r: WinRect) -> Self {
        Self {
            x: r.left,
            y: r.top,
            width: r.right - r.left,
            height: r.bottom - r.top,
        }
    }
}
#[repr(C)]
struct MonitorInfo {
    size: u32,
    monitor: WinRect,
    work: WinRect,
    flags: u32,
    device: [u16; 32],
}
#[repr(C)]
#[derive(Clone, Copy)]
struct Physical {
    handle: Handle,
    description: [u16; 128],
}
#[repr(C)]
struct Point {
    x: i32,
    y: i32,
}
#[repr(C)]
struct Size {
    x: i32,
    y: i32,
}
#[repr(C)]
struct Blend {
    op: u8,
    flags: u8,
    alpha: u8,
    format: u8,
}
#[repr(C)]
struct BitmapHeader {
    size: u32,
    width: i32,
    height: i32,
    planes: u16,
    bits: u16,
    compression: u32,
    image_size: u32,
    xppm: i32,
    yppm: i32,
    used: u32,
    important: u32,
}
#[repr(C)]
struct BitmapInfo {
    header: BitmapHeader,
    colors: [u32; 1],
}
#[repr(C)]
struct WndClass {
    style: u32,
    proc: Option<unsafe extern "system" fn(Handle, u32, usize, isize) -> isize>,
    cls_extra: i32,
    wnd_extra: i32,
    instance: Handle,
    icon: Handle,
    cursor: Handle,
    background: Handle,
    menu: *const u16,
    class: *const u16,
}
#[repr(C)]
struct Message {
    hwnd: Handle,
    message: u32,
    wparam: usize,
    lparam: isize,
    time: u32,
    point: Point,
    private: u32,
}
#[repr(C)]
struct LastInput {
    size: u32,
    time: u32,
}
#[link(name = "user32")]
unsafe extern "system" {
    fn EnumDisplayMonitors(
        dc: Handle,
        clip: *const WinRect,
        callback: Option<unsafe extern "system" fn(Handle, Handle, *mut WinRect, isize) -> i32>,
        data: isize,
    ) -> i32;
    fn GetMonitorInfoW(m: Handle, info: *mut MonitorInfo) -> i32;
    fn GetForegroundWindow() -> Handle;
    fn GetWindowRect(w: Handle, r: *mut WinRect) -> i32;
    fn GetWindowThreadProcessId(w: Handle, p: *mut u32) -> u32;
    fn RegisterClassW(c: *const WndClass) -> u16;
    fn CreateWindowExW(
        ex: u32,
        class: *const u16,
        title: *const u16,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: Handle,
        menu: Handle,
        instance: Handle,
        param: *const c_void,
    ) -> Handle;
    fn DefWindowProcW(w: Handle, m: u32, wp: usize, lp: isize) -> isize;
    fn DestroyWindow(w: Handle) -> i32;
    fn ShowWindow(w: Handle, cmd: i32) -> i32;
    fn SetWindowPos(w: Handle, after: Handle, x: i32, y: i32, cx: i32, cy: i32, flags: u32) -> i32;
    fn SetWindowDisplayAffinity(w: Handle, a: u32) -> i32;
    fn UpdateLayeredWindow(
        w: Handle,
        dst: Handle,
        pos: *const Point,
        size: *const Size,
        src: Handle,
        src_pos: *const Point,
        key: u32,
        blend: *const Blend,
        flags: u32,
    ) -> i32;
    fn RegisterHotKey(w: Handle, id: i32, mods: u32, key: u32) -> i32;
    fn UnregisterHotKey(w: Handle, id: i32) -> i32;
    fn TranslateMessage(message: *const Message) -> i32;
    fn DispatchMessageW(message: *const Message) -> isize;
    fn PeekMessageW(msg: *mut Message, w: Handle, min: u32, max: u32, remove: u32) -> i32;
    fn GetLastInputInfo(info: *mut LastInput) -> i32;
    fn CreatePopupMenu() -> Handle;
    fn AppendMenuW(menu: Handle, flags: u32, id: usize, text: *const u16) -> i32;
    fn TrackPopupMenu(
        menu: Handle,
        flags: u32,
        x: i32,
        y: i32,
        reserved: i32,
        owner: Handle,
        rect: *const WinRect,
    ) -> u32;
    fn DestroyMenu(menu: Handle) -> i32;
    fn GetCursorPos(point: *mut Point) -> i32;
    fn SetForegroundWindow(window: Handle) -> i32;
    fn PostMessageW(window: Handle, message: u32, wp: usize, lp: isize) -> i32;
    fn FindWindowW(class: *const u16, title: *const u16) -> Handle;
    fn CreateIcon(
        instance: Handle,
        width: i32,
        height: i32,
        planes: u8,
        bits: u8,
        and: *const u8,
        xor: *const u8,
    ) -> Handle;
    fn DestroyIcon(icon: Handle) -> i32;

}
#[repr(C)]
struct NotifyIcon {
    size: u32,
    window: Handle,
    id: u32,
    flags: u32,
    message: u32,
    icon: Handle,
    tip: [u16; 128],
    state: u32,
    state_mask: u32,
    info: [u16; 256],
    version: u32,
    title: [u16; 64],
    info_flags: u32,
    guid: [u8; 16],
    balloon_icon: Handle,
}
#[link(name = "shell32")]
unsafe extern "system" {
    fn Shell_NotifyIconW(message: u32, data: *const NotifyIcon) -> i32;
}
static TRAY_SENDER: std::sync::OnceLock<std::sync::Mutex<Option<mpsc::Sender<Action>>>> =
    std::sync::OnceLock::new();
fn send_tray(action: Action) {
    if let Some(lock) = TRAY_SENDER.get()
        && let Ok(sender) = lock.lock()
        && let Some(sender) = sender.as_ref()
    {
        let _ = sender.send(action);
    }
}
fn show_main_window() {
    unsafe {
        let window = FindWindowW(std::ptr::null(), wide("Penumbra").as_ptr());
        if window != 0 {
            ShowWindow(window, 9);
            SetForegroundWindow(window);
        }
    }
}
unsafe extern "system" fn tray_proc(window: Handle, message: u32, wp: usize, lp: isize) -> isize {
    if message == 0x8001 {
        if lp as u32 == 0x202 || lp as u32 == 0x203 {
            show_main_window();
            send_tray(Action::Show);
        }
        if lp as u32 == 0x205 {
            let menu = unsafe { CreatePopupMenu() };
            for (id, label) in [
                (1, "Open Penumbra"),
                (2, "Pause / resume"),
                (3, "Restore display effects"),
                (4, "Quit and restore"),
            ] {
                unsafe {
                    AppendMenuW(menu, 0, id, wide(label).as_ptr());
                }
            }
            let mut point = Point { x: 0, y: 0 };
            unsafe {
                GetCursorPos(&mut point);
                SetForegroundWindow(window);
            }
            let selected = unsafe {
                TrackPopupMenu(
                    menu,
                    0x100 | 0x2,
                    point.x,
                    point.y,
                    0,
                    window,
                    std::ptr::null(),
                )
            };
            unsafe {
                DestroyMenu(menu);
                PostMessageW(window, 0, 0, 0);
            }
            let action = match selected {
                1 => Some(Action::Show),
                2 => Some(Action::Toggle),
                3 => Some(Action::Restore),
                4 => Some(Action::Quit),
                _ => None,
            };
            if let Some(action) = action {
                show_main_window();
                send_tray(action);
            }
        }
        return 0;
    }
    unsafe { DefWindowProcW(window, message, wp, lp) }
}
struct NativeTray {
    window: Handle,
    icon: Handle,
}
impl NativeTray {
    fn new(sender: mpsc::Sender<Action>) -> Option<Self> {
        *TRAY_SENDER
            .get_or_init(|| std::sync::Mutex::new(None))
            .lock()
            .ok()? = Some(sender);
        let class = wide("PenumbraTrayCommands");
        let instance = unsafe { GetModuleHandleW(std::ptr::null()) };
        let cls = WndClass {
            style: 0,
            proc: Some(tray_proc),
            cls_extra: 0,
            wnd_extra: 0,
            instance,
            icon: 0,
            cursor: 0,
            background: 0,
            menu: std::ptr::null(),
            class: class.as_ptr(),
        };
        unsafe {
            RegisterClassW(&cls);
        }
        let window = unsafe {
            CreateWindowExW(
                0x80,
                class.as_ptr(),
                class.as_ptr(),
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                instance,
                std::ptr::null(),
            )
        };
        if window == 0 {
            return None;
        }
        let mut pixels = vec![0u8; 32 * 32 * 4];
        let mut mask = [255u8; 128];
        for y in 0..32 {
            for x in 0..32 {
                if (x as f32 - 15.5).hypot(y as f32 - 15.5) < 12. {
                    let i = (y * 32 + x) * 4;
                    pixels[i] = 112;
                    pixels[i + 1] = 185;
                    pixels[i + 2] = 235;
                    pixels[i + 3] = 255;
                    mask[y * 4 + x / 8] &= !(0x80 >> (x % 8));
                }
            }
        }
        let icon = unsafe { CreateIcon(instance, 32, 32, 1, 32, mask.as_ptr(), pixels.as_ptr()) };
        let mut data: NotifyIcon = unsafe { std::mem::zeroed() };
        data.size = std::mem::size_of::<NotifyIcon>() as u32;
        data.window = window;
        data.id = 1;
        data.flags = 1 | 2 | 4;
        data.message = 0x8001;
        data.icon = icon;
        let tip = wide("Penumbra — a little less glare");
        data.tip[..tip.len()].copy_from_slice(&tip);
        if icon == 0 || unsafe { Shell_NotifyIconW(0, &data) } == 0 {
            unsafe {
                if icon != 0 {
                    DestroyIcon(icon);
                }
                DestroyWindow(window);
            }
            return None;
        }
        Some(Self { window, icon })
    }
}
impl Drop for NativeTray {
    fn drop(&mut self) {
        let mut data: NotifyIcon = unsafe { std::mem::zeroed() };
        data.size = std::mem::size_of::<NotifyIcon>() as u32;
        data.window = self.window;
        data.id = 1;
        unsafe {
            Shell_NotifyIconW(2, &data);
            DestroyIcon(self.icon);
            DestroyWindow(self.window);
        }
        if let Some(lock) = TRAY_SENDER.get()
            && let Ok(mut value) = lock.lock()
        {
            *value = None;
        }
    }
}
#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateDCW(
        driver: *const u16,
        device: *const u16,
        output: *const u16,
        data: *const c_void,
    ) -> Handle;
    fn DeleteDC(dc: Handle) -> i32;
    fn GetDeviceGammaRamp(dc: Handle, ramp: *mut c_void) -> i32;
    fn SetDeviceGammaRamp(dc: Handle, ramp: *const c_void) -> i32;
    fn CreateCompatibleDC(dc: Handle) -> Handle;
    fn CreateDIBSection(
        dc: Handle,
        info: *const BitmapInfo,
        usage: u32,
        bits: *mut *mut c_void,
        section: Handle,
        offset: u32,
    ) -> Handle;
    fn SelectObject(dc: Handle, obj: Handle) -> Handle;
    fn DeleteObject(obj: Handle) -> i32;
}
#[link(name = "dxva2")]
unsafe extern "system" {
    fn GetNumberOfPhysicalMonitorsFromHMONITOR(m: Handle, count: *mut u32) -> i32;
    fn GetPhysicalMonitorsFromHMONITOR(m: Handle, count: u32, out: *mut Physical) -> i32;
    fn DestroyPhysicalMonitors(count: u32, p: *const Physical) -> i32;
    fn GetMonitorBrightness(m: Handle, min: *mut u32, current: *mut u32, max: *mut u32) -> i32;
    fn SetMonitorBrightness(m: Handle, value: u32) -> i32;
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(name: *const u16) -> Handle;
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> Handle;
    fn QueryFullProcessImageNameW(p: Handle, flags: u32, path: *mut u16, len: *mut u32) -> i32;
    fn CloseHandle(h: Handle) -> i32;
    fn WaitForSingleObject(h: Handle, ms: u32) -> u32;
    fn GetTickCount() -> u32;
    fn CreateMutexW(attributes: *const c_void, initial: i32, name: *const u16) -> Handle;
    fn GetLastError() -> u32;
    fn ReplaceFileW(
        replaced: *const u16,
        replacement: *const u16,
        backup: *const u16,
        flags: u32,
        exclude: *const c_void,
        reserved: *const c_void,
    ) -> i32;
}
#[link(name = "Magnification")]
unsafe extern "system" {
    fn MagInitialize() -> i32;
    fn MagUninitialize() -> i32;
    fn MagGetFullscreenColorEffect(effect: *mut f32) -> i32;
    fn MagSetFullscreenColorEffect(effect: *const f32) -> i32;
}
pub struct SingleInstance(Handle);
impl SingleInstance {
    pub fn acquire() -> Option<Self> {
        let handle = unsafe {
            CreateMutexW(
                std::ptr::null(),
                0,
                wide("Local\\PenumbraWindowsDisplayOwner").as_ptr(),
            )
        };
        if handle == 0 {
            return None;
        }
        if unsafe { GetLastError() } == 183 {
            unsafe { CloseHandle(handle) };
            None
        } else {
            Some(Self(handle))
        }
    }
}
impl Drop for SingleInstance {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
fn decode(s: &[u16]) -> String {
    String::from_utf16_lossy(&s[..s.iter().position(|c| *c == 0).unwrap_or(s.len())])
}
fn dc_for(id: &str) -> Handle {
    unsafe {
        CreateDCW(
            wide("DISPLAY").as_ptr(),
            wide(id).as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
        )
    }
}
unsafe extern "system" fn enumerate(
    handle: Handle,
    _: Handle,
    _: *mut WinRect,
    data: isize,
) -> i32 {
    let mut info: MonitorInfo = unsafe { std::mem::zeroed() };
    info.size = std::mem::size_of::<MonitorInfo>() as u32;
    if unsafe { GetMonitorInfoW(handle, &mut info) } != 0 {
        unsafe { &mut *(data as *mut Vec<(Handle, String, Rect)>) }.push((
            handle,
            decode(&info.device),
            info.monitor.into(),
        ));
    }
    1
}
fn displays() -> Vec<(Handle, String, Rect)> {
    let mut v = vec![];
    unsafe {
        EnumDisplayMonitors(
            0,
            std::ptr::null(),
            Some(enumerate),
            &mut v as *mut _ as isize,
        )
    };
    v
}
fn brightness(handle: Handle) -> Option<(u32, u32, u32)> {
    let (mut a, mut b, mut c) = (0, 0, 0);
    (unsafe { GetMonitorBrightness(handle, &mut a, &mut b, &mut c) } != 0).then_some((a, b, c))
}
#[derive(Serialize, Deserialize)]
struct Snapshot {
    pid: u32,
    displays: Vec<Saved>,
    matrix: Option<Vec<f32>>,
}
#[derive(Serialize, Deserialize)]
struct Saved {
    id: String,
    ramp: Option<Vec<Vec<u16>>>,
    brightness: Vec<u32>,
}
struct Display {
    info: Monitor,
    dc: Handle,
    baseline: Option<Ramp>,
    last: Option<Ramp>,
    physical: Vec<Physical>,
    brightness: Vec<(u32, u32, u32)>,
    hardware_changed: bool,
    last_hardware: Option<u32>,
    overlay: Handle,
    last_profile: Option<String>,
}
impl Display {
    fn capture(handle: Handle, id: String, rect: Rect) -> Self {
        let dc = dc_for(&id);
        let mut ramp = crate::tone::identity();
        let gamma =
            dc != 0 && unsafe { GetDeviceGammaRamp(dc, &mut ramp as *mut _ as *mut c_void) } != 0;
        let mut n = 0;
        let mut physical = vec![];
        if unsafe { GetNumberOfPhysicalMonitorsFromHMONITOR(handle, &mut n) } != 0
            && n < 32
            && n > 0
        {
            physical = vec![
                Physical {
                    handle: 0,
                    description: [0; 128]
                };
                n as usize
            ];
            if unsafe { GetPhysicalMonitorsFromHMONITOR(handle, n, physical.as_mut_ptr()) } == 0 {
                physical.clear();
            }
        }
        let levels: Vec<_> = physical
            .iter()
            .map(|m| brightness(m.handle).unwrap_or((0, 0, 0)))
            .collect();
        let name = physical
            .first()
            .map(|m| decode(&m.description))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| id.clone());
        Self {
            info: Monitor {
                id,
                name,
                rect,
                gamma,
                hardware_brightness: levels.iter().any(|(a, _, c)| c > a),
            },
            dc,
            baseline: gamma.then_some(ramp),
            last: None,
            physical,
            brightness: levels,
            hardware_changed: false,
            last_hardware: None,
            overlay: 0,
            last_profile: None,
        }
    }
    fn restore(&mut self) {
        if self.last.take().is_some()
            && let Some(ramp) = &self.baseline
        {
            unsafe { SetDeviceGammaRamp(self.dc, ramp as *const _ as *const c_void) };
        }
        if self.hardware_changed {
            for (m, (_, b, _)) in self.physical.iter().zip(&self.brightness) {
                unsafe { SetMonitorBrightness(m.handle, *b) };
            }
        }
        self.hardware_changed = false;
        self.last_hardware = None;
        if self.overlay != 0 {
            unsafe { DestroyWindow(self.overlay) };
            self.overlay = 0;
        }
        self.last_profile = None;
    }
}
impl Drop for Display {
    fn drop(&mut self) {
        self.restore();
        unsafe {
            if !self.physical.is_empty() {
                DestroyPhysicalMonitors(self.physical.len() as u32, self.physical.as_ptr());
            }
            if self.dc != 0 {
                DeleteDC(self.dc);
            }
        }
    }
}
unsafe extern "system" fn overlay_proc(w: Handle, m: u32, wp: usize, lp: isize) -> isize {
    if m == 0x84 {
        return -1;
    }
    unsafe { DefWindowProcW(w, m, wp, lp) }
}
fn draw_overlay(d: &mut Display, o: &Overlay) -> Result<(), String> {
    let active = o.opacity > 0.001
        || o.profile.matte > 0.001
        || o.profile.paper > 0.001
        || o.focus.is_some();
    if !active {
        if d.overlay != 0 {
            unsafe { DestroyWindow(d.overlay) };
            d.overlay = 0;
        }
        return Ok(());
    }
    let r = &d.info.rect;
    let w = r.width.max(1) as usize;
    let h = r.height.max(1) as usize;
    if w * h > 40_000_000 {
        return Err("Monitor exceeds overlay memory limit".into());
    }
    if d.overlay == 0 {
        let name = wide("PenumbraVeil");
        let instance = unsafe { GetModuleHandleW(std::ptr::null()) };
        let cls = WndClass {
            style: 0,
            proc: Some(overlay_proc),
            cls_extra: 0,
            wnd_extra: 0,
            instance,
            icon: 0,
            cursor: 0,
            background: 0,
            menu: std::ptr::null(),
            class: name.as_ptr(),
        };
        unsafe { RegisterClassW(&cls) };
        d.overlay = unsafe {
            CreateWindowExW(
                0x80000 | 0x20 | 0x80 | 0x8000000,
                name.as_ptr(),
                name.as_ptr(),
                0x80000000,
                r.x,
                r.y,
                r.width,
                r.height,
                0,
                0,
                instance,
                std::ptr::null(),
            )
        };
        if d.overlay == 0 {
            return Err("Windows could not create the display veil".into());
        }
        unsafe {
            SetWindowDisplayAffinity(d.overlay, 0x11);
        }
    }
    let mut bits = std::ptr::null_mut();
    let info = BitmapInfo {
        header: BitmapHeader {
            size: 40,
            width: r.width,
            height: -r.height,
            planes: 1,
            bits: 32,
            compression: 0,
            image_size: 0,
            xppm: 0,
            yppm: 0,
            used: 0,
            important: 0,
        },
        colors: [0],
    };
    let dc = unsafe { CreateCompatibleDC(0) };
    if dc == 0 {
        return Err("Could not allocate overlay surface".into());
    }
    let bitmap = unsafe { CreateDIBSection(dc, &info, 0, &mut bits, 0, 0) };
    if bitmap == 0 || bits.is_null() {
        unsafe { DeleteDC(dc) };
        return Err("Could not allocate overlay pixels".into());
    }
    let old = unsafe { SelectObject(dc, bitmap) };
    let pixels = unsafe { std::slice::from_raw_parts_mut(bits as *mut u32, w * h) };
    for y in 0..h {
        for x in 0..w {
            let mut alpha = o.opacity;
            let paper = o.profile.paper.max(o.profile.matte * 0.08);
            let grain = (((x as u32).wrapping_mul(374761393) ^ (y as u32).wrapping_mul(668265263))
                .wrapping_mul(1274126177)
                >> 24) as f32
                / 255.;
            let texture = o.profile.matte * o.profile.grain * grain * 0.06;
            let edge = ((x as f32 / w as f32 - 0.5).powi(2) + (y as f32 / h as f32 - 0.5).powi(2))
                * o.profile.vignette
                * o.profile.matte
                * 0.4;
            if let Some(f) = &o.focus {
                let px = r.x + x as i32;
                let py = r.y + y as i32;
                let dx = (f.x - px).max(0).max(px - f.x - f.width) as f32;
                let dy = (f.y - py).max(0).max(py - f.y - f.height) as f32;
                alpha =
                    1. - (1. - alpha) * (1. - o.focus_amount * (dx.hypot(dy) / 24.).clamp(0., 1.));
            }
            alpha = 1. - (1. - alpha) * (1. - paper * 0.18) * (1. - texture - edge).clamp(0., 1.);
            let a = (alpha.clamp(0., 0.992) * 255.) as u32;
            let tint = if alpha > 0. { paper * 0.18 / alpha } else { 0. };
            let red = (255. * tint * alpha) as u32;
            let green = (242. * tint * alpha) as u32;
            let blue = (214. * tint * alpha) as u32;
            pixels[y * w + x] = (a << 24) | (red.min(a) << 16) | (green.min(a) << 8) | blue.min(a);
        }
    }
    let result = unsafe {
        UpdateLayeredWindow(
            d.overlay,
            0,
            &Point { x: r.x, y: r.y },
            &Size {
                x: r.width,
                y: r.height,
            },
            dc,
            &Point { x: 0, y: 0 },
            0,
            &Blend {
                op: 0,
                flags: 0,
                alpha: 255,
                format: 1,
            },
            2,
        )
    };
    unsafe {
        SelectObject(dc, old);
        DeleteObject(bitmap);
        DeleteDC(dc);
        SetWindowPos(d.overlay, -1, r.x, r.y, r.width, r.height, 0x10 | 0x40);
        ShowWindow(d.overlay, 8);
    }
    if result == 0 {
        Err("Windows rejected the overlay surface".into())
    } else {
        Ok(())
    }
}
pub struct Backend {
    displays: Vec<Display>,
    rx: mpsc::Receiver<Action>,
    stop: Arc<AtomicBool>,
    keys: Arc<AtomicBool>,
    warnings: Vec<String>,
    marker: std::path::PathBuf,
    last_heartbeat: Instant,
    last_verify: Instant,
    key_warnings: Arc<std::sync::Mutex<Vec<String>>>,
    matrix: Option<[f32; 25]>,
    last_color: Option<crate::tone::ColorMatrix>,
    color_error: Option<String>,
    guardian_ok: bool,
    runtime_initialized: bool,
    guardian_process: Option<std::process::Child>,
    tray: Option<NativeTray>,
}
impl Default for Backend {
    fn default() -> Self {
        Self::new()
    }
}
impl Backend {
    pub fn new() -> Self {
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let runtime_initialized = unsafe {
            ::windows::Win32::System::WinRT::RoInitialize(
                ::windows::Win32::System::WinRT::RO_INIT_SINGLETHREADED,
            )
        }
        .is_ok();
        let mut ds = vec![];
        for (h, id, r) in displays() {
            ds.push(Display::capture(h, id, r));
        }
        let matrix = if unsafe { MagInitialize() } != 0 {
            let mut m = [0.; 25];
            if unsafe { MagGetFullscreenColorEffect(m.as_mut_ptr()) } != 0 {
                Some(m)
            } else {
                None
            }
        } else {
            None
        };
        let marker =
            crate::storage::directory().join(format!("recovery-{}.json", std::process::id()));
        let (tx, rx) = mpsc::channel();
        let tray = NativeTray::new(tx.clone());
        let stop = Arc::new(AtomicBool::new(false));
        let keys = Arc::new(AtomicBool::new(true));
        let key_warnings = Arc::new(std::sync::Mutex::new(Vec::new()));
        let kw = key_warnings.clone();
        let st = stop.clone();
        let ks = keys.clone();
        thread::spawn(move || {
            let bindings = [
                (0x30, 7, Action::Restore),
                (0x50, 3, Action::Toggle),
                (0x52, 3, Action::Read),
                (0x46, 3, Action::Focus),
                (0x44, 3, Action::DarkRoom),
                (0x26, 3, Action::Brighter),
                (0x28, 3, Action::Dimmer),
                (0x25, 3, Action::Warmer),
                (0x27, 3, Action::Cooler),
            ];
            if unsafe { RegisterHotKey(0, 0, 7 | 0x4000, 0x30) } == 0
                && let Ok(mut warnings) = kw.lock()
            {
                warnings.push(
                    "Emergency restore shortcut is already in use. Keep tray Restore accessible."
                        .into(),
                );
            }
            let mut registered = false;
            while !st.load(Ordering::Relaxed) {
                let enabled = ks.load(Ordering::Relaxed);
                if enabled != registered {
                    for (i, (key, mods, _)) in bindings.iter().enumerate().skip(1) {
                        unsafe {
                            if enabled {
                                if RegisterHotKey(0, i as i32, *mods | 0x4000, *key) == 0
                                    && let Ok(mut warnings) = kw.lock()
                                {
                                    warnings.push(format!("Shortcut {key:#x} is already in use. Use the tray or window controls instead."));
                                }
                            } else {
                                UnregisterHotKey(0, i as i32);
                            }
                        }
                    }
                    registered = enabled;
                }
                let mut msg: Message = unsafe { std::mem::zeroed() };
                while unsafe { PeekMessageW(&mut msg, 0, 0x312, 0x312, 1) } != 0 {
                    if let Some((_, _, a)) = bindings.get(msg.wparam) {
                        let _ = tx.send(*a);
                    }
                }
                thread::sleep(Duration::from_millis(40));
            }
            for i in 0..bindings.len() {
                unsafe { UnregisterHotKey(0, i as i32) };
            }
        });
        let mut out = Self {
            displays: ds,
            rx,
            stop,
            keys,
            warnings: vec![],
            marker,
            last_heartbeat: Instant::now(),
            last_verify: Instant::now(),
            key_warnings,
            matrix,
            last_color: None,
            color_error: None,
            guardian_ok: false,
            runtime_initialized,
            guardian_process: None,
            tray,
        };
        out.arm_guardian();
        out
    }
    fn arm_guardian(&mut self) {
        if let Some(mut child) = self.guardian_process.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        let _ = std::fs::remove_file(self.marker.with_extension("disarmed"));
        let _ = std::fs::remove_file(self.marker.with_extension("ready"));
        let snapshot = Snapshot {
            pid: std::process::id(),
            displays: self
                .displays
                .iter()
                .map(|d| Saved {
                    id: d.info.id.clone(),
                    ramp: d
                        .baseline
                        .as_ref()
                        .map(|r| r.iter().map(|c| c.to_vec()).collect()),
                    brightness: d.brightness.iter().map(|(_, v, _)| *v).collect(),
                })
                .collect(),
            matrix: self.matrix.map(|m| m.to_vec()),
        };
        let result = (|| -> Result<(), String> {
            std::fs::create_dir_all(crate::storage::directory()).map_err(|e| e.to_string())?;
            std::fs::write(
                &self.marker,
                serde_json::to_vec(&snapshot).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
            std::fs::write(self.marker.with_extension("heartbeat"), b"alive")
                .map_err(|e| e.to_string())?;
            use std::os::windows::process::CommandExt;
            let child =
                std::process::Command::new(std::env::current_exe().map_err(|e| e.to_string())?)
                    .arg("--guardian")
                    .arg(&self.marker)
                    .creation_flags(0x08000000)
                    .spawn()
                    .map_err(|e| e.to_string())?;
            self.guardian_process = Some(child);
            let start = Instant::now();
            while !self.marker.with_extension("ready").exists() {
                if start.elapsed() > Duration::from_secs(3) {
                    return Err("Recovery companion did not acknowledge startup".into());
                }
                thread::sleep(Duration::from_millis(20));
            }
            Ok(())
        })();
        self.guardian_ok = result.is_ok();
        if let Err(e) = result {
            self.warnings.push(format!(
                "Display changes disabled: recovery companion could not start: {e}"
            ));
        }
    }
    pub fn has_tray(&self) -> bool {
        self.tray.is_some()
    }
    pub fn monitors(&self) -> Vec<Monitor> {
        self.displays.iter().map(|d| d.info.clone()).collect()
    }
    pub fn apply(
        &mut self,
        id: &str,
        p: &Profile,
        o: &Overlay,
        hardware: bool,
    ) -> Result<(), String> {
        if !self.guardian_ok || self.marker.with_extension("disarmed").exists() {
            self.restore();
            return Err("Recovery guard restored your display after a stall. Restart Penumbra to enable effects.".into());
        }
        let Some(d) = self.displays.iter_mut().find(|d| d.info.id == id) else {
            return Ok(());
        };
        let mut gamma_profile = crate::tone::gamma_profile(p);
        if hardware && d.info.hardware_brightness {
            d.hardware_changed = true;
            for (m, (min, base, max)) in d.physical.iter().zip(&d.brightness) {
                if max > min {
                    let target =
                        (*min as f32 + (*base - *min) as f32 * p.brightness.max(0.15)) as u32;
                    if d.last_hardware != Some((p.brightness.max(0.15) * 10000.) as u32)
                        && unsafe { SetMonitorBrightness(m.handle, target) } == 0
                    {
                        return Err(format!("{} rejected hardware brightness", d.info.name));
                    }
                    d.hardware_changed = true;
                }
            }
            d.last_hardware = Some((p.brightness.max(0.15) * 10000.) as u32);
            d.hardware_changed = true;
            gamma_profile.brightness = (p.brightness / p.brightness.max(0.15)).max(0.6);
        } else if d.hardware_changed {
            for (m, (_, base, _)) in d.physical.iter().zip(&d.brightness) {
                unsafe { SetMonitorBrightness(m.handle, *base) };
            }
            d.hardware_changed = false;
            d.last_hardware = None;
        }
        let mut gamma_error = None;
        if let Some(base) = &d.baseline
            && d.info.gamma
        {
            let ramp = crate::tone::ramp(&gamma_profile, base);
            if d.last.as_ref() != Some(&ramp) {
                if ramp == *base && d.last.is_none() {
                } else if unsafe { SetDeviceGammaRamp(d.dc, &ramp as *const _ as *const c_void) }
                    != 0
                {
                    d.last = Some(ramp);
                } else {
                    d.info.gamma = false;
                    gamma_error = Some(format!(
                        "{}: driver rejected gamma (HDR, Night light or display driver may own it). Overlay dimming remains available.",
                        d.info.name
                    ));
                }
            }
        }
        let signature = format!(
            "{}:{}:{}:{}:{}:{}:{:?}",
            (o.opacity * 255.).round(),
            (o.profile.paper * 255.).round(),
            (o.profile.matte * 255.).round(),
            (o.profile.grain * 255.).round(),
            (o.profile.vignette * 255.).round(),
            (o.focus_amount * 255.).round(),
            o.focus
        );
        if d.last_profile.as_ref() != Some(&signature) {
            draw_overlay(d, o)?;
            d.last_profile = Some(signature);
        }
        if let Some(e) = gamma_error {
            Err(e)
        } else {
            Ok(())
        }
    }
    pub fn restore_monitor(&mut self, id: &str) {
        if let Some(d) = self.displays.iter_mut().find(|d| d.info.id == id) {
            d.restore();
        }
    }
    pub fn restore(&mut self) {
        for d in &mut self.displays {
            d.restore();
        }
        let _ = self.color_effects(0., false);
    }
    pub fn tick(&mut self) {
        let mut message: Message = unsafe { std::mem::zeroed() };
        while unsafe { PeekMessageW(&mut message, 0, 0, 0, 1) } != 0 {
            unsafe {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }

        if self.last_heartbeat.elapsed() > Duration::from_secs(1) {
            let _ = std::fs::write(self.marker.with_extension("heartbeat"), b"alive");
            self.last_heartbeat = Instant::now();
        }
        if self.last_verify.elapsed() > Duration::from_secs(5) {
            self.last_verify = Instant::now();
            if let Some(last) = self.last_color {
                let mut actual = [0.; 25];
                if unsafe { MagGetFullscreenColorEffect(actual.as_mut_ptr()) } != 0
                    && !crate::tone::matrix_matches(&actual, &last)
                {
                    // Respect a new owner instead of fighting it every frame.
                    self.last_color = None;
                    self.color_error = Some("Another app changed the desktop color filter. Contrast is suspended; refresh displays to retry.".into());
                }
            }
            let topology = displays();
            if topology.len() != self.displays.len()
                || topology.iter().any(|(_, id, rect)| {
                    !self
                        .displays
                        .iter()
                        .any(|d| d.info.id == *id && d.info.rect == *rect)
                })
            {
                let _ = self.refresh();
                return;
            }
            for d in &mut self.displays {
                if let Some(last) = d.last {
                    let mut actual = crate::tone::identity();
                    if unsafe { GetDeviceGammaRamp(d.dc, &mut actual as *mut _ as *mut c_void) }
                        != 0
                        && actual
                            .iter()
                            .flatten()
                            .zip(last.iter().flatten())
                            .any(|(a, b)| a.abs_diff(*b) > 514)
                    {
                        d.restore();
                        self.warnings.push(format!("{}: another app changed gamma. Gamma effects suspended; contrast remains independent. Refresh displays to retry warmth and tone controls.",d.info.name));
                        d.info.gamma = false;
                        d.baseline = None;
                    }
                }
            }
        }
    }
    pub fn refresh(&mut self) -> Result<(), String> {
        self.restore();
        self.color_error = None;
        if self.matrix.is_some() {
            let mut current = [0.; 25];
            if unsafe { MagGetFullscreenColorEffect(current.as_mut_ptr()) } != 0 {
                self.matrix = Some(current);
            }
        }
        self.displays.clear();
        for (h, id, r) in displays() {
            self.displays.push(Display::capture(h, id, r));
        }
        self.arm_guardian();
        Ok(())
    }
    pub fn foreground(&self) -> Foreground {
        unsafe {
            let w = GetForegroundWindow();
            let mut r = WinRect::default();
            let valid = GetWindowRect(w, &mut r) != 0;
            let rect: Rect = r.into();
            let mut pid = 0;
            GetWindowThreadProcessId(w, &mut pid);
            let process = OpenProcess(0x1000, 0, pid);
            let mut path = [0u16; 32768];
            let mut len = path.len() as u32;
            let mut executable = String::new();
            if process != 0 {
                if QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut len) != 0 {
                    executable =
                        std::path::Path::new(&String::from_utf16_lossy(&path[..len as usize]))
                            .file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .to_lowercase();
                }
                CloseHandle(process);
            }
            let fullscreen = valid
                && self.displays.iter().any(|d| {
                    let m = &d.info.rect;
                    (rect.x - m.x).abs() <= 2
                        && (rect.y - m.y).abs() <= 2
                        && (rect.width - m.width).abs() <= 2
                        && (rect.height - m.height).abs() <= 2
                });
            let mut input = LastInput { size: 8, time: 0 };
            GetLastInputInfo(&mut input);
            Foreground {
                executable,
                rect: valid.then_some(rect),
                fullscreen,
                idle_seconds: GetTickCount().wrapping_sub(input.time) / 1000,
            }
        }
    }
    pub fn actions(&self) -> Vec<Action> {
        self.rx.try_iter().collect()
    }
    pub fn hotkeys(&mut self, enabled: bool) {
        self.keys.store(enabled, Ordering::Relaxed);
    }
    fn endpoint(&self) -> Result<IAudioEndpointVolume, String> {
        unsafe {
            let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                .map_err(|e| e.to_string())?;
            let device = e
                .GetDefaultAudioEndpoint(eRender, eMultimedia)
                .map_err(|e| e.to_string())?;
            device.Activate(CLSCTX_ALL, None).map_err(|e| e.to_string())
        }
    }
    pub fn volume(&self) -> Result<f32, String> {
        unsafe {
            self.endpoint()?
                .GetMasterVolumeLevelScalar()
                .map_err(|e| e.to_string())
        }
    }
    pub fn set_volume(&self, v: f32) -> Result<(), String> {
        unsafe {
            self.endpoint()?
                .SetMasterVolumeLevelScalar(v.clamp(0., 1.), std::ptr::null())
                .map_err(|e| e.to_string())
        }
    }
    pub fn lux(&self) -> Option<f32> {
        use ::windows::Devices::Sensors::LightSensor;
        LightSensor::GetDefault()
            .ok()?
            .GetCurrentReading()
            .ok()?
            .IlluminanceInLux()
            .ok()
    }
    pub fn color_effects(&mut self, contrast: f32, grayscale: bool) -> Result<(), String> {
        let neutral = contrast == 0. && !grayscale;
        if neutral && self.last_color.is_none() {
            return Ok(());
        }
        if !neutral {
            if !self.guardian_ok || self.marker.with_extension("disarmed").exists() {
                return Err(
                    "Recovery guard restored your display. Restart Penumbra to enable contrast."
                        .into(),
                );
            }
            if let Some(error) = &self.color_error {
                return Err(error.clone());
            }
        }
        let Some(base) = self.matrix else {
            let error =
                "Windows desktop color transforms are unavailable. Contrast cannot be applied."
                    .to_string();
            self.color_error = Some(error.clone());
            return Err(error);
        };
        let target = crate::tone::color_matrix(contrast, grayscale, &base);
        if self.last_color.as_ref() == Some(&target) {
            return Ok(());
        }
        let result = unsafe { MagSetFullscreenColorEffect(target.as_ptr()) };
        if result == 0 {
            let error =
                "Windows rejected the desktop color transform. Refresh displays to retry contrast."
                    .to_string();
            self.color_error = Some(error.clone());
            return Err(error);
        }
        self.last_color = if neutral { None } else { Some(target) };
        let mut actual = [0.; 25];
        if !neutral
            && (unsafe { MagGetFullscreenColorEffect(actual.as_mut_ptr()) } == 0
                || !crate::tone::matrix_matches(&actual, &target))
        {
            // A successful API return alone does not prove the filter is active.
            unsafe {
                MagSetFullscreenColorEffect(base.as_ptr());
            }
            self.last_color = None;
            let error = "Windows did not retain the contrast filter. Refresh displays to retry."
                .to_string();
            self.color_error = Some(error.clone());
            return Err(error);
        }
        Ok(())
    }
    pub fn color_status(&self) -> String {
        if let Some(error) = &self.color_error {
            format!("Contrast: {error}")
        } else if self.matrix.is_none() {
            "Contrast: Windows desktop color transforms are unavailable.".into()
        } else if self.last_color.is_some() {
            "Contrast: desktop color transform active and verified.".into()
        } else {
            "Contrast: desktop color transform ready (currently neutral or paused).".into()
        }
    }
    pub fn login(&self, on: bool) -> Result<(), String> {
        use winreg::{RegKey, enums::HKEY_CURRENT_USER};
        let (key, _) = RegKey::predef(HKEY_CURRENT_USER)
            .create_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Run")
            .map_err(|e| e.to_string())?;
        if on {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            key.set_value("Penumbra", &format!("\"{}\" --background", exe.display()))
                .map_err(|e| e.to_string())
        } else {
            match key.delete_value("Penumbra") {
                Ok(()) => Ok(()),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                Err(e) => Err(e.to_string()),
            }
        }
    }
    pub fn diagnostics(&self) -> Vec<String> {
        let mut warnings: Vec<_> = self.warnings.iter().rev().take(8).cloned().collect();
        if let Ok(keys) = self.key_warnings.lock() {
            warnings.extend(keys.iter().take(9).cloned());
        }
        warnings
    }
}
impl Drop for Backend {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.restore();
        if let Some(mut child) = self.guardian_process.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        let _ = std::fs::remove_file(self.marker.with_extension("ready"));
        let _ = std::fs::remove_file(&self.marker);
        let _ = std::fs::remove_file(self.marker.with_extension("heartbeat"));
        unsafe {
            MagUninitialize();
            if self.runtime_initialized {
                ::windows::Win32::System::WinRT::RoUninitialize();
            }
        }
    }
}
pub fn atomic_replace(temp: &Path, path: &Path) -> Result<(), String> {
    if !path.exists() {
        return std::fs::rename(temp, path).map_err(|e| e.to_string());
    }
    if unsafe {
        ReplaceFileW(
            wide(&path.to_string_lossy()).as_ptr(),
            wide(&temp.to_string_lossy()).as_ptr(),
            std::ptr::null(),
            0,
            std::ptr::null(),
            std::ptr::null(),
        )
    } == 0
    {
        Err(std::io::Error::last_os_error().to_string())
    } else {
        Ok(())
    }
}
fn restore_snapshot(snapshot: &Snapshot) {
    for (h, id, _) in displays() {
        if let Some(s) = snapshot.displays.iter().find(|s| s.id == id) {
            if let Some(rows) = &s.ramp
                && rows.len() == 3
                && rows.iter().all(|r| r.len() == 256)
            {
                let ramp: Ramp = std::array::from_fn(|c| std::array::from_fn(|i| rows[c][i]));
                let dc = dc_for(&id);
                if dc != 0 {
                    unsafe {
                        SetDeviceGammaRamp(dc, &ramp as *const _ as *const c_void);
                        DeleteDC(dc);
                    }
                }
            }
            let mut n = 0;
            if unsafe { GetNumberOfPhysicalMonitorsFromHMONITOR(h, &mut n) } != 0 && n > 0 && n < 32
            {
                let mut p = vec![
                    Physical {
                        handle: 0,
                        description: [0; 128]
                    };
                    n as usize
                ];
                if unsafe { GetPhysicalMonitorsFromHMONITOR(h, n, p.as_mut_ptr()) } != 0 {
                    for (m, v) in p.iter().zip(&s.brightness) {
                        unsafe { SetMonitorBrightness(m.handle, *v) };
                    }
                    unsafe { DestroyPhysicalMonitors(n, p.as_ptr()) };
                }
            }
        }
    }
    if let Some(matrix) = &snapshot.matrix
        && matrix.len() == 25
        && unsafe { MagInitialize() } != 0
    {
        unsafe {
            MagSetFullscreenColorEffect(matrix.as_ptr());
            MagUninitialize();
        }
    }
}
pub fn guardian(path: &Path) -> Result<(), String> {
    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    let snapshot: Snapshot = serde_json::from_slice(&data).map_err(|e| e.to_string())?;
    let process = unsafe { OpenProcess(0x100000, 0, snapshot.pid) };
    if process == 0 {
        return Err("Parent process is not available".into());
    }
    std::fs::write(path.with_extension("ready"), b"ready").map_err(|e| e.to_string())?;
    loop {
        if !path.exists() {
            break;
        }
        let dead = unsafe { WaitForSingleObject(process, 1000) } == 0;
        let stale = std::fs::metadata(path.with_extension("heartbeat"))
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|e| e > Duration::from_secs(15));
        if dead || stale {
            restore_snapshot(&snapshot);
            let _ = std::fs::write(path.with_extension("disarmed"), b"restored");
            if dead {
                let _ = std::fs::remove_file(path);
                break;
            }
        }
    }
    unsafe { CloseHandle(process) };
    Ok(())
}
