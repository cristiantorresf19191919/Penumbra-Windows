use super::*;
pub struct Backend;
impl Default for Backend {
    fn default() -> Self {
        Self::new()
    }
}
impl Backend {
    pub fn new() -> Self {
        Self
    }
    pub fn has_tray(&self) -> bool {
        false
    }
    pub fn monitors(&self) -> Vec<Monitor> {
        vec![Monitor {
            id: "preview".into(),
            name: "Design preview — display effects require Windows".into(),
            rect: Rect {
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
            },
            gamma: false,
            hardware_brightness: false,
        }]
    }
    pub fn apply(&mut self, _: &str, _: &Profile, _: &Overlay, _: bool) -> Result<(), String> {
        Ok(())
    }
    pub fn restore(&mut self) {}
    pub fn restore_monitor(&mut self, _: &str) {}
    pub fn tick(&mut self) {}
    pub fn refresh(&mut self) -> Result<(), String> {
        Ok(())
    }
    pub fn foreground(&self) -> Foreground {
        Foreground::default()
    }
    pub fn actions(&self) -> Vec<Action> {
        vec![]
    }
    pub fn hotkeys(&mut self, _: bool) {}
    pub fn volume(&self) -> Result<f32, String> {
        Err("System volume requires Windows".into())
    }
    pub fn set_volume(&self, _: f32) -> Result<(), String> {
        Err("System volume requires Windows".into())
    }
    pub fn lux(&self) -> Option<f32> {
        None
    }
    pub fn color_status(&self) -> String {
        "Contrast: preview only; display effects require Windows.".into()
    }
    pub fn color_effects(&mut self, _: f32, _: bool) -> Result<(), String> {
        Ok(())
    }
    pub fn login(&self, _: bool) -> Result<(), String> {
        Err("Startup registration requires Windows".into())
    }
    pub fn diagnostics(&self) -> Vec<String> {
        vec!["Preview mode: no display, audio or system settings are changed on this Mac.".into()]
    }
}
