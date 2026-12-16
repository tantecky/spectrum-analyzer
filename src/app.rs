use std::cell::{Cell, RefCell};
use std::rc::Rc;

use leptos::prelude::*;
use send_wrapper::SendWrapper;
use wasm_bindgen_futures::spawn_local;

use crate::audio::capture::{create_context, AudioSession, CaptureError, CaptureErrorKind};
use crate::components::{AnalyzerPanel, ControlDock, SiteFooter, SiteHeader, UpdateBanner};
use crate::dsp::fft::Peak;
use crate::dsp::settings::{AnalysisSettings, DEFAULT_SAMPLE_RATE};
use crate::dsp::SpectrumEngine;
use crate::pwa::{self, PwaRuntime};
use crate::storage;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MicStatus {
    Idle,
    Requesting,
    Running,
    Paused,
}

impl MicStatus {
    pub fn label(self) -> &'static str {
        match self {
            MicStatus::Idle => "Idle",
            MicStatus::Requesting => "Connecting",
            MicStatus::Running => "Live",
            MicStatus::Paused => "Paused",
        }
    }

    pub fn is_active(self) -> bool {
        matches!(self, MicStatus::Running | MicStatus::Paused)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Readout {
    pub peak: Option<Peak>,
    pub sample_rate: f32,
}

impl Default for Readout {
    fn default() -> Self {
        Self {
            peak: None,
            sample_rate: DEFAULT_SAMPLE_RATE,
        }
    }
}

/// Application state shared with the UI. All fields are cheap handles, so
/// cloning this struct for closures only increments reference counts.
#[derive(Clone)]
pub struct AppState {
    pub status: ReadSignal<MicStatus>,
    pub set_status: WriteSignal<MicStatus>,
    pub error: ReadSignal<Option<CaptureError>>,
    pub set_error: WriteSignal<Option<CaptureError>>,
    pub settings: ReadSignal<AnalysisSettings>,
    pub set_settings: WriteSignal<AnalysisSettings>,
    pub readout: ReadSignal<Readout>,
    pub set_readout: WriteSignal<Readout>,
    pub install_available: ReadSignal<bool>,
    pub update_available: ReadSignal<bool>,
    pub engine: Rc<RefCell<SpectrumEngine>>,
    pub session: Rc<RefCell<Option<AudioSession>>>,
    generation: Rc<Cell<u64>>,
    destroyed: Rc<Cell<bool>>,
    _pwa: Rc<PwaRuntime>,
}

// Context values in Leptos require Send + Sync. The whole app runs on the
// browser's single thread, so wrapping the state is sound and lets any
// component retrieve it with `use_app()`.
pub type AppCtx = SendWrapper<AppState>;

pub fn use_app() -> AppCtx {
    expect_context::<AppCtx>()
}

impl AppState {
    pub fn new() -> Self {
        let (install_available, set_install_available) = signal(false);
        let (update_available, set_update_available) = signal(false);
        let pwa_runtime = Rc::new(pwa::init(set_install_available, set_update_available));

        let initial_settings = storage::load_settings();
        let (status, set_status) = signal(MicStatus::Idle);
        let (error, set_error) = signal(None::<CaptureError>);
        let (settings, set_settings) = signal(initial_settings);
        let (readout, set_readout) = signal(Readout::default());

        Self {
            status,
            set_status,
            error,
            set_error,
            settings,
            set_settings,
            readout,
            set_readout,
            install_available,
            update_available,
            engine: Rc::new(RefCell::new(SpectrumEngine::new(
                DEFAULT_SAMPLE_RATE,
                initial_settings,
            ))),
            session: Rc::new(RefCell::new(None)),
            generation: Rc::new(Cell::new(0)),
            destroyed: Rc::new(Cell::new(false)),
            _pwa: pwa_runtime,
        }
    }

    fn next_generation(&self) -> u64 {
        let next = self.generation.get().wrapping_add(1);
        self.generation.set(next);
        next
    }

    /// Applies new analysis settings live. The UI signal and engine copy are
    /// updated together; capture does not need to restart.
    pub fn update_settings(&self, settings: AnalysisSettings) {
        let sanitized = settings.sanitized();
        self.engine.borrow_mut().apply_settings(sanitized);
        self.set_settings.set(sanitized);
        storage::save_settings(&sanitized);
    }

    pub fn reset_settings(&self) {
        self.update_settings(AnalysisSettings::default());
    }

    pub fn start(&self) {
        if self.destroyed.get() || self.status.get_untracked() != MicStatus::Idle {
            return;
        }
        // Do not leave a previous error visible while retrying.
        self.set_error.set(None);
        self.set_status.set(MicStatus::Requesting);

        let generation = self.next_generation();
        // Creating/resuming the AudioContext must happen synchronously inside
        // this click handler to satisfy autoplay policies.
        let context = match create_context() {
            Ok(context) => context,
            Err(error) => {
                self.fail_start(generation, error);
                return;
            }
        };

        let state = self.clone();
        spawn_local(async move {
            let result = AudioSession::start(context, state.engine.clone()).await;

            if state.destroyed.get() || state.generation.get() != generation {
                // Capture was stopped or restarted while permission was pending.
                if let Ok(session) = result {
                    session.shutdown();
                }
                return;
            }

            match result {
                Ok(session) => {
                    *state.session.borrow_mut() = Some(session);
                    state.set_status.set(MicStatus::Running);
                }
                Err(error) => state.fail_start(generation, error),
            }
        });
    }

    fn fail_start(&self, generation: u64, error: CaptureError) {
        if self.destroyed.get() || self.generation.get() != generation {
            return;
        }
        self.engine.borrow_mut().reset();
        self.set_readout.set(Readout::default());
        self.set_error.set(Some(error));
        self.set_status.set(MicStatus::Idle);
    }

    pub fn pause(&self) {
        if self.status.get_untracked() != MicStatus::Running {
            return;
        }
        let result = self
            .session
            .borrow()
            .as_ref()
            .map(|session| session.suspend());
        match result {
            Some(Ok(_promise)) => self.set_status.set(MicStatus::Paused),
            Some(Err(_)) => self.abort_with_error(CaptureError {
                kind: CaptureErrorKind::AudioContextFailed,
                detail: Some("AudioContext.suspend failed".to_string()),
            }),
            None => self.stop(),
        }
    }

    pub fn resume(&self) {
        if self.status.get_untracked() != MicStatus::Paused {
            return;
        }
        let result = self
            .session
            .borrow()
            .as_ref()
            .map(|session| session.resume());
        match result {
            Some(Ok(_promise)) => self.set_status.set(MicStatus::Running),
            Some(Err(_)) => self.abort_with_error(CaptureError {
                kind: CaptureErrorKind::AudioContextFailed,
                detail: Some("AudioContext.resume failed".to_string()),
            }),
            None => self.stop(),
        }
    }

    pub fn stop(&self) {
        self.next_generation();
        self.take_and_shutdown_session();
        self.engine.borrow_mut().reset();
        self.set_readout.set(Readout::default());
        self.set_error.set(None);
        self.set_status.set(MicStatus::Idle);
    }

    /// Stops capture because of an error and returns to the idle screen with
    /// the error overlay visible.
    fn abort_with_error(&self, error: CaptureError) {
        self.next_generation();
        self.take_and_shutdown_session();
        self.engine.borrow_mut().reset();
        self.set_readout.set(Readout::default());
        self.set_error.set(Some(error));
        self.set_status.set(MicStatus::Idle);
    }

    fn take_and_shutdown_session(&self) {
        let session = self.session.borrow_mut().take();
        if let Some(session) = session {
            session.shutdown();
        }
    }

    /// Called by the throttled UI poll: refreshes the numeric readout and
    /// handles a microphone track that ended on its own (unplugged, revoked).
    pub fn poll(&self) {
        if self.destroyed.get() {
            return;
        }
        let status = self.status.get_untracked();
        let (peak, sample_rate) = {
            let engine = self.engine.borrow();
            let peak = if status.is_active() {
                engine.peak()
            } else {
                None
            };
            (peak, engine.sample_rate())
        };
        self.set_readout.set(Readout { peak, sample_rate });

        let ended = self
            .session
            .borrow()
            .as_ref()
            .map(|session| session.has_ended())
            .unwrap_or(false);
        if ended && status.is_active() {
            self.abort_with_error(CaptureError {
                kind: CaptureErrorKind::Disconnected,
                detail: Some("MediaStreamTrack ended".to_string()),
            });
        }
    }

    /// Releases every browser resource. Safe to call more than once.
    pub fn shutdown(&self) {
        if self.destroyed.replace(true) {
            return;
        }
        self.next_generation();
        self.take_and_shutdown_session();
        self.engine.borrow_mut().reset();
    }
}

#[component]
pub fn App() -> impl IntoView {
    let state = AppState::new();
    provide_context(SendWrapper::new(state.clone()));

    let cleanup_state = SendWrapper::new(state);
    on_cleanup(move || cleanup_state.shutdown());

    view! {
        <div class="app">
            <div class="app-glow" aria-hidden="true"></div>
            <SiteHeader />
            <main class="app-main">
                <AnalyzerPanel />
                <ControlDock />
                <SiteFooter />
            </main>
            <UpdateBanner />
        </div>
    }
}
