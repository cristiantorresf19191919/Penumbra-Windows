// Intent: a calm control room for people working into the evening.
// Palette: ink, charcoal, ivory and one amber accent, taken from the Mac app's night light.
// Depth/surfaces: graphite glass, fine rims and input-driven motion.
// Typography: system-readable sans; small monospaced live values. Spacing: 8px base.
use eframe::egui::{self, Color32, RichText, Stroke, Vec2};
use penumbra_windows::{
    model::{Profile, Settings},
    platform::Action,
    runtime::Controller,
    storage, tone,
};
use std::time::{Duration, Instant};
const BG: Color32 = crate::design::CANVAS;
const PANEL: Color32 = crate::design::SURFACE;
const LIFT: Color32 = Color32::from_rgb(30, 34, 41);
const AMBER: Color32 = Color32::from_rgb(235, 185, 112);
const TEXT: Color32 = Color32::from_rgb(232, 229, 221);
const MUTED: Color32 = Color32::from_rgb(148, 154, 163);
#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Now,
    Schedule,
    Displays,
    Comfort,
    Profiles,
    Settings,
}
pub struct PenumbraApp {
    settings: Settings,
    engine: Controller,
    tab: Tab,
    path: std::path::PathBuf,
    dirty: bool,
    last_edit: Instant,
    error: Option<String>,
    loaded: bool,
    new_profile: String,
    exception: String,
    volume: Option<f32>,
    hold: Option<Instant>,
    guard_confirm: bool,
    hud: Option<(String, Instant)>,
    last_tick: Instant,
    profile_phase: usize,
    import_path: String,
    start_hidden: bool,
}
impl PenumbraApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut style = (*cc.egui_ctx.style()).clone();
        style.visuals = egui::Visuals::dark();
        style.visuals.panel_fill = BG;
        style.visuals.window_fill = PANEL;
        style.visuals.extreme_bg_color = BG;
        style.visuals.selection.bg_fill = AMBER.gamma_multiply(0.3);
        style.visuals.selection.stroke = Stroke::new(1_f32, AMBER);
        style.visuals.widgets.inactive.bg_fill = LIFT;
        style.visuals.widgets.hovered.bg_fill = Color32::from_rgb(47, 46, 43);
        style.visuals.widgets.active.bg_fill = AMBER.gamma_multiply(0.4);
        style.spacing.item_spacing = Vec2::new(10., 12.);
        style.spacing.button_padding = Vec2::new(14., 9.);
        cc.egui_ctx.set_style(style);
        crate::design::configure(&cc.egui_ctx, AMBER, true);
        crate::design::chrome(cc, true);
        let path = storage::directory().join("settings.json");
        let result = storage::load(&path);
        let loaded = result.is_ok();
        let error = result.as_ref().err().cloned();
        let settings = result.unwrap_or_default();
        let wake = cc.egui_ctx.clone();
        let engine = Controller::new(settings.clone(), move || wake.request_repaint());
        let volume = engine.backend.volume().ok();
        #[cfg(windows)]
        if engine.backend.has_tray() && std::env::args().any(|a| a == "--background") {
            cc.egui_ctx
                .send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }
        Self {
            settings,
            engine,
            tab: Tab::Now,
            path,
            dirty: false,
            last_edit: Instant::now(),
            error,
            loaded,
            new_profile: String::new(),
            exception: String::new(),
            volume,
            hold: None,
            guard_confirm: false,
            hud: None,
            last_tick: Instant::now(),
            profile_phase: 0,
            import_path: String::new(),
            start_hidden: std::env::args().any(|a| a == "--background"),
        }
    }
    fn edit(&mut self) {
        self.dirty = true;
        self.last_edit = Instant::now();
        self.engine.cancel_preview();
    }
    fn save(&mut self) {
        if !self.loaded {
            return;
        }
        match storage::save(&self.path, &self.settings) {
            Ok(()) => self.dirty = false,
            Err(e) => self.error = Some(e),
        }
    }
    fn action(&mut self, a: Action, ctx: &egui::Context) {
        match a {
            Action::Toggle => self.settings.paused = !self.settings.paused,
            Action::Read => self.settings.read_mode = !self.settings.read_mode,
            Action::Focus => self.settings.focus = !self.settings.focus,
            Action::DarkRoom => self.settings.profile.dark_room = !self.settings.profile.dark_room,
            Action::Warmer => {
                self.settings.profile.temperature =
                    (self.settings.profile.temperature - 200.).max(1200.)
            }
            Action::Cooler => {
                self.settings.profile.temperature =
                    (self.settings.profile.temperature + 200.).min(6500.)
            }
            Action::Dimmer => {
                self.settings.profile.brightness =
                    (self.settings.profile.brightness - 0.05).max(0.005)
            }
            Action::Brighter => {
                self.settings.profile.brightness = (self.settings.profile.brightness + 0.05).min(1.)
            }
            Action::Restore => {
                self.settings.paused = true;
                self.engine.backend.restore();
            }
            Action::Show => {
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            }
            Action::Quit => {
                self.settings.close_to_tray = false;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        if matches!(
            a,
            Action::Warmer | Action::Cooler | Action::Dimmer | Action::Brighter
        ) {
            self.settings.schedule.enabled = false;
            self.settings.auto_suspend_until = chrono::Local::now().timestamp() + 1800;
        }
        self.hud = Some((
            format!(
                "{a:?} · {:.0} K · {:.0}%",
                self.settings.profile.temperature,
                self.settings.profile.brightness * 100.
            ),
            Instant::now(),
        ));
        self.edit();
    }
    fn heading(ui: &mut egui::Ui, kicker: &str, title: &str, subtitle: &str) {
        ui.label(
            RichText::new(kicker.to_uppercase())
                .size(11.)
                .color(AMBER)
                .strong(),
        );
        ui.add_space(4.);
        ui.label(RichText::new(title).size(30.).strong().color(TEXT));
        ui.label(RichText::new(subtitle).color(MUTED));
        ui.add_space(16.);
    }
    fn card<R>(ui: &mut egui::Ui, body: impl FnOnce(&mut egui::Ui) -> R) -> R {
        crate::design::card(ui, AMBER, body)
    }
    fn slider(
        ui: &mut egui::Ui,
        value: &mut f32,
        range: std::ops::RangeInclusive<f32>,
        label: &str,
        suffix: &str,
    ) -> bool {
        let mut changed = false;
        let span = (*range.end() - *range.start()).abs();
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(label).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    changed |= ui
                        .add(
                            egui::DragValue::new(value)
                                .range(range.clone())
                                .speed(span / 500.)
                                .max_decimals(if span > 100. { 0 } else { 2 })
                                .suffix(suffix),
                        )
                        .changed();
                });
            });
            ui.scope(|ui| {
                ui.spacing_mut().slider_width = ui.available_width().max(120.);
                changed |= ui
                    .add(
                        egui::Slider::new(value, range)
                            .show_value(false)
                            .trailing_fill(true),
                    )
                    .changed();
            });
        });
        changed
    }
    fn profile_controls(ui: &mut egui::Ui, p: &mut Profile) -> bool {
        let mut c = false;
        c |= Self::slider(
            ui,
            &mut p.temperature,
            1200.0..=6500.0,
            "Colour temperature",
            " K",
        );
        let mut brightness = p.brightness * 100.;
        if Self::slider(ui, &mut brightness, 0.5..=100., "Brightness", "%") {
            p.brightness = brightness / 100.;
            c = true;
        }
        c |= Self::slider(ui, &mut p.contrast, -0.6..=0.5, "Contrast", "");
        ui.horizontal(|ui| {
            if ui.small_button("Reset contrast to neutral").clicked() {
                p.contrast = 0.;
                c = true;
            }
        });
        ui.label(
            RichText::new("Softer  |  0 = neutral  |  Crisper")
                .small()
                .color(MUTED),
        );
        ui.label(
            RichText::new(
                "Negative lifts blacks. Positive adds punch. Applies across the desktop, independently of gamma.",
            )
            .small()
            .color(MUTED),
        );
        c |= Self::slider(ui, &mut p.matte, 0.0..=1.0, "Matte texture", "");
        c |= Self::slider(ui, &mut p.paper, 0.0..=1.0, "Paper wash", "");
        ui.collapsing("Fine-tune the curve", |ui| {
            c |= Self::slider(ui, &mut p.midpoint, 0.75..=1.35, "Midpoint", "");
            c |= Self::slider(ui, &mut p.black, 0.0..=0.3, "Black point", "");
            c |= Self::slider(ui, &mut p.white, 0.7..=1.0, "White point", "");
            c |= Self::slider(ui, &mut p.shadows, -0.5..=0.5, "Shadows", "");
            c |= Self::slider(ui, &mut p.highlights, -0.5..=0.5, "Highlights", "");
            c |= Self::slider(ui, &mut p.sheen, 0.0..=1.0, "Sheen reduction", "");
        });
        ui.collapsing("Paper character", |ui| {
            c |= Self::slider(ui, &mut p.grain, 0.0..=1.0, "Grain", "");
            c |= Self::slider(ui, &mut p.vignette, 0.0..=1.0, "Vignette", "");
        });
        c
    }
    fn now(&mut self, ui: &mut egui::Ui) {
        Self::heading(
            ui,
            "Your light, your pace",
            "A softer place to work",
            &self.engine.reason,
        );
        Self::card(ui, |ui| {
            let available = ui.available_width();
            let (r, _) = ui.allocate_exact_size(Vec2::new(available, 116.), egui::Sense::hover());
            let center = r.center();
            let painter = ui.painter();
            crate::design::orbit(painter, center, 48., 0.35, AMBER);
            let white = tone::whitepoint(self.engine.effective.temperature);
            let color = Color32::from_rgb(
                (white[0] * 235.) as u8,
                (white[1] * 185.) as u8,
                (white[2] * 140.) as u8,
            );
            painter.circle_stroke(
                center,
                48.,
                Stroke::new(1_f32, Color32::from_rgb(55, 51, 45)),
            );
            painter.circle_filled(center, 33., color);
            painter.circle_filled(center - Vec2::new(11., 8.), 28., PANEL);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("{:.0} K", self.engine.effective.temperature))
                        .size(24.)
                        .color(AMBER),
                );
                ui.separator();
                ui.label(format!(
                    "{:.1}% light",
                    self.engine.effective.brightness * 100.
                ));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Preview night · 8s").clicked() {
                        self.engine.preview();
                    }
                });
            });
            ui.add_space(8.);
            let paused = self.settings.paused_at(chrono::Local::now().timestamp());
            if ui
                .button(if paused {
                    "Resume effects"
                } else {
                    "Pause for 15 minutes"
                })
                .clicked()
            {
                if paused {
                    self.settings.paused = false;
                    self.settings.enabled = true;
                    self.settings.pause_until = 0;
                } else {
                    self.settings.pause_until = chrono::Local::now().timestamp() + 900;
                }
                self.edit();
            }
        });
        ui.add_space(16.);
        Self::card(ui, |ui| {
            ui.heading("Make it yours");
            let contrast_status = if self.engine.monitors.iter().any(|m| {
                self.settings
                    .displays
                    .get(&m.id)
                    .is_some_and(|d| d.excluded)
            }) {
                "Contrast: suspended while a connected display is excluded.".into()
            } else {
                self.engine.backend.color_status()
            };
            ui.label(RichText::new(contrast_status).small().color(AMBER));
            if ui.small_button("Refresh display effects").clicked() {
                self.engine.refresh();
            }
            if self.settings.schedule.enabled {
                ui.label(
                    RichText::new("Schedule is active. Turn it off to use these manual settings.")
                        .color(AMBER),
                );
            }
            ui.add_enabled_ui(!self.settings.schedule.enabled, |ui| {
                if Self::profile_controls(ui, &mut self.settings.profile) {
                    self.settings.auto_suspend_until = chrono::Local::now().timestamp() + 1800;
                    self.edit();
                }
            });
            ui.add_space(8.);
            ui.horizontal_wrapped(|ui| {
                let mut c = false;
                c |= ui
                    .toggle_value(&mut self.settings.read_mode, "Read mode")
                    .changed();
                c |= ui
                    .toggle_value(&mut self.settings.ink_paper, "Ink paper")
                    .changed();
                c |= ui
                    .toggle_value(&mut self.settings.profile.dark_room, "Dark room")
                    .changed();
                c |= ui
                    .toggle_value(&mut self.settings.grayscale, "Grayscale")
                    .changed();
                c |= ui.toggle_value(&mut self.settings.focus, "Focus").changed();
                if c {
                    self.edit();
                }
            });
        });
    }
    fn clock(ui: &mut egui::Ui, label: &str, minutes: &mut u32) -> bool {
        let mut h = *minutes / 60;
        let mut m = *minutes % 60;
        let mut changed = false;
        ui.horizontal(|ui| {
            ui.label(label);
            changed |= ui
                .add(egui::DragValue::new(&mut h).range(0..=23).suffix(" h"))
                .changed();
            changed |= ui
                .add(egui::DragValue::new(&mut m).range(0..=59).suffix(" m"))
                .changed();
        });
        *minutes = h * 60 + m;
        changed
    }
    fn schedule(&mut self, ui: &mut egui::Ui) {
        Self::heading(
            ui,
            "Day to night",
            "A rhythm that follows you",
            "Four profiles, gentle transitions, and optional offline solar times.",
        );
        let mut c = false;
        Self::card(ui, |ui| {
            c |= ui
                .checkbox(
                    &mut self.settings.schedule.enabled,
                    "Follow my daily schedule",
                )
                .changed();
            c |= Self::clock(ui, "Sunrise / wake", &mut self.settings.schedule.sunrise);
            c |= Self::clock(ui, "Sunset", &mut self.settings.schedule.sunset);
            c |= Self::clock(ui, "Bedtime", &mut self.settings.schedule.bedtime);
            c |= ui
                .add(
                    egui::Slider::new(&mut self.settings.schedule.fade_minutes, 0..=120)
                        .text("Fade minutes"),
                )
                .changed();
            c |= ui
                .checkbox(
                    &mut self.settings.schedule.solar,
                    "Compute sunrise and sunset from coordinates (no network)",
                )
                .changed();
            if self.settings.schedule.solar {
                let mut lat = self.settings.schedule.latitude.unwrap_or(4.711);
                let mut lon = self.settings.schedule.longitude.unwrap_or(-74.0721);
                ui.horizontal(|ui| {
                    ui.label("Latitude");
                    c |= ui
                        .add(
                            egui::DragValue::new(&mut lat)
                                .range(-90.0..=90.0)
                                .speed(0.01),
                        )
                        .changed();
                    ui.label("Longitude");
                    c |= ui
                        .add(
                            egui::DragValue::new(&mut lon)
                                .range(-180.0..=180.0)
                                .speed(0.01),
                        )
                        .changed();
                });
                self.settings.schedule.latitude = Some(lat);
                self.settings.schedule.longitude = Some(lon);
                ui.label("Polar day/night uses your manual times as a fallback.");
            }
        });
        ui.add_space(16.);
        Self::card(ui, |ui| {
            ui.horizontal(|ui| {
                for (i, name) in ["Day", "Sunset", "Night", "Bedtime"].iter().enumerate() {
                    ui.selectable_value(&mut self.profile_phase, i, *name);
                }
            });
            c |= Self::profile_controls(ui, &mut self.settings.phases[self.profile_phase]);
        });
        ui.add_space(16.);
        Self::card(ui, |ui| {
            ui.heading("Night Guard");
            if !self.settings.night_guard.enabled {
                if ui.button("Enable evening limits").clicked() {
                    self.settings.night_guard.enabled = true;
                    c = true;
                }
            } else {
                ui.label("Active in Night and Bedtime. Exceptions cannot bypass these caps.");
                c |= Self::slider(
                    ui,
                    &mut self.settings.night_guard.brightness,
                    0.05..=1.0,
                    "Maximum brightness",
                    "",
                );
                c |= Self::slider(
                    ui,
                    &mut self.settings.night_guard.temperature,
                    1200.0..=6500.0,
                    "Maximum temperature",
                    " K",
                );
                c |= Self::slider(
                    ui,
                    &mut self.settings.night_guard.matte,
                    0.0..=1.0,
                    "Minimum matte",
                    "",
                );
                let response = ui.button("Hold 3 seconds to change protection");
                if response.is_pointer_button_down_on() {
                    let start = self.hold.get_or_insert(Instant::now());
                    let progress = (start.elapsed().as_secs_f32() / 3.).min(1.);
                    ui.add(egui::ProgressBar::new(progress));
                    if progress >= 1. {
                        self.guard_confirm = true;
                    }
                } else {
                    self.hold = None;
                }
                // Keyboard and assistive-technology users get the same explicit second step.
                if ui.button("Change protection…").clicked() {
                    self.guard_confirm = true;
                }
                if self.guard_confirm {
                    ui.label("Choose a deliberate temporary exception:");
                    ui.horizontal(|ui| {
                        for (label, seconds) in [("15 minutes", 900), ("1 hour", 3600)] {
                            if ui.button(label).clicked() {
                                self.settings.night_guard.bypass_until =
                                    chrono::Local::now().timestamp() + seconds;
                                self.guard_confirm = false;
                                c = true;
                            }
                        }
                        if ui.button("Cancel").clicked() {
                            self.guard_confirm = false;
                        }
                    });
                }
            }
        });
        if c {
            self.edit();
        }
    }
    fn displays(&mut self, ui: &mut egui::Ui) {
        Self::heading(
            ui,
            "Every screen, considered",
            "Your displays",
            "Capture calibration once, restore it when paused or closed.",
        );
        if ui.button("Refresh displays / recover after wake").clicked() {
            self.engine.refresh();
        }
        for monitor in self.engine.monitors.clone() {
            ui.add_space(12.);
            let mut c = false;
            Self::card(ui, |ui| {
                ui.heading(&monitor.name);
                ui.label(
                    RichText::new(format!(
                        "{} · {} × {}",
                        monitor.id, monitor.rect.width, monitor.rect.height
                    ))
                    .color(MUTED),
                );
                ui.horizontal(|ui| {
                    ui.label(if monitor.gamma {
                        "Gamma available"
                    } else {
                        "Gamma unavailable · contrast and overlay dimming remain separate"
                    });
                    ui.separator();
                    ui.label(if monitor.hardware_brightness {
                        "DDC brightness available"
                    } else {
                        "No DDC brightness control"
                    });
                });
                let p = self
                    .settings
                    .displays
                    .entry(monitor.id.clone())
                    .or_default();
                c |= ui
                    .checkbox(&mut p.excluded, "Leave this display untouched")
                    .changed();
                ui.add_enabled_ui(!p.excluded, |ui| {
                    c |= ui
                        .add_enabled(
                            monitor.hardware_brightness,
                            egui::Checkbox::new(&mut p.hardware, "Use hardware backlight (DDC/CI)"),
                        )
                        .changed();
                    let mut own = p.brightness.is_some();
                    if ui.checkbox(&mut own, "Own brightness target").changed() {
                        p.brightness = own.then_some(self.settings.profile.brightness);
                        c = true;
                    }
                    if let Some(b) = &mut p.brightness {
                        c |= Self::slider(ui, b, 0.005..=1.0, "Brightness", "");
                    }
                    c |= Self::slider(
                        ui,
                        &mut p.temperature_offset,
                        -1500.0..=1500.0,
                        "Warmth offset",
                        " K",
                    );
                    c |= Self::slider(ui, &mut p.matte_scale, 0.0..=1.0, "Matte scale", "");
                });
            });
            if c {
                self.edit();
            }
        }
        ui.add_space(16.);
        ui.label(RichText::new("HDR, protected content and some drivers can bypass gamma. Windows Night light and f.lux may compete for the same calibration. Use the diagnostics below instead of repeatedly forcing it.").color(MUTED));
    }
    fn comfort(&mut self, ui: &mut egui::Ui) {
        Self::heading(
            ui,
            "Small habits, softer evenings",
            "Comfort",
            "An opt-in companion, never a medical measurement.",
        );
        let mut c = false;
        Self::card(ui, |ui| {
            ui.heading("Ambient light");
            match self.engine.lux {
                Some(lux) => {
                    ui.label(format!(
                        "{lux:.0} lux · suggested light {:.0}%",
                        tone::comfort_brightness(lux) * 100.
                    ));
                    c |= ui
                        .checkbox(
                            &mut self.settings.auto_light,
                            "Adapt brightness to the ambient sensor",
                        )
                        .changed();
                }
                None => {
                    ui.label("No ambient light sensor reported by Windows. Manual controls remain available.");
                }
            }
            ui.label(
                RichText::new("Manual changes suspend automatic adjustment for 30 minutes.")
                    .color(MUTED),
            );
        });
        ui.add_space(16.);
        Self::card(ui, |ui| {
            ui.heading("Eye breaks");
            c |= ui
                .checkbox(
                    &mut self.settings.break_enabled,
                    "Invite me to look into the distance",
                )
                .changed();
            c |= ui
                .add(
                    egui::Slider::new(&mut self.settings.break_minutes, 5..=120)
                        .text("Minutes between breaks"),
                )
                .changed();
            c |= ui
                .add(
                    egui::Slider::new(&mut self.settings.break_seconds, 10..=120)
                        .text("Seconds per break"),
                )
                .changed();
            ui.label("Postponed while idle, in fullscreen, paused, or using an excluded app.");
        });
        ui.add_space(16.);
        Self::card(ui, |ui| {
            ui.heading("Focus & exceptions");
            c |= Self::slider(
                ui,
                &mut self.settings.focus_dimming,
                0.1..=0.8,
                "Surrounding dimming",
                "",
            );
            c |= ui
                .checkbox(
                    &mut self.settings.fullscreen_pause,
                    "Relax color effects for any fullscreen window",
                )
                .changed();
            ui.label("Executable names that need accurate color or capture:");
            for name in self.settings.exceptions.clone() {
                ui.horizontal(|ui| {
                    ui.label(&name);
                    if ui.small_button("Remove").clicked() {
                        self.settings.exceptions.retain(|s| s != &name);
                        c = true;
                    }
                });
            }
            ui.horizontal(|ui| {
                ui.text_edit_singleline(&mut self.exception);
                if ui.button("Add .exe").clicked() {
                    let name = self.exception.trim().to_lowercase();
                    if name.ends_with(".exe")
                        && !name.contains(['\\', '/'])
                        && !self.settings.exceptions.contains(&name)
                    {
                        self.settings.exceptions.push(name);
                        self.exception.clear();
                        c = true;
                    } else {
                        self.error = Some("Enter an executable name such as photoshop.exe".into());
                    }
                }
            });
            ui.label(RichText::new("Windows does not expose a reliable global screen-sharing signal. Add your capture app or pause manually before sharing.").color(MUTED));
        });
        if c {
            self.edit();
        }
    }
    fn profiles(&mut self, ui: &mut egui::Ui) {
        Self::heading(
            ui,
            "Keep your favourite light",
            "Profiles",
            "A starting point for work, reading, or the last hour of the day.",
        );
        Self::card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                for name in [
                    "Day",
                    "Sunset",
                    "Night",
                    "Bedtime",
                    "Colour paper",
                    "Ink paper",
                    "Dark room",
                ] {
                    if ui.button(name).clicked() {
                        self.settings.profile = Profile::preset(name);
                        self.settings.schedule.enabled = false;
                        self.settings.read_mode = name.ends_with("paper");
                        self.settings.ink_paper = name == "Ink paper";
                        self.edit();
                    }
                }
            });
        });
        ui.add_space(16.);
        Self::card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.new_profile).hint_text("Name this light"),
                );
                if ui.button("Save current").clicked() {
                    let name = self.new_profile.trim().to_owned();
                    if !name.is_empty() {
                        self.settings
                            .profiles
                            .insert(name, self.settings.profile.clone());
                        self.new_profile.clear();
                        self.edit();
                    }
                }
            });
            for (name, p) in self.settings.profiles.clone() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&name).strong());
                    ui.label(format!(
                        "{:.0} K · {:.0}%",
                        p.temperature,
                        p.brightness * 100.
                    ));
                    if ui.button("Apply").clicked() {
                        self.settings.profile = p;
                        self.settings.schedule.enabled = false;
                        self.edit();
                    }
                    if ui.small_button("Remove").clicked() {
                        self.settings.profiles.remove(&name);
                        self.edit();
                    }
                });
            }
        });
    }
    fn settings(&mut self, ui: &mut egui::Ui) {
        Self::heading(
            ui,
            "Quiet by design",
            "Settings",
            "Your profiles stay on this computer unless you export them.",
        );
        let mut c = false;
        Self::card(ui, |ui| {
            c |= ui
                .checkbox(&mut self.settings.hotkeys, "Enable global shortcuts")
                .changed();
            c |= ui
                .checkbox(
                    &mut self.settings.close_to_tray,
                    "Keep running in the tray when the window closes",
                )
                .changed();
            let before = self.settings.launch_at_login;
            if ui
                .checkbox(&mut self.settings.launch_at_login, "Start with Windows")
                .changed()
            {
                if let Err(e) = self.engine.backend.login(self.settings.launch_at_login) {
                    self.error = Some(e);
                    self.settings.launch_at_login = before;
                } else {
                    c = true;
                }
            }
            c |= Self::slider(
                ui,
                &mut self.settings.transition_seconds,
                0.0..=20.0,
                "Transition time",
                " s",
            );
            ui.label("Ctrl + Alt + P  Pause / resume\nCtrl + Alt + arrows  Warmth / brightness\nCtrl + Alt + R  Read mode\nCtrl + Alt + F  Focus\nCtrl + Alt + D  Dark room\nCtrl + Alt + Shift + 0  Emergency restore");
        });
        ui.add_space(16.);
        Self::card(ui, |ui| {
            ui.heading("Take your settings with you");
            ui.label(self.path.display().to_string());
            ui.add(
                egui::TextEdit::singleline(&mut self.import_path)
                    .hint_text("Full path to settings JSON"),
            );
            ui.horizontal(|ui| {
                if ui.button("Export to path").clicked() {
                    if self.import_path.trim().is_empty() {
                        self.error = Some("Choose an export file path first".into());
                    } else if let Err(e) = storage::save(
                        std::path::Path::new(self.import_path.trim()),
                        &self.settings,
                    ) {
                        self.error = Some(e);
                    } else {
                        self.hud = Some(("Settings exported".into(), Instant::now()));
                    }
                }
                if ui.button("Import from path").clicked() {
                    let path = std::path::Path::new(self.import_path.trim());
                    if !path.is_file() {
                        self.error = Some("Choose an existing settings JSON file".into());
                    } else {
                        match storage::load(path) {
                            Ok(mut s) => {
                                s.launch_at_login = self.settings.launch_at_login;
                                self.settings = s;
                                self.loaded = true;
                                self.edit();
                            }
                            Err(e) => self.error = Some(e),
                        }
                    }
                }
            });
        });
        ui.add_space(16.);
        Self::card(ui, |ui| {
            ui.heading("Capabilities & diagnostics");
            ui.label("Native Rust + Win32. No browser runtime. No account. No telemetry.");
            ui.label("System output volume: 0–100%. The Mac app's 500% live audio boost is not available in this build; a safe Windows audio-processing path is still required.");
            ui.label("Matte grain, paper wash, focus veil and vignette are native overlays. Backdrop diffusion is not implemented. Contrast and grayscale share a verified Windows desktop color matrix. They pause when a connected display is excluded.");
            for warning in self
                .engine
                .backend
                .diagnostics()
                .into_iter()
                .chain(self.engine.warnings.clone())
            {
                ui.label(RichText::new(warning).color(AMBER));
            }
        });
        if c {
            self.edit();
        }
    }
}
impl eframe::App for PenumbraApp {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if self.start_hidden && self.engine.backend.has_tray() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            self.start_hidden = false;
        }

        #[cfg(windows)]
        {
            if ctx.input(|i| i.viewport().close_requested())
                && self.settings.close_to_tray
                && self.engine.backend.has_tray()
            {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            }
        }
        if let Some(settings) = self.engine.settings_changes() {
            self.settings = settings;
            self.dirty = true;
            self.last_edit = Instant::now();
            self.hud = Some(("Shortcut applied".into(), Instant::now()));
        }
        if self.volume.is_none() {
            self.volume = self.engine.backend.volume().ok();
        }
        for action in self.engine.actions() {
            self.action(action, ctx);
        }
        if self.last_tick.elapsed() > Duration::from_millis(100) {
            self.engine.tick(&self.settings);
            self.last_tick = Instant::now();
        }
        if self.dirty && self.last_edit.elapsed() > Duration::from_millis(700) {
            self.save();
        }
        egui::TopBottomPanel::bottom("footer")
            .frame(egui::Frame::new().fill(PANEL).inner_margin(16))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("SYSTEM SOUND").size(10.).color(MUTED));
                    if let Some(mut volume) = self.volume {
                        if ui
                            .add(egui::Slider::new(&mut volume, 0.0..=1.0).show_value(false))
                            .changed()
                        {
                            if let Err(e) = self.engine.backend.set_volume(volume) {
                                self.error = Some(e);
                            }
                            self.volume = Some(volume);
                        }
                        ui.monospace(format!("{:.0}%", volume * 100.));
                    } else {
                        ui.label("Unavailable");
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Restore & pause").clicked() {
                            self.action(Action::Restore, ctx);
                        }
                        ui.label(
                            RichText::new(if self.dirty {
                                "Saving…"
                            } else {
                                "Saved locally"
                            })
                            .small()
                            .color(MUTED),
                        );
                    });
                });
            });
        egui::SidePanel::left("navigation")
            .exact_width(208.)
            .frame(egui::Frame::new().fill(BG).inner_margin(20))
            .show(ctx, |ui| {
                ui.add_space(12.);
                crate::design::brand(ui, "Penumbra", "DISPLAY COMFORT", AMBER);
                ui.add_space(32.);
                for (tab, title) in [
                    (Tab::Now, "Now"),
                    (Tab::Schedule, "Schedule"),
                    (Tab::Displays, "Displays"),
                    (Tab::Comfort, "Comfort"),
                    (Tab::Profiles, "Profiles"),
                    (Tab::Settings, "Settings"),
                ] {
                    if crate::design::tab(ui, title, self.tab == tab, AMBER).clicked() {
                        self.tab = tab;
                    }
                }
                ui.add_space(24.);
                ui.label(
                    RichText::new("WINDOWS EDITION\n0.1.0 · Rust")
                        .size(10.)
                        .color(MUTED),
                );
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG).inner_margin(28))
            .show(ctx, |ui| {
                crate::design::atmosphere(ui, AMBER);
                crate::design::reveal(ui, self.tab as u8);
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.set_max_width(780.);
                    if let Some(e) = self.error.clone() {
                        Self::card(ui, |ui| {
                            ui.label(RichText::new(e).color(AMBER));
                            if ui.button("Dismiss").clicked() {
                                self.error = None;
                            }
                        });
                        ui.add_space(12.);
                    }
                    match self.tab {
                        Tab::Now => self.now(ui),
                        Tab::Schedule => self.schedule(ui),
                        Tab::Displays => self.displays(ui),
                        Tab::Comfort => self.comfort(ui),
                        Tab::Profiles => self.profiles(ui),
                        Tab::Settings => self.settings(ui),
                    }
                });
            });
        if self.engine.break_remaining > 0 {
            egui::Window::new("A moment for your eyes")
                .collapsible(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.label(
                        RichText::new(format!("{} seconds", self.engine.break_remaining))
                            .size(32.)
                            .color(AMBER),
                    );
                    ui.label("Look at something in the distance. Your work can wait a moment.");
                    if ui.button("Skip this break").clicked() {
                        self.engine.skip_break(&self.settings);
                    }
                });
        }
        if let Some((message, start)) = &self.hud
            && start.elapsed() < Duration::from_secs(2)
        {
            egui::Area::new("hud".into())
                .anchor(egui::Align2::CENTER_BOTTOM, [0., -80.])
                .show(ctx, |ui| {
                    Self::card(ui, |ui| {
                        ui.label(RichText::new(message).color(AMBER));
                    });
                });
        }
        ctx.request_repaint_after(if self.engine.effective == self.settings.profile {
            Duration::from_millis(500)
        } else {
            Duration::from_millis(100)
        });
    }
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        self.save();
        self.engine.backend.restore();
    }
}
