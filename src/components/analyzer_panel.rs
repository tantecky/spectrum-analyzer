use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use send_wrapper::SendWrapper;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use web_sys::{console, Event, HtmlCanvasElement, ResizeObserver};

use crate::app::{use_app, AppCtx, MicStatus};
use crate::components::icons;
use crate::dsp::fft::Peak;
use crate::render::renderer::SpectrumRenderer;

type FrameCallback = Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>>;

#[component]
pub fn AnalyzerPanel() -> impl IntoView {
    let state = use_app();
    let canvas_ref = NodeRef::<leptos::html::Canvas>::new();

    let state_for_effect = state.clone();
    Effect::new(move |_| {
        if let Some(canvas) = canvas_ref.get() {
            let cleanup = SendWrapper::new(setup_analyzer(canvas, state_for_effect.clone()));
            on_cleanup(move || {
                let cleanup = cleanup.take();
                cleanup();
            });
        }
    });

    let status = state.status;
    let error = state.error;
    let readout = state.readout;
    let settings = state.settings;
    let actions = state.clone();

    view! {
        <section class="analyzer-card" aria-label="Spectrum analyzer">
            <div class="analyzer-topbar">
                <div class="readout-group">
                    <div class="readout readout-frequency">
                        <span class="readout-label">"Peak frequency"</span>
                        <span class="readout-value">
                            {move || {
                                let peak = readout.get().peak;
                                view! {
                                    <span class="readout-number">
                                        {format_peak_frequency(peak)}
                                    </span>
                                    {peak.map(|_| view! { <span class="readout-unit">"Hz"</span> })}
                                }
                            }}
                        </span>
                    </div>
                    <div class="readout readout-level">
                        <span class="readout-label">"Peak level"</span>
                        <span class="readout-value">
                            {move || format_peak_level(readout.get().peak)}
                        </span>
                    </div>
                </div>
                <div class="meta-group">
                    <span class="meta-pill">
                        {move || format!("{:.1} kHz", readout.get().sample_rate / 1000.0)}
                    </span>
                    <span class="meta-pill">
                        {move || format!("FFT {}", settings.get().fft_size)}
                    </span>
                </div>
            </div>

            <div class="canvas-stage">
                <canvas
                    node_ref=canvas_ref
                    class="spectrum-canvas"
                    role="img"
                    aria-label="Real-time audio spectrum plot"
                ></canvas>

                {move || match status.get() {
                    MicStatus::Idle => match error.get() {
                        Some(err) => {
                            let title = err.title();
                            let message = err.message();
                            let hint = err.hint();
                            let retry_state = actions.clone();
                            view! {
                                <div class="stage-overlay">
                                    <div class="stage-card stage-card-error" role="alert">
                                        <div class="stage-icon is-warning" aria-hidden="true">
                                            {icons::warning_icon()}
                                        </div>
                                        <p class="eyebrow">"Microphone unavailable"</p>
                                        <h2>{title}</h2>
                                        <p class="stage-copy">{message}</p>
                                        {hint.map(|text| view! { <p class="stage-hint">{text}</p> })}
                                        <button
                                            type="button"
                                            class="btn btn-primary btn-lg"
                                            on:click=move |_| retry_state.start()
                                        >
                                            {icons::refresh_icon()}
                                            <span>"Try again"</span>
                                        </button>
                                    </div>
                                </div>
                            }
                            .into_any()
                        }
                        None => {
                            let start_state = actions.clone();
                            view! {
                                <div class="stage-overlay">
                                    <div class="stage-card">
                                        <div class="stage-icon" aria-hidden="true">{icons::waves_icon()}</div>
                                        <p class="eyebrow">"Microphone · On-device analysis"</p>
                                        <h2>"See sound in real time"</h2>
                                        <p class="stage-copy">
                                            "Start your microphone to reveal the frequencies around you. Audio is analyzed entirely on this device and never leaves it."
                                        </p>
                                        <button
                                            type="button"
                                            class="btn btn-primary btn-lg"
                                            on:click=move |_| start_state.start()
                                        >
                                            {icons::mic_icon()}
                                            <span>"Start microphone"</span>
                                        </button>
                                        <p class="stage-footnote">
                                            "Your browser will ask for microphone permission."
                                        </p>
                                    </div>
                                </div>
                            }
                            .into_any()
                        }
                    },
                    MicStatus::Requesting => {
                        let cancel_state = actions.clone();
                        view! {
                            <div class="stage-overlay">
                                <div class="stage-card" role="status" aria-live="polite">
                                    <div class="stage-icon is-requesting" aria-hidden="true">
                                        <span class="spinner"></span>
                                    </div>
                                    <p class="eyebrow">"Microphone access"</p>
                                    <h2>"Waiting for permission"</h2>
                                    <p class="stage-copy">
                                        "Allow microphone access in your browser to begin. If no prompt appears, check the site permissions next to the address bar."
                                    </p>
                                    <button
                                        type="button"
                                        class="btn btn-ghost"
                                        on:click=move |_| cancel_state.stop()
                                    >
                                        "Cancel"
                                    </button>
                                </div>
                            </div>
                        }
                        .into_any()
                    }
                    MicStatus::Running | MicStatus::Paused => ().into_any(),
                }}

                {move || {
                    (status.get() == MicStatus::Paused).then(|| {
                        view! {
                            <div class="paused-badge" role="status">
                                {icons::pause_icon()}
                                <span>"Paused — last spectrum shown"</span>
                            </div>
                        }
                        .into_any()
                    })
                }}
            </div>
        </section>
    }
}

