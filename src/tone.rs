use crate::model::Profile;
pub type Ramp = [[u16; 256]; 3];
pub type ColorMatrix = [f32; 25];

/// Windows uses row-vector RGBA plus a translation row. Compose the user's
/// existing color filter first, then our contrast/grayscale adjustment.
pub fn color_matrix(contrast: f32, grayscale: bool, baseline: &ColorMatrix) -> ColorMatrix {
    let c = if contrast.is_finite() {
        contrast.clamp(-0.6, 0.5)
    } else {
        0.
    };
    let (gain, bias) = if c < 0. {
        (1. + c * 0.42, -c * 0.30)
    } else {
        (1. + c, -c * 0.5)
    };
    let weights = [0.2126, 0.7152, 0.0722];
    let mut effect = [0.; 25];
    for input in 0..3 {
        for output in 0..3 {
            effect[input * 5 + output] = gain
                * if grayscale {
                    weights[input]
                } else if input == output {
                    1.
                } else {
                    0.
                };
        }
        effect[20 + input] = bias;
    }
    effect[18] = 1.;
    effect[24] = 1.;
    std::array::from_fn(|i| {
        (0..5)
            .map(|k| baseline[i / 5 * 5 + k] * effect[k * 5 + i % 5])
            .sum()
    })
}

pub fn matrix_matches(a: &ColorMatrix, b: &ColorMatrix) -> bool {
    a.iter()
        .zip(b)
        .all(|(a, b)| a.is_finite() && b.is_finite() && (a - b).abs() < 0.0001)
}

/// Contrast is applied once, by the desktop color matrix, independently of the
/// driver gamma ramp used for warmth and the remaining tone controls.
pub fn gamma_profile(profile: &Profile) -> Profile {
    Profile {
        contrast: 0.,
        ..profile.clone()
    }
}
pub fn identity() -> Ramp {
    std::array::from_fn(|_| std::array::from_fn(|i| (i * 257) as u16))
}
pub fn whitepoint(k: f32) -> [f32; 3] {
    fn raw(k: f32) -> [f32; 3] {
        let t = k / 100.;
        [
            if t <= 66. {
                255.
            } else {
                329.69873 * (t - 60.).powf(-0.13320476)
            },
            if t <= 66. {
                99.4708 * t.ln() - 161.11957
            } else {
                288.12216 * (t - 60.).powf(-0.07551485)
            },
            if t >= 66. {
                255.
            } else if t <= 19. {
                0.
            } else {
                138.51773 * (t - 10.).ln() - 305.0448
            },
        ]
        .map(|v| v.clamp(0., 255.) / 255.)
    }
    let neutral = raw(6500.);
    let v = raw(k.clamp(1200., 6500.));
    std::array::from_fn(|i| (v[i] / neutral[i]).clamp(0., 1.))
}
pub fn shape(x: f32, p: &Profile) -> f32 {
    let mut y = x.powf(1. / p.midpoint);
    let smooth = y * y * (3. - 2. * y);
    y = if p.contrast >= 0. {
        y + (smooth - y) * p.contrast * 2.
    } else {
        let lift = -p.contrast * 0.30;
        let ceiling = 1. - (-p.contrast * 0.12);
        lift + y * (ceiling - lift)
    };
    y += p.shadows * y * (1. - y) * (1. - y);
    y += p.highlights * y * y * (1. - y);
    let shoulder = ((y - 0.8) / 0.2).max(0.);
    y -= p.sheen * 0.07 * shoulder * shoulder;
    p.black + (p.white - p.black) * y.clamp(0., 1.)
}
pub fn ramp(profile: &Profile, baseline: &Ramp) -> Ramp {
    let mut p = profile.clone();
    p.sanitize();
    let white = if p.dark_room {
        [1., 0.14, 0.05]
    } else {
        whitepoint(p.temperature)
    };
    let brightness = p.brightness.max(0.6); // Remaining dimming belongs to the overlay.
    std::array::from_fn(|c| {
        std::array::from_fn(|i| {
            let position =
                (shape(i as f32 / 255., &p) * brightness * white[c]).clamp(0., 1.) * 255.;
            let low = position.floor() as usize;
            let high = (low + 1).min(255);
            (baseline[c][low] as f32
                + (baseline[c][high] as f32 - baseline[c][low] as f32) * (position - low as f32))
                .round() as u16
        })
    })
}
pub fn overlay_opacity(p: &Profile) -> f32 {
    (1. - p.brightness / p.brightness.max(0.6)).clamp(0., 0.992)
}
pub fn comfort_brightness(lux: f32) -> f32 {
    ((0.8 * lux.max(0.) / std::f32::consts::PI) * 1.5 / 300.).clamp(0.08, 1.)
}
