use penumbra_windows::{
    model::{Profile, Settings},
    schedule, storage, tone,
};
#[test]
fn neutral_is_exact_identity() {
    let base = tone::identity();
    assert_eq!(tone::ramp(&Profile::default(), &base), base);
    assert_eq!(tone::overlay_opacity(&Profile::default()), 0.);
}
#[test]
fn calibration_is_composed_not_overwritten() {
    let base = std::array::from_fn(|_| {
        std::array::from_fn(|i| ((i as f32 / 255.).powf(1.1) * 65535.).round() as u16)
    });
    assert_eq!(tone::ramp(&Profile::default(), &base), base);
}
#[test]
fn warming_is_monotonic_and_bounded() {
    for k in (1200..=6500).step_by(100) {
        let p = Profile {
            temperature: k as f32,
            ..Default::default()
        };
        let r = tone::ramp(&p, &tone::identity());
        for channel in r {
            assert!(channel.windows(2).all(|w| w[0] <= w[1]));
        }
        assert!(r[2][255] <= r[0][255]);
    }
}
#[test]
fn safe_curves_do_not_reverse() {
    for contrast in [-0.6, 0., 0.5] {
        for bend in [-0.5, 0., 0.5] {
            let p = Profile {
                contrast,
                shadows: bend,
                highlights: bend,
                midpoint: 0.75,
                ..Default::default()
            };
            let r = tone::ramp(&p, &tone::identity());
            assert!(r.iter().all(|c| c.windows(2).all(|w| w[0] <= w[1])));
        }
    }
}
#[test]
fn deep_dimming_uses_overlay_and_keeps_gamma_range() {
    let p = Profile {
        brightness: 0.005,
        ..Default::default()
    };
    assert!((tone::overlay_opacity(&p) - 0.9916667).abs() < 0.0001);
    assert!(tone::ramp(&p, &tone::identity())[0][255] > 39000);
}
#[test]
fn untrusted_values_are_sanitized() {
    let mut s = Settings::default();
    s.profile.temperature = f32::NAN;
    s.profile.brightness = -4.;
    s.profile.white = 5.;
    s.focus_dimming = f32::INFINITY;
    s.break_minutes = 0;
    s.schedule.sunrise = 99999;
    s.sanitize();
    assert_eq!(s.profile.temperature, 6500.);
    assert_eq!(s.profile.brightness, 0.005);
    assert_eq!(s.profile.white, 1.);
    assert!(s.focus_dimming.is_finite());
    assert_eq!(s.break_minutes, 5);
    assert!(s.schedule.sunrise < 1440);
}
#[test]
fn missing_fields_keep_defaults() {
    let mut s: Settings = serde_json::from_str("{\"profile\":{\"temperature\":3000}}").unwrap();
    s.sanitize();
    assert_eq!(s.profile.temperature, 3000.);
    assert_eq!(s.profile.brightness, 1.);
    assert_eq!(s.break_minutes, 20);
}
#[test]
fn pause_has_a_concrete_expiry() {
    let mut s = Settings {
        pause_until: 100,
        ..Default::default()
    };
    assert!(s.paused_at(99));
    assert!(!s.paused_at(100));
    s.paused = true;
    assert!(s.paused_at(101));
}
#[test]
fn solar_matches_london_summer() {
    let rise = schedule::solar_minutes(172, 51.5074, -0.1278, 60, true).unwrap();
    let set = schedule::solar_minutes(172, 51.5074, -0.1278, 60, false).unwrap();
    assert!((rise as i32 - 283).abs() < 5);
    assert!((set as i32 - 1281).abs() < 5);
}
#[test]
fn polar_day_has_no_fake_sunset() {
    assert!(schedule::solar_minutes(172, 69.6492, 18.9553, 120, false).is_none());
}
#[test]
fn schedule_is_continuous_at_midnight_and_boundaries() {
    let mut s = Settings::default();
    s.schedule.enabled = true;
    let at = |m| schedule::scheduled(&s, m, 420, 1080, 1380).0;
    let a = at(1439.999);
    let b = at(0.001);
    assert!((a.temperature - b.temperature).abs() < 1.);
    for m in [420., 1080., 1170., 1380.] {
        let a = at(m - 0.001);
        let b = at(m + 0.001);
        assert!((a.temperature - b.temperature).abs() < 1.);
    }
}
#[test]
fn settings_roundtrip_and_backup() {
    let dir = std::env::temp_dir().join(format!(
        "penumbra-test-{}-{}",
        std::process::id(),
        chrono::Utc::now().timestamp_nanos_opt().unwrap()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join("settings.json");
    let mut s = Settings::default();
    s.profile.temperature = 3200.;
    storage::save(&p, &s).unwrap();
    s.profile.temperature = 4200.;
    storage::save(&p, &s).unwrap();
    assert_eq!(storage::load(&p).unwrap().profile.temperature, 4200.);
    assert_eq!(
        storage::load(&p.with_extension("backup.json"))
            .unwrap()
            .profile
            .temperature,
        3200.
    );
    std::fs::write(&p, b"broken").unwrap();
    assert!(storage::load(&p).is_err());
    assert_eq!(std::fs::read(&p).unwrap(), b"broken");
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn future_schema_is_not_silently_overwritten() {
    let p = std::env::temp_dir().join(format!("penumbra-future-{}.json", std::process::id()));
    std::fs::write(&p, b"{\"schema\":999}").unwrap();
    assert!(storage::load(&p).is_err());
    std::fs::remove_file(p).unwrap();
}
#[test]
fn comfort_is_monotonic() {
    let values = [0., 1., 10., 100., 1000., 10000.].map(tone::comfort_brightness);
    assert!(values.windows(2).all(|w| w[0] <= w[1]));
    assert!(values.iter().all(|v| (0.08..=1.).contains(v)));
}

#[test]
fn shortcut_override_starts_from_the_scheduled_light() {
    let mut settings = Settings::default();
    settings.schedule.enabled = true;
    let current = Profile {
        temperature: 3000.,
        brightness: 0.4,
        ..Default::default()
    };
    penumbra_windows::runtime::apply_action(
        &mut settings,
        &current,
        penumbra_windows::platform::Action::Warmer,
    );
    assert!(!settings.schedule.enabled);
    assert_eq!(settings.profile.temperature, 2800.);
    assert_eq!(settings.profile.brightness, 0.4);
}
#[test]
fn toggle_resumes_a_timed_pause_instead_of_extending_it() {
    let mut settings = Settings {
        pause_until: chrono::Local::now().timestamp() + 900,
        ..Default::default()
    };
    penumbra_windows::runtime::apply_action(
        &mut settings,
        &Profile::default(),
        penumbra_windows::platform::Action::Toggle,
    );
    assert!(!settings.paused_at(chrono::Local::now().timestamp()));
}
#[cfg(not(windows))]
#[test]
fn display_worker_lives_without_ui_frames_and_shuts_down_cleanly() {
    let mut controller = penumbra_windows::runtime::Controller::new(Settings::default(), || {});
    let start = std::time::Instant::now();
    loop {
        controller.tick(&Settings::default());
        if !controller.monitors.is_empty() {
            break;
        }
        assert!(start.elapsed() < std::time::Duration::from_secs(2));
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert_eq!(controller.monitors[0].id, "preview");
    controller.preview();
    std::thread::sleep(std::time::Duration::from_millis(200));
    controller.tick(&Settings::default());
    assert!(controller.effective.temperature < 6500.);
}

#[test]
fn night_guard_survives_monitor_overrides_and_fade_in() {
    let mut settings = Settings::default();
    settings.night_guard.enabled = true;
    let prefs = penumbra_windows::model::DisplayPreference {
        brightness: Some(1.),
        temperature_offset: 1500.,
        matte_scale: 0.,
        ..Default::default()
    };
    let actual =
        penumbra_windows::engine::display_profile(&Profile::default(), &prefs, &settings, true);
    assert!(actual.brightness <= settings.night_guard.brightness);
    assert!(actual.temperature <= settings.night_guard.temperature);
    assert!(actual.matte >= settings.night_guard.matte);
    let ordinary =
        penumbra_windows::engine::display_profile(&Profile::default(), &prefs, &settings, false);
    assert_eq!(ordinary.brightness, 1.);
    assert_eq!(ordinary.matte, 0.);
}

#[test]
fn contrast_matches_mac_softening_and_crisp_curve() {
    let soft = Profile {
        contrast: -0.6,
        ..Default::default()
    };
    assert!((tone::shape(0., &soft) - 0.18).abs() < 0.00001);
    assert!((tone::shape(1., &soft) - 0.928).abs() < 0.00001);
    let crisp = Profile {
        contrast: 0.5,
        ..Default::default()
    };
    assert!((tone::shape(0.25, &crisp) - 0.15625).abs() < 0.00001);
    assert_eq!(tone::shape(0., &crisp), 0.);
    assert_eq!(tone::shape(1., &crisp), 1.);
}
