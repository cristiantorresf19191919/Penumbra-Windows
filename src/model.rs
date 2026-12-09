use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

fn bounded(v: f32, low: f32, high: f32, fallback: f32) -> f32 {
    if v.is_finite() {
        v.clamp(low, high)
    } else {
        fallback
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Profile {
    pub temperature: f32,
    pub brightness: f32,
    pub contrast: f32,
    pub midpoint: f32,
    pub black: f32,
    pub white: f32,
    pub shadows: f32,
    pub highlights: f32,
    pub matte: f32,
    pub grain: f32,
    pub paper: f32,
    pub vignette: f32,
    pub sheen: f32,
    pub dark_room: bool,
}
impl Default for Profile {
    fn default() -> Self {
        Self {
            temperature: 6500.,
            brightness: 1.,
            contrast: 0.,
            midpoint: 1.,
            black: 0.,
            white: 1.,
            shadows: 0.,
            highlights: 0.,
            matte: 0.,
            grain: 0.4,
            paper: 0.,
            vignette: 0.,
            sheen: 0.,
            dark_room: false,
        }
    }
}
impl Profile {
    pub fn sanitize(&mut self) {
        self.temperature = bounded(self.temperature, 1200., 6500., 6500.);
        self.brightness = bounded(self.brightness, 0.005, 1., 1.);
        self.contrast = bounded(self.contrast, -0.6, 0.5, 0.);
        self.midpoint = bounded(self.midpoint, 0.75, 1.35, 1.);
        self.black = bounded(self.black, 0., 0.3, 0.);
        self.white = bounded(self.white, 0.7, 1., 1.);
        self.shadows = bounded(self.shadows, -0.5, 0.5, 0.);
        self.highlights = bounded(self.highlights, -0.5, 0.5, 0.);
        for v in [
            &mut self.matte,
            &mut self.grain,
            &mut self.paper,
            &mut self.vignette,
            &mut self.sheen,
        ] {
            *v = bounded(*v, 0., 1., 0.);
        }
    }
    pub fn mix(&self, other: &Self, t: f32) -> Self {
        let t = t.clamp(0., 1.);
        let lerp = |a: f32, b: f32| a + (b - a) * t;
        Self {
            temperature: lerp(self.temperature, other.temperature),
            brightness: lerp(self.brightness, other.brightness),
            contrast: lerp(self.contrast, other.contrast),
            midpoint: lerp(self.midpoint, other.midpoint),
            black: lerp(self.black, other.black),
            white: lerp(self.white, other.white),
            shadows: lerp(self.shadows, other.shadows),
            highlights: lerp(self.highlights, other.highlights),
            matte: lerp(self.matte, other.matte),
            grain: lerp(self.grain, other.grain),
            paper: lerp(self.paper, other.paper),
            vignette: lerp(self.vignette, other.vignette),
            sheen: lerp(self.sheen, other.sheen),
            dark_room: if t < 0.5 {
                self.dark_room
            } else {
                other.dark_room
            },
        }
    }
    pub fn preset(name: &str) -> Self {
        let mut p = Self::default();
        match name {
            "Sunset" => {
                p.temperature = 4200.;
                p.brightness = 0.8;
                p.matte = 0.15;
            }
            "Night" => {
                p.temperature = 3000.;
                p.brightness = 0.5;
                p.matte = 0.25;
                p.sheen = 0.25;
            }
            "Bedtime" => {
                p.temperature = 1900.;
                p.brightness = 0.18;
                p.matte = 0.4;
                p.sheen = 0.5;
            }
            "Colour paper" | "Ink paper" => {
                p.temperature = 4800.;
                p.brightness = 0.7;
                p.contrast = -0.2;
                p.paper = 0.35;
                p.matte = 0.35;
                p.sheen = 0.4;
            }
            "Dark room" => {
                p.dark_room = true;
                p.brightness = 0.3;
            }
            _ => {}
        }
        p
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct DisplayPreference {
    pub excluded: bool,
    pub brightness: Option<f32>,
    pub temperature_offset: f32,
    pub matte_scale: f32,
    pub hardware: bool,
}
impl Default for DisplayPreference {
    fn default() -> Self {
        Self {
            excluded: false,
            brightness: None,
            temperature_offset: 0.,
            matte_scale: 1.,
            hardware: false,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Schedule {
    pub enabled: bool,
    pub sunrise: u32,
    pub sunset: u32,
    pub bedtime: u32,
    pub fade_minutes: u32,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub solar: bool,
}
impl Default for Schedule {
    fn default() -> Self {
        Self {
            enabled: false,
            sunrise: 420,
            sunset: 1080,
            bedtime: 1380,
            fade_minutes: 45,
            latitude: None,
            longitude: None,
            solar: false,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct NightGuard {
    pub enabled: bool,
    pub brightness: f32,
    pub temperature: f32,
    pub matte: f32,
    pub bypass_until: i64,
}
impl Default for NightGuard {
    fn default() -> Self {
        Self {
            enabled: false,
            brightness: 0.45,
            temperature: 3200.,
            matte: 0.25,
            bypass_until: 0,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub schema: u32,
    pub enabled: bool,
    pub profile: Profile,
    pub schedule: Schedule,
    pub phases: [Profile; 4],
    pub night_guard: NightGuard,
    pub pause_until: i64,
    pub paused: bool,
    pub grayscale: bool,
    pub read_mode: bool,
    pub ink_paper: bool,
    pub focus: bool,
    pub focus_dimming: f32,
    pub exceptions: Vec<String>,
    pub fullscreen_pause: bool,
    pub displays: BTreeMap<String, DisplayPreference>,
    pub profiles: BTreeMap<String, Profile>,
    pub break_enabled: bool,
    pub break_minutes: u32,
    pub break_seconds: u32,
    pub auto_light: bool,
    pub auto_suspend_until: i64,
    pub transition_seconds: f32,
    pub hotkeys: bool,
    pub launch_at_login: bool,
    pub close_to_tray: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            schema: 1,
            enabled: true,
            profile: Profile::default(),
            schedule: Schedule::default(),
            phases: [
                Profile::default(),
                Profile::preset("Sunset"),
                Profile::preset("Night"),
                Profile::preset("Bedtime"),
            ],
            night_guard: NightGuard::default(),
            pause_until: 0,
            paused: false,
            grayscale: false,
            read_mode: false,
            ink_paper: false,
            focus: false,
            focus_dimming: 0.35,
            exceptions: vec![
                "photoshop.exe".into(),
                "lightroom.exe".into(),
                "resolve.exe".into(),
                "obs64.exe".into(),
            ],
            fullscreen_pause: false,
            displays: BTreeMap::new(),
            profiles: BTreeMap::new(),
            break_enabled: false,
            break_minutes: 20,
            break_seconds: 20,
            auto_light: false,
            auto_suspend_until: 0,
            transition_seconds: 2.,
            hotkeys: true,
            launch_at_login: false,
            close_to_tray: true,
        }
    }
}
impl Settings {
    pub fn sanitize(&mut self) {
        self.profile.sanitize();
        for p in &mut self.phases {
            p.sanitize();
        }
        for p in self.profiles.values_mut() {
            p.sanitize();
        }
        self.schedule.sunrise %= 1440;
        self.schedule.sunset %= 1440;
        self.schedule.bedtime %= 1440;
        self.schedule.fade_minutes = self.schedule.fade_minutes.min(120);
        self.schedule.latitude = self
            .schedule
            .latitude
            .filter(|v| v.is_finite())
            .map(|v| v.clamp(-90., 90.));
        self.schedule.longitude = self
            .schedule
            .longitude
            .filter(|v| v.is_finite())
            .map(|v| v.clamp(-180., 180.));
        self.night_guard.brightness = bounded(self.night_guard.brightness, 0.005, 1., 0.45);
        self.night_guard.temperature = bounded(self.night_guard.temperature, 1200., 6500., 3200.);
        self.night_guard.matte = bounded(self.night_guard.matte, 0., 1., 0.25);
        self.focus_dimming = bounded(self.focus_dimming, 0.1, 0.8, 0.35);
        self.transition_seconds = bounded(self.transition_seconds, 0., 120., 2.);
        self.break_minutes = self.break_minutes.clamp(5, 120);
        self.break_seconds = self.break_seconds.clamp(10, 120);
        for d in self.displays.values_mut() {
            d.brightness = d.brightness.map(|v| bounded(v, 0.005, 1., 1.));
            d.temperature_offset = bounded(d.temperature_offset, -1500., 1500., 0.);
            d.matte_scale = bounded(d.matte_scale, 0., 1., 1.);
        }
    }
    pub fn paused_at(&self, now: i64) -> bool {
        !self.enabled || self.paused || self.pause_until > now
    }
}
