#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod design;
mod ui;
fn main() -> eframe::Result {
    #[cfg(windows)]
    {
        let args: Vec<_> = std::env::args_os().collect();
        if args.get(1).is_some_and(|a| a == "--guardian") {
            if let Some(path) = args.get(2) {
                let _ = penumbra_windows::platform::guardian(std::path::Path::new(path));
            }
            return Ok(());
        }
    }
    #[cfg(windows)]
    let Some(_instance) = penumbra_windows::platform::SingleInstance::acquire() else {
        eprintln!("Penumbra is already running. Open it from the notification-area tray.");
        return Ok(());
    };
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_icon(crate::design::icon())
            .with_title("Penumbra")
            .with_inner_size([1040., 760.])
            .with_min_inner_size([800., 600.]),
        ..Default::default()
    };
    eframe::run_native(
        "Penumbra",
        options,
        Box::new(|cc| Ok(Box::new(ui::PenumbraApp::new(cc)))),
    )
}
