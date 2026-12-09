use crate::model::{Profile, Settings};
use chrono::{DateTime, Datelike, Local, Timelike};
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    Day,
    Sunset,
    Night,
    Bedtime,
}
impl Phase {
    pub fn label(self) -> &'static str {
        match self {
            Self::Day => "Day",
            Self::Sunset => "Sunset",
            Self::Night => "Night",
            Self::Bedtime => "Bedtime",
        }
    }
}
/// NOAA sunrise equation. None denotes polar day/night; manual times remain usable.
pub fn solar_minutes(day: u32, lat: f64, lon: f64, offset_minutes: i32, rise: bool) -> Option<u32> {
    let lng = lon / 15.;
    let t = day as f64 + ((if rise { 6. } else { 18. }) - lng) / 24.;
    let m = 0.9856 * t - 3.289;
    let l = (m + 1.916 * m.to_radians().sin() + 0.020 * (2. * m).to_radians().sin() + 282.634)
        .rem_euclid(360.);
    let mut ra = (0.91764 * l.to_radians().tan())
        .atan()
        .to_degrees()
        .rem_euclid(360.);
    ra += (l / 90.).floor() * 90. - (ra / 90.).floor() * 90.;
    ra /= 15.;
    let sin_dec = 0.39782 * l.to_radians().sin();
    let cos_dec = sin_dec.asin().cos();
    let h = (90.833_f64.to_radians().cos() - sin_dec * lat.to_radians().sin())
        / (cos_dec * lat.to_radians().cos());
    if !(-1.0..=1.0).contains(&h) {
        return None;
    }
    let hour = if rise {
        360. - h.acos().to_degrees()
    } else {
        h.acos().to_degrees()
    };
    let utc = (hour / 15. + ra - 0.06571 * t - 6.622 - lng).rem_euclid(24.);
    Some(((utc * 60. + offset_minutes as f64).rem_euclid(1440.)).round() as u32 % 1440)
}
pub fn boundaries(s: &Settings, now: DateTime<Local>) -> (u32, u32, u32) {
    let mut rise = s.schedule.sunrise;
    let mut set = s.schedule.sunset;
    if s.schedule.solar {
        if let (Some(lat), Some(lon)) = (s.schedule.latitude, s.schedule.longitude) {
            let offset = now.offset().local_minus_utc() / 60;
            rise = solar_minutes(now.ordinal(), lat, lon, offset, true).unwrap_or(rise);
            set = solar_minutes(now.ordinal(), lat, lon, offset, false).unwrap_or(set);
        }
    }
    (rise, set, s.schedule.bedtime)
}
fn distance(a: f32, b: f32) -> f32 {
    (a - b).rem_euclid(1440.)
}
pub fn scheduled(s: &Settings, minute: f32, rise: u32, set: u32, bed: u32) -> (Profile, Phase) {
    // Events are sorted around the local clock, including schedules crossing midnight.
    let night = (set + 90) % 1440;
    let mut events = [
        (rise, 0, Phase::Day),
        (set, 1, Phase::Sunset),
        (night, 2, Phase::Night),
        (bed, 3, Phase::Bedtime),
    ];
    events.sort_by_key(|e| e.0);
    let idx = events
        .iter()
        .rposition(|e| minute >= e.0 as f32)
        .unwrap_or(3);
    let current = events[idx];
    let next = events[(idx + 1) % 4];
    let prev = events[(idx + 3) % 4];
    let gap_before = distance(current.0 as f32, prev.0 as f32);
    let gap_after = distance(next.0 as f32, current.0 as f32);
    let half = (s.schedule.fade_minutes as f32 / 2.)
        .min(gap_before / 2.)
        .min(gap_after / 2.);
    let since = distance(minute, current.0 as f32);
    if half > 0. && since < half {
        let t = (since + half) / (2. * half);
        return (
            s.phases[prev.1].mix(&s.phases[current.1], t * t * (3. - 2. * t)),
            current.2,
        );
    }
    let until = distance(next.0 as f32, minute);
    let next_next = events[(idx + 2) % 4];
    let next_half = (s.schedule.fade_minutes as f32 / 2.)
        .min(gap_after / 2.)
        .min(distance(next_next.0 as f32, next.0 as f32) / 2.);
    if next_half > 0. && until < next_half {
        let t = (next_half - until) / (2. * next_half);
        return (
            s.phases[current.1].mix(&s.phases[next.1], t * t * (3. - 2. * t)),
            current.2,
        );
    }
    (s.phases[current.1].clone(), current.2)
}
pub fn at(s: &Settings, now: DateTime<Local>) -> (Profile, Phase) {
    let (rise, set, bed) = boundaries(s, now);
    scheduled(
        s,
        now.hour() as f32 * 60. + now.minute() as f32 + now.second() as f32 / 60.,
        rise,
        set,
        bed,
    )
}
