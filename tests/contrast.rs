use penumbra_windows::{model::Profile, tone};

fn identity() -> tone::ColorMatrix {
    std::array::from_fn(|i| if i / 5 == i % 5 { 1. } else { 0. })
}

fn transform(m: &tone::ColorMatrix, rgba: [f32; 4]) -> [f32; 4] {
    std::array::from_fn(|c| m[20 + c] + (0..4).map(|r| rgba[r] * m[r * 5 + c]).sum::<f32>())
}

fn close(a: [f32; 4], b: [f32; 4]) {
    assert!(
        a.into_iter().zip(b).all(|(a, b)| (a - b).abs() < 0.00001),
        "{a:?} != {b:?}"
    );
}

#[test]
fn neutral_preserves_existing_calibration_and_filter() {
    let mut base = identity();
    base[0] = 0.8;
    base[6] = 0.9;
    base[22] = 0.05;
    assert_eq!(tone::color_matrix(0., false, &base), base);
}

#[test]
fn softer_matches_the_original_black_lift_without_a_gamma_ramp() {
    let p = Profile {
        contrast: -0.6,
        ..Default::default()
    };
    let m = tone::color_matrix(p.contrast, false, &identity());
    for x in [0., 0.25, 0.5, 0.75, 1.] {
        let expected = tone::shape(x, &p);
        close(
            transform(&m, [x, x, x, 0.7]),
            [expected, expected, expected, 0.7],
        );
    }
}

#[test]
fn crisper_increases_separation_and_keeps_midgray_and_alpha() {
    let m = tone::color_matrix(0.5, false, &identity());
    close(
        transform(&m, [0.25, 0.5, 0.75, 0.7]),
        [0.125, 0.5, 0.875, 0.7],
    );
}

#[test]
fn contrast_is_not_applied_twice_or_reliant_on_gamma_capability() {
    for contrast in [-0.6, 0.5] {
        let p = Profile {
            contrast,
            temperature: 4000.,
            brightness: 0.8,
            midpoint: 1.2,
            ..Default::default()
        };
        let gamma = tone::gamma_profile(&p);
        assert_eq!(gamma.contrast, 0.);
        assert_eq!(gamma.temperature, p.temperature);
        assert_eq!(gamma.brightness, p.brightness);
        assert_eq!(gamma.midpoint, p.midpoint);
        assert!(!tone::matrix_matches(
            &tone::color_matrix(contrast, false, &identity()),
            &identity()
        ));
    }
}

#[test]
fn grayscale_and_contrast_compose_after_the_captured_filter() {
    let mut base = identity();
    base[0] = 0.8;
    base[6] = 0.9;
    base[22] = 0.05;
    let input = [0.2, 0.4, 0.6, 0.7];
    let before = transform(&base, input);
    let luma = before[0] * 0.2126 + before[1] * 0.7152 + before[2] * 0.0722;
    let expected = 1.5 * luma - 0.25;
    close(
        transform(&tone::color_matrix(0.5, true, &base), input),
        [expected, expected, expected, 0.7],
    );
}

#[test]
fn readback_rejects_mismatches_and_invalid_matrices() {
    let base = identity();
    let mut bad = base;
    bad[0] = f32::NAN;
    assert!(!tone::matrix_matches(&bad, &base));
    assert!(!tone::matrix_matches(
        &tone::color_matrix(0.5, false, &base),
        &base
    ));
    assert_eq!(tone::color_matrix(f32::NAN, false, &base), base);
}
