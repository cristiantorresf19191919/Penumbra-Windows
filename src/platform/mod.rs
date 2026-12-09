use crate::{model::Profile, tone::Ramp};
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}
#[derive(Clone, Debug)]
pub struct Monitor {
    pub id: String,
    pub name: String,
    pub rect: Rect,
    pub gamma: bool,
    pub hardware_brightness: bool,
}
#[derive(Clone, Debug, Default)]
pub struct Foreground {
    pub executable: String,
    pub rect: Option<Rect>,
    pub fullscreen: bool,
    pub idle_seconds: u32,
}
#[derive(Clone, Copy, Debug)]
pub enum Action {
    Toggle,
    Warmer,
    Cooler,
    Dimmer,
    Brighter,
    Read,
    Focus,
    DarkRoom,
    Restore,
    Show,
    Quit,
}
#[derive(Clone, Debug)]
pub struct Overlay {
    pub profile: Profile,
    pub opacity: f32,
    pub focus: Option<Rect>,
    pub focus_amount: f32,
}
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::{Backend, SingleInstance, atomic_replace, guardian};
#[cfg(not(windows))]
mod preview;
#[cfg(not(windows))]
pub use preview::Backend;
// Only used by the native backend; makes math and model tests platform independent.
pub fn unused_ramp_type(_: &Ramp) {}
