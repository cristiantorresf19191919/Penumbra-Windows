use crate::{
    model::{Profile, Settings},
    platform::{Action, Backend, Monitor, Overlay},
    schedule::{self, Phase},
    tone,
};
use chrono::Local;
use std::time::{Duration, Instant};
pub struct Engine {
    pub backend: Backend,
    pub monitors: Vec<Monitor>,
    pub effective: Profile,
    pub phase: Phase,
    pub reason: String,
    pub warnings: Vec<String>,
    pub lux: Option<f32>,
    pub break_remaining: u32,
    last_tick: Instant,
    last_environment: Instant,
    last_sensor: Instant,
    break_config: (u32, u32, bool),
    break_started: Option<Instant>,
    next_break: Instant,
    preview_until: Option<Instant>,
    foreground: crate::platform::Foreground,
}
impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}
impl Engine {
    pub fn new() -> Self {
        let backend = Backend::new();
        let monitors = backend.monitors();
        Self {
            backend,
            monitors,
            effective: Profile::default(),
            phase: Phase::Day,
            reason: "Your display, untouched".into(),
            warnings: vec![],
            lux: None,
            break_remaining: 0,
            last_tick: Instant::now(),
            last_environment: Instant::now() - Duration::from_secs(1),
            last_sensor: Instant::now() - Duration::from_secs(10),
            break_config: (20, 20, false),
            break_started: None,
            next_break: Instant::now() + Duration::from_secs(1200),
            preview_until: None,
            foreground: Default::default(),
        }
    }
    pub fn preview(&mut self) {
        self.preview_until = Some(Instant::now() + Duration::from_secs(8));
    }
    pub fn cancel_preview(&mut self) {
        self.preview_until = None;
    }
    pub fn skip_break(&mut self, s: &Settings) {
        self.break_started = None;
        self.break_remaining = 0;
        self.next_break = Instant::now() + Duration::from_secs(s.break_minutes as u64 * 60);
    }
    pub fn refresh(&mut self) {
        if let Err(e) = self.backend.refresh() {
            self.warn(e);
        }
        self.monitors = self.backend.monitors();
    }
    pub fn warn(&mut self, error: String) {
        if self.warnings.last() != Some(&error) {
            self.warnings.push(error);
            if self.warnings.len() > 12 {
                self.warnings.remove(0);
            }
        }
    }
    pub fn actions(&self) -> Vec<Action> {
        self.backend.actions()
    }
    pub fn tick(&mut self, s: &Settings) {
        let now = Instant::now();
        let dt = now.duration_since(self.last_tick).as_secs_f32().min(1.);
        self.last_tick = now;
        self.backend.tick();
        self.monitors = self.backend.monitors();
        self.backend.hotkeys(s.hotkeys);
        if self.last_environment.elapsed() > Duration::from_millis(500) {
            self.foreground = self.backend.foreground();
            self.last_environment = now;
        }
        if self.last_sensor.elapsed() > Duration::from_secs(5) {
            self.lux = self.backend.lux();
            self.last_sensor = now;
        }
        let break_config = (s.break_minutes, s.break_seconds, s.break_enabled);
        if break_config != self.break_config {
            self.skip_break(s);
            self.break_config = break_config;
        }
        let wall = Local::now();
        let timestamp = wall.timestamp();
        let (scheduled, phase) = schedule::at(s, wall);
        self.phase = phase;
        let paused = s.paused_at(timestamp);
        let exception = s.exceptions.iter().any(|e| {
            !e.trim().is_empty() && e.trim().eq_ignore_ascii_case(&self.foreground.executable)
        });
        let exception = exception || (s.fullscreen_pause && self.foreground.fullscreen);
        let preview = self.preview_until.is_some_and(|t| t > now);
        if !preview {
            self.preview_until = None;
        }
        let mut p = if preview {
            Profile::preset("Night")
        } else if s.schedule.enabled {
            scheduled
        } else {
            s.profile.clone()
        };
        if s.auto_light
            && s.auto_suspend_until < timestamp
            && let Some(lux) = self.lux
        {
            p.brightness = p.brightness.min(tone::comfort_brightness(lux));
        }
        if s.read_mode {
            let paper = Profile::preset("Colour paper");
            p.temperature = p.temperature.min(paper.temperature);
            p.brightness = p.brightness.min(paper.brightness);
            p.matte = p.matte.max(paper.matte);
            p.paper = p.paper.max(paper.paper);
            p.contrast = p.contrast.min(paper.contrast);
        }
        p.dark_room = s.profile.dark_room;
        let protected = matches!(phase, Phase::Night | Phase::Bedtime)
            && s.night_guard.enabled
            && s.night_guard.bypass_until < timestamp;
        if exception {
            let brightness = p.brightness;
            p = Profile::default();
            p.brightness = brightness;
        }
        if protected {
            p.brightness = p.brightness.min(s.night_guard.brightness);
            p.temperature = p.temperature.min(s.night_guard.temperature);
            p.matte = p.matte.max(s.night_guard.matte);
        }
        self.reason = if paused {
            "Effects paused · original calibration restored".into()
        } else if preview {
            "Night preview · restores after eight seconds".into()
        } else if protected {
            "Night Guard is keeping your evening limits".into()
        } else if exception {
            "App exception · color restored, dimming retained".into()
        } else if s.schedule.enabled {
            format!("Following your {} profile", phase.label().to_lowercase())
        } else {
            "Your personal display settings".into()
        };
        if s.break_enabled
            && !paused
            && !exception
            && !self.foreground.fullscreen
            && self.foreground.idle_seconds < 120
        {
            if self.break_started.is_none() && now >= self.next_break {
                self.break_started = Some(now);
            }
        } else {
            self.break_started = None;
            self.next_break = now + Duration::from_secs(s.break_minutes as u64 * 60);
        }
        if let Some(start) = self.break_started {
            let elapsed = start.elapsed().as_secs();
            if elapsed >= s.break_seconds as u64 {
                self.skip_break(s);
            } else {
                self.break_remaining = s.break_seconds - elapsed as u32;
                p.brightness = p.brightness.min(0.25);
            }
        }
        if paused {
            self.effective = Profile::default();
            self.backend.restore();
            return;
        }
        let t = if s.transition_seconds < 0.01 {
            1.
        } else {
            (dt / s.transition_seconds * 4.).min(1.)
        };
        self.effective = self.effective.mix(&p, t);
        // Snap once close: avoids endless small changes and idle texture redraws.
        if (self.effective.temperature - p.temperature).abs() < 2.
            && (self.effective.brightness - p.brightness).abs() < 0.001
        {
            self.effective = p;
        }
        let excluded = self
            .monitors
            .iter()
            .any(|m| s.displays.get(&m.id).is_some_and(|d| d.excluded));
        let grayscale_requested = (s.grayscale || (s.read_mode && s.ink_paper)) && !exception;
        let grayscale = grayscale_requested && !excluded;
        if (grayscale_requested || self.effective.contrast != 0.) && excluded {
            self.warn("Contrast and grayscale are desktop-wide on Windows. They are suspended while a connected display is excluded.".into());
        }
        let contrast = if excluded {
            0.
        } else {
            self.effective.contrast
        };
        if let Err(e) = self.backend.color_effects(contrast, grayscale) {
            self.warn(e);
        }
        for monitor in self.monitors.clone() {
            let prefs = s.displays.get(&monitor.id).cloned().unwrap_or_default();
            if prefs.excluded {
                self.backend.restore_monitor(&monitor.id);
                continue;
            }
            let p = display_profile(&self.effective, &prefs, s, protected);
            let focus = if s.focus && !exception {
                self.foreground.rect.clone()
            } else {
                None
            };
            let opacity = if prefs.hardware && monitor.hardware_brightness {
                (1. - p.brightness / p.brightness.max(0.15)).clamp(0., 0.992)
            } else if !monitor.gamma {
                1. - p.brightness
            } else {
                tone::overlay_opacity(&p)
            };
            let overlay = Overlay {
                profile: p.clone(),
                opacity,
                focus,
                focus_amount: s.focus_dimming,
            };
            if let Err(e) = self
                .backend
                .apply(&monitor.id, &p, &overlay, prefs.hardware)
            {
                self.warn(e);
            }
        }
    }
}

/// Final constraints run after animation and monitor overrides, so neither can
/// temporarily bypass Night Guard's caps.
pub fn display_profile(
    effective: &Profile,
    prefs: &crate::model::DisplayPreference,
    s: &Settings,
    protected: bool,
) -> Profile {
    let mut p = effective.clone();
    p.temperature = (p.temperature + prefs.temperature_offset).clamp(1200., 6500.);
    if let Some(brightness) = prefs.brightness {
        p.brightness = brightness;
    }
    p.matte *= prefs.matte_scale;
    if protected {
        p.brightness = p.brightness.min(s.night_guard.brightness);
        p.temperature = p.temperature.min(s.night_guard.temperature);
        p.matte = p.matte.max(s.night_guard.matte);
    }
    p
}