fn setup_analyzer(canvas: HtmlCanvasElement, state: AppCtx) -> Box<dyn FnOnce()> {
    let Some(window) = web_sys::window() else {
        return Box::new(|| {});
    };

    let renderer = match SpectrumRenderer::new(&canvas) {
        Ok(renderer) => Rc::new(RefCell::new(renderer)),
        Err(error) => {
            console::error_1(&error);
            return Box::new(|| {});
        }
    };

    // ResizeObserver marks the layout dirty; the actual canvas resize happens
    // inside the animation frame to avoid layout work in observer callbacks.
    let dirty = Rc::new(Cell::new(true));
    let dirty_observer = dirty.clone();
    let observer_callback = Closure::<dyn FnMut()>::new(move || dirty_observer.set(true));
    let observer = ResizeObserver::new(observer_callback.as_ref().unchecked_ref())
        .ok()
        .inspect(|observer| observer.observe(&canvas));

    // Window resize also catches DPR changes when the window moves between
    // displays, which may not change the element's CSS box.
    let dirty_window = dirty.clone();
    let window_resize_callback = Closure::<dyn FnMut(Event)>::new(move |_| dirty_window.set(true));
    let _ = window.add_event_listener_with_callback(
        "resize",
        window_resize_callback.as_ref().unchecked_ref(),
    );

    // Throttled numeric readout + microphone-disconnect detection. Nothing in
    // the 60 fps loop touches the DOM or Leptos signals.
    let poll_state = state.clone();
    let interval =
        set_interval_with_handle(move || poll_state.poll(), Duration::from_millis(200)).ok();

    let active = Rc::new(Cell::new(true));
    let raf_id = Rc::new(Cell::new(0));
    let callback_holder: FrameCallback = Rc::new(RefCell::new(None));

    let loop_active = active.clone();
    let loop_raf_id = raf_id.clone();
    let loop_holder = callback_holder.clone();
    let loop_window = window.clone();
    let loop_canvas = canvas.clone();
    let loop_renderer = renderer.clone();
    let loop_state = state.clone();
    let loop_dirty = dirty.clone();
    let mut last_timestamp: Option<f64> = None;

    *callback_holder.borrow_mut() = Some(Closure::wrap(Box::new(move |timestamp: f64| {
        if !loop_active.get() {
            return;
        }

        let dt = match last_timestamp {
            Some(previous) => ((timestamp - previous) / 1000.0) as f32,
            None => 1.0 / 60.0,
        };
        last_timestamp = Some(timestamp);
        // Clamp long gaps (background tab, debugger pause) so the display does
        // not snap violently on the first frame after resuming.
        let dt = dt.clamp(0.0, 0.1);

        if loop_dirty.replace(false) {
            let dpr = loop_window.device_pixel_ratio();
            let rect = loop_canvas.get_bounding_client_rect();
            loop_renderer
                .borrow_mut()
                .resize(rect.width(), rect.height(), dpr);
        }

        let columns = loop_renderer.borrow().columns();
        loop_state.engine.borrow_mut().update(dt, columns);

        {
            let engine = loop_state.engine.borrow();
            let mut renderer = loop_renderer.borrow_mut();
            renderer.sync_axis(engine.sample_rate(), engine.settings().log_scale);
            renderer.set_plot_style(engine.settings().plot_style);
            renderer.set_draw_peaks(engine.peak_hold_enabled());
            renderer.render(engine.current_columns(), engine.peak_columns());
        }

        let holder = loop_holder.borrow();
        if let Some(callback) = holder.as_ref() {
            if let Ok(id) = loop_window.request_animation_frame(callback.as_ref().unchecked_ref()) {
                loop_raf_id.set(id);
            }
        }
    }) as Box<dyn FnMut(f64)>));

    {
        let holder = callback_holder.borrow();
        if let Some(callback) = holder.as_ref() {
            if let Ok(id) = window.request_animation_frame(callback.as_ref().unchecked_ref()) {
                raf_id.set(id);
            }
        }
    }

    Box::new(move || {
        active.set(false);
        let _ = window.cancel_animation_frame(raf_id.get());
        // Break the callback -> holder -> callback reference cycle.
        *callback_holder.borrow_mut() = None;
        if let Some(observer) = &observer {
            observer.disconnect();
        }
        let _ = window.remove_event_listener_with_callback(
            "resize",
            window_resize_callback.as_ref().unchecked_ref(),
        );
        if let Some(interval) = interval {
            interval.clear();
        }
        drop(observer_callback);
    })
}

fn format_peak_frequency(peak: Option<Peak>) -> String {
    let Some(peak) = peak else {
        return "—".to_string();
    };
    format!("{:.0}", peak.frequency_hz)
}

fn format_peak_level(peak: Option<Peak>) -> String {
    let Some(peak) = peak else {
        return "—".to_string();
    };
    let level = if peak.level_db.abs() < 0.05 {
        0.0
    } else {
        peak.level_db
    };
    format!("{level:.1} dBFS")
}
