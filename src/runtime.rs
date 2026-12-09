//! Display ownership lives on one worker thread, independent of window visibility.
use crate::{
    engine::Engine,
    model::{Profile, Settings},
    platform::{Action, Monitor},
    schedule::Phase,
};
use std::{
    sync::{Arc, Mutex, mpsc},
    thread,
    time::{Duration, Instant},
};
#[derive(Clone)]
struct State {
    monitors: Vec<Monitor>,
    effective: Profile,
    phase: Phase,
    reason: String,
    warnings: Vec<String>,
    diagnostics: Vec<String>,
    color_status: String,
    lux: Option<f32>,
    break_remaining: u32,
    volume: Option<f32>,
    tray: bool,
}
impl Default for State {
    fn default() -> Self {
        Self {
            monitors: vec![],
            effective: Profile::default(),
            phase: Phase::Day,
            reason: "Starting display control…".into(),
            warnings: vec![],
            diagnostics: vec![],
            color_status: "Contrast: starting display control…".into(),
            lux: None,
            break_remaining: 0,
            volume: None,
            tray: false,
        }
    }
}
enum Command {
    Settings(Box<Settings>),
    Preview,
    CancelPreview,
    SkipBreak,
    Refresh,
    Restore,
    Volume(f32),
    Login(bool),
    Exit,
}
pub struct BackendProxy {
    tx: mpsc::Sender<Command>,
    shared: Arc<Mutex<State>>,
}
impl BackendProxy {
    pub fn has_tray(&self) -> bool {
        self.shared.lock().is_ok_and(|s| s.tray)
    }
    pub fn volume(&self) -> Result<f32, String> {
        self.shared
            .lock()
            .ok()
            .and_then(|s| s.volume)
            .ok_or_else(|| "System volume unavailable".into())
    }
    pub fn set_volume(&self, value: f32) -> Result<(), String> {
        self.tx
            .send(Command::Volume(value))
            .map_err(|_| "Display worker stopped".into())
    }
    pub fn login(&self, value: bool) -> Result<(), String> {
        self.tx
            .send(Command::Login(value))
            .map_err(|_| "Display worker stopped".into())
    }
    pub fn restore(&mut self) {
        let _ = self.tx.send(Command::Restore);
    }
    pub fn color_status(&self) -> String {
        self.shared
            .lock()
            .map(|s| s.color_status.clone())
            .unwrap_or_else(|_| "Contrast: display worker unavailable.".into())
    }
    pub fn diagnostics(&self) -> Vec<String> {
        self.shared
            .lock()
            .map(|s| s.diagnostics.clone())
            .unwrap_or_default()
    }
}
pub struct Controller {
    pub backend: BackendProxy,
    pub monitors: Vec<Monitor>,
    pub effective: Profile,
    pub phase: Phase,
    pub reason: String,
    pub warnings: Vec<String>,
    pub lux: Option<f32>,
    pub break_remaining: u32,
    tx: mpsc::Sender<Command>,
    settings_rx: mpsc::Receiver<Settings>,
    actions_rx: mpsc::Receiver<Action>,
    last_sent: String,
    join: Option<thread::JoinHandle<()>>,
}
impl Controller {
    pub fn new(settings: Settings, wake: impl Fn() + Send + 'static) -> Self {
        let (tx, rx) = mpsc::channel();
        let (settings_tx, settings_rx) = mpsc::channel();
        let (actions_tx, actions_rx) = mpsc::channel();
        let shared = Arc::new(Mutex::new(State::default()));
        let worker_shared = shared.clone();
        let initial = serde_json::to_string(&settings).unwrap_or_default();
        let join = thread::spawn(move || {
            let mut engine = Engine::new();
            let mut settings = settings;
            let mut last_audio = Instant::now() - Duration::from_secs(3);
            let mut audio = None;
            let mut last_publish = Instant::now();
            loop {
                match rx.recv_timeout(Duration::from_millis(100)) {
                    Ok(Command::Exit) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    Ok(Command::Settings(s)) => settings = *s,
                    Ok(Command::Preview) => engine.preview(),
                    Ok(Command::CancelPreview) => engine.cancel_preview(),
                    Ok(Command::SkipBreak) => engine.skip_break(&settings),
                    Ok(Command::Refresh) => engine.refresh(),
                    Ok(Command::Restore) => {
                        settings.paused = true;
                        engine.backend.restore();
                    }
                    Ok(Command::Volume(v)) => {
                        if let Err(e) = engine.backend.set_volume(v) {
                            engine.warn(e);
                        }
                    }
                    Ok(Command::Login(on)) => {
                        if let Err(e) = engine.backend.login(on) {
                            engine.warn(e);
                            settings.launch_at_login = !on;
                            let _ = settings_tx.send(settings.clone());
                        }
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                }
                for action in engine.actions() {
                    if matches!(action, Action::Show | Action::Quit) {
                        let _ = actions_tx.send(action);
                        wake();
                        continue;
                    }
                    apply_action(&mut settings, &engine.effective, action);
                    let _ = settings_tx.send(settings.clone());
                    wake();
                }
                engine.tick(&settings);
                if last_audio.elapsed() > Duration::from_secs(2) {
                    audio = engine.backend.volume().ok();
                    last_audio = Instant::now();
                }
                if let Ok(mut state) = worker_shared.lock() {
                    *state = State {
                        monitors: engine.monitors.clone(),
                        effective: engine.effective.clone(),
                        phase: engine.phase,
                        reason: engine.reason.clone(),
                        warnings: engine.warnings.clone(),
                        diagnostics: engine.backend.diagnostics(),
                        color_status: engine.backend.color_status(),
                        lux: engine.lux,
                        break_remaining: engine.break_remaining,
                        volume: audio,
                        tray: engine.backend.has_tray(),
                    };
                }
                if last_publish.elapsed() > Duration::from_secs(1) {
                    wake();
                    last_publish = Instant::now();
                }
            }
            engine.backend.restore();
        });
        Self {
            backend: BackendProxy {
                tx: tx.clone(),
                shared,
            },
            monitors: vec![],
            effective: Profile::default(),
            phase: Phase::Day,
            reason: "Starting display control…".into(),
            warnings: vec![],
            lux: None,
            break_remaining: 0,
            tx,
            settings_rx,
            actions_rx,
            last_sent: initial,
            join: Some(join),
        }
    }
    pub fn tick(&mut self, s: &Settings) {
        let serialized = serde_json::to_string(s).unwrap_or_default();
        if serialized != self.last_sent {
            let _ = self.tx.send(Command::Settings(Box::new(s.clone())));
            self.last_sent = serialized;
        }
        if let Ok(state) = self.backend.shared.lock() {
            self.monitors = state.monitors.clone();
            self.effective = state.effective.clone();
            self.phase = state.phase;
            self.reason = state.reason.clone();
            self.warnings = state.warnings.clone();
            self.lux = state.lux;
            self.break_remaining = state.break_remaining;
        }
    }
    pub fn settings_changes(&self) -> Option<Settings> {
        self.settings_rx.try_iter().last()
    }
    pub fn actions(&self) -> Vec<Action> {
        self.actions_rx.try_iter().collect()
    }
    pub fn preview(&mut self) {
        let _ = self.tx.send(Command::Preview);
    }
    pub fn cancel_preview(&mut self) {
        let _ = self.tx.send(Command::CancelPreview);
    }
    pub fn refresh(&mut self) {
        let _ = self.tx.send(Command::Refresh);
    }
    pub fn skip_break(&mut self, _: &Settings) {
        let _ = self.tx.send(Command::SkipBreak);
    }
}
impl Drop for Controller {
    fn drop(&mut self) {
        let _ = self.tx.send(Command::Exit);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}
pub fn apply_action(s: &mut Settings, current: &Profile, action: Action) {
    let manual = matches!(
        action,
        Action::Warmer | Action::Cooler | Action::Dimmer | Action::Brighter
    );
    if manual && s.schedule.enabled {
        s.profile = current.clone();
        s.schedule.enabled = false;
    }
    match action {
        Action::Toggle => {
            let paused = s.paused_at(chrono::Local::now().timestamp());
            s.paused = !paused;
            s.pause_until = 0;
            s.enabled = true;
        }
        Action::Restore => s.paused = true,
        Action::Read => s.read_mode = !s.read_mode,
        Action::Focus => s.focus = !s.focus,
        Action::DarkRoom => s.profile.dark_room = !s.profile.dark_room,
        Action::Warmer => s.profile.temperature = (s.profile.temperature - 200.).max(1200.),
        Action::Cooler => s.profile.temperature = (s.profile.temperature + 200.).min(6500.),
        Action::Dimmer => s.profile.brightness = (s.profile.brightness - 0.05).max(0.005),
        Action::Brighter => s.profile.brightness = (s.profile.brightness + 0.05).min(1.),
        _ => {}
    }
    if manual {
        s.auto_suspend_until = chrono::Local::now().timestamp() + 1800;
    }
}
