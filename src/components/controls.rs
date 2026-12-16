use leptos::prelude::*;

use crate::app::{use_app, MicStatus};
use crate::components::icons;
use crate::dsp::settings::{
    HighPassSlope, PlotStyle, MAX_HIGHPASS_CUTOFF_HZ, MIN_HIGHPASS_CUTOFF_HZ,
};
use crate::dsp::FFT_SIZES;

#[component]
pub fn ControlDock() -> impl IntoView {
    let state = use_app();
    let settings = state.settings;
    let status = state.status;
    let transport_state = state.clone();

    let fft_buttons = FFT_SIZES
        .into_iter()
        .map(|size| {
            let action_state = state.clone();
            view! {
                <button
                    type="button"
                    class=move || segment_class(settings.get().fft_size == size, false)
                    aria-pressed=move || (settings.get().fft_size == size).to_string()
                    disabled=move || !status.get().is_active()
                    on:click=move |_| {
                        let mut next = action_state.settings.get_untracked();
                        next.fft_size = size;
                        action_state.update_settings(next);
                    }
                >
                    {size.to_string()}
                </button>
            }
        })
        .collect_view();

    let state_log = state.clone();
    let state_linear = state.clone();
    let state_smoothing = state.clone();
    let state_line = state.clone();
    let state_bins = state.clone();
    let state_peak_hold = state.clone();
    let state_highpass = state.clone();
    let state_highpass_cutoff = state.clone();
    let state_highpass_12 = state.clone();
    let state_highpass_24 = state.clone();
    let state_reset = state.clone();

    view! {
        <section class="control-dock" aria-label="Analyzer controls">
            <div class="transport-bar">
                <div class="transport">
                    {move || match transport_state.status.get() {
                        MicStatus::Idle => {
                            let start_state = transport_state.clone();
                            view! {
                                <button
                                    type="button"
                                    class="btn btn-primary btn-transport"
                                    on:click=move |_| start_state.start()
                                >
                                    {icons::mic_icon()}
                                    <span>"Start microphone"</span>
                                </button>
                            }
                            .into_any()
                        }
                        MicStatus::Requesting => view! {
                            <button type="button" class="btn btn-primary btn-transport" disabled=true>
                                <span class="spinner spinner-sm" aria-hidden="true"></span>
                                <span>"Starting…"</span>
                            </button>
                        }
                        .into_any(),
                        MicStatus::Running | MicStatus::Paused => {
                            let pause_state = transport_state.clone();
                            let resume_state = transport_state.clone();
                            let stop_state = transport_state.clone();
                            view! {
                                <div class="transport-group">
                                    {move || {
                                        if status.get() == MicStatus::Paused {
                                            let resume_state = resume_state.clone();
                                            view! {
                                                <button
                                                    type="button"
                                                    class="btn btn-secondary"
                                                    on:click=move |_| resume_state.resume()
                                                >
                                                    {icons::play_icon()}
                                                    <span>"Resume"</span>
                                                </button>
                                            }
                                            .into_any()
                                        } else {
                                            let pause_state = pause_state.clone();
                                            view! {
                                                <button
                                                    type="button"
                                                    class="btn btn-secondary"
                                                    on:click=move |_| pause_state.pause()
                                                >
                                                    {icons::pause_icon()}
                                                    <span>"Pause"</span>
                                                </button>
                                            }
                                            .into_any()
                                        }
                                    }}
                                    <button
                                        type="button"
                                        class="btn btn-stop"
                                        on:click=move |_| stop_state.stop()
                                    >
                                        {icons::stop_icon()}
                                        <span>"Stop"</span>
                                    </button>
                                </div>
                            }
                            .into_any()
                        }
                    }}
                </div>
                <p class="transport-hint">
                    {move || match status.get() {
                        MicStatus::Idle => "Start capture to enable the analyzer controls.",
                        MicStatus::Requesting => "Waiting for microphone permission…",
                        MicStatus::Running => "Settings apply live. Capture keeps running.",
                        MicStatus::Paused => "Capture is suspended. Resume to continue analyzing.",
                    }}
                </p>
                <button
                    type="button"
                    class="btn btn-secondary btn-reset"
                    title="Restore default analyzer settings"
                    on:click=move |_| state_reset.reset_settings()
                >
                    "Reset settings"
                </button>
            </div>

            <div class="control-grid">
                <div class="control-group">
                    <div class="control-heading">
                        <span class="control-label">"FFT size"</span>
                        <span class="control-value">
                            {move || format!("{} samples", settings.get().fft_size)}
                        </span>
                    </div>
                    <div class="segmented" role="group" aria-label="FFT size">
                        {fft_buttons}
                    </div>
                </div>

                <div class="control-group control-group-smoothing">
                    <div class="control-heading">
                        <label class="control-label" for="smoothing-slider">"Smoothing"</label>
                        <span class="control-value">
                            {move || format!("{:.0}%", settings.get().smoothing * 100.0)}
                        </span>
                    </div>
                    <input
                        id="smoothing-slider"
                        class="slider"
                        type="range"
                        min="0"
                        max="100"
                        step="1"
                        prop:value=move || format!("{:.0}", settings.get().smoothing * 100.0)
                        style=move || {
                            format!("--slider-fill: {:.0}%", settings.get().smoothing * 100.0)
                        }
                        disabled=move || !status.get().is_active()
                        on:input=move |ev| {
                            if let Ok(value) = event_target_value(&ev).parse::<f32>() {
                                let mut next = state_smoothing.settings.get_untracked();
                                next.smoothing = (value / 100.0).clamp(0.0, 1.0);
                                state_smoothing.update_settings(next);
                            }
                        }
                    />
                    <div class="slider-scale" aria-hidden="true">
                        <span>"Fast"</span>
                        <span>"Smooth"</span>
                    </div>
                </div>

                <div class="control-group">
                    <div class="control-heading">
                        <span class="control-label">"Frequency axis"</span>
                        <span class="control-value">
                            {move || if settings.get().log_scale { "Logarithmic" } else { "Linear" }}
                        </span>
                    </div>
                    <div class="segmented" role="group" aria-label="Frequency axis">
                        <button
                            type="button"
                            class=move || segment_class(settings.get().log_scale, false)
                            aria-pressed=move || settings.get().log_scale.to_string()
                            disabled=move || !status.get().is_active()
                            on:click=move |_| {
                                let mut next = state_log.settings.get_untracked();
                                next.log_scale = true;
                                state_log.update_settings(next);
                            }
                        >
                            "Log"
                        </button>
                        <button
                            type="button"
                            class=move || segment_class(!settings.get().log_scale, false)
                            aria-pressed=move || (!settings.get().log_scale).to_string()
                            disabled=move || !status.get().is_active()
                            on:click=move |_| {
                                let mut next = state_linear.settings.get_untracked();
                                next.log_scale = false;
                                state_linear.update_settings(next);
                            }
                        >
                            "Linear"
                        </button>
                    </div>
                </div>

                <div class="control-group">
                    <div class="control-heading">
                        <span class="control-label">"Display"</span>
                        <span class="control-value">
                            {move || match settings.get().plot_style {
                                PlotStyle::Line => "Line",
                                PlotStyle::Bins => "Bins",
                            }}
                        </span>
                    </div>
                    <div class="segmented" role="group" aria-label="Spectrum display style">
                        <button
                            type="button"
                            class=move || segment_class(settings.get().plot_style == PlotStyle::Line, false)
                            aria-pressed=move || (settings.get().plot_style == PlotStyle::Line).to_string()
                            disabled=move || !status.get().is_active()
                            on:click=move |_| {
                                let mut next = state_line.settings.get_untracked();
                                next.plot_style = PlotStyle::Line;
                                state_line.update_settings(next);
                            }
                        >
                            "Line"
                        </button>
                        <button
                            type="button"
                            class=move || segment_class(settings.get().plot_style == PlotStyle::Bins, false)
                            aria-pressed=move || (settings.get().plot_style == PlotStyle::Bins).to_string()
                            disabled=move || !status.get().is_active()
                            on:click=move |_| {
                                let mut next = state_bins.settings.get_untracked();
                                next.plot_style = PlotStyle::Bins;
                                state_bins.update_settings(next);
                            }
                        >
                            "Bins"
                        </button>
                    </div>
                </div>

                <div class="control-group control-group-peak">
                    <div class="control-heading">
                        <span class="control-label">"Peak hold"</span>
                        <span class="control-value">
                            {move || if settings.get().peak_hold { "On" } else { "Off" }}
                        </span>
                    </div>
                    <button
                        type="button"
                        class=move || toggle_class(settings.get().peak_hold)
                        role="switch"
                        aria-checked=move || settings.get().peak_hold.to_string()
                        aria-label="Peak hold"
                        disabled=move || !status.get().is_active()
                        on:click=move |_| {
                            let mut next = state_peak_hold.settings.get_untracked();
                            next.peak_hold = !next.peak_hold;
                            state_peak_hold.update_settings(next);
                        }
                    >
                        <span class="toggle-track" aria-hidden="true">
                            <span class="toggle-thumb"></span>
                        </span>
                        <span class="toggle-text">
                            {move || if settings.get().peak_hold { "Showing held peaks" } else { "Hidden" }}
                        </span>
                    </button>
                </div>

                <div class="control-group control-group-highpass">
                    <div class="control-heading highpass-heading">
                        <span class="control-label">"High-pass filter"</span>
                        <span class="control-value">
                            {move || {
                                let settings = settings.get();
                                if settings.highpass_enabled {
                                    format!("On · {:.0} Hz", settings.highpass_cutoff_hz)
                                } else {
                                    "Off".to_string()
                                }
                            }}
                        </span>
                    </div>
                    <div class="highpass-controls">
                        <button
                            type="button"
                            class=move || toggle_class(settings.get().highpass_enabled)
                            role="switch"
                            aria-checked=move || settings.get().highpass_enabled.to_string()
                            aria-label="High-pass filter"
                            disabled=move || !status.get().is_active()
                            on:click=move |_| {
                                let mut next = state_highpass.settings.get_untracked();
                                next.highpass_enabled = !next.highpass_enabled;
                                state_highpass.update_settings(next);
                            }
                        >
                            <span class="toggle-track" aria-hidden="true">
                                <span class="toggle-thumb"></span>
                            </span>
                            <span class="toggle-text">
                                {move || if settings.get().highpass_enabled { "Enabled" } else { "Disabled" }}
                            </span>
                        </button>

                        <div class="highpass-param highpass-cutoff">
                            <div class="highpass-param-heading">
                                <label class="control-label" for="highpass-cutoff">
                                    "Cutoff"
                                </label>
                                <span class="control-value">
                                    {move || format!("{:.0} Hz", settings.get().highpass_cutoff_hz)}
                                </span>
                            </div>
                            <input
                                id="highpass-cutoff"
                                class="slider"
                                type="range"
                                min="10"
                                max="1000"
                                step="1"
                                prop:value=move || {
                                    format!("{:.0}", settings.get().highpass_cutoff_hz)
                                }
                                style=move || {
                                    let cutoff = settings.get().highpass_cutoff_hz;
                                    let pct = (cutoff - MIN_HIGHPASS_CUTOFF_HZ)
                                        / (MAX_HIGHPASS_CUTOFF_HZ - MIN_HIGHPASS_CUTOFF_HZ)
                                        * 100.0;
                                    format!("--slider-fill: {pct:.0}%")
                                }
                                disabled=move || {
                                    !status.get().is_active()
                                        || !settings.get().highpass_enabled
                                }
                                on:input=move |ev| {
                                    if let Ok(value) = event_target_value(&ev).parse::<f32>() {
                                        let mut next =
                                            state_highpass_cutoff.settings.get_untracked();
                                        next.highpass_cutoff_hz = value.clamp(
                                            MIN_HIGHPASS_CUTOFF_HZ,
                                            MAX_HIGHPASS_CUTOFF_HZ,
                                        );
                                        state_highpass_cutoff.update_settings(next);
                                    }
                                }
                            />
                        </div>

                        <div class="highpass-param highpass-slope">
                            <div class="highpass-param-heading">
                                <span class="control-label">"Slope"</span>
                                <span class="control-value">
                                    {move || match settings.get().highpass_slope {
                                        HighPassSlope::Twelve => "12 dB/oct",
                                        HighPassSlope::TwentyFour => "24 dB/oct",
                                    }}
                                </span>
                            </div>
                            <div class="segmented" role="group" aria-label="High-pass slope">
                                <button
                                    type="button"
                                    class=move || segment_class(
                                        settings.get().highpass_slope == HighPassSlope::Twelve,
                                        false,
                                    )
                                    aria-pressed=move || {
                                        (settings.get().highpass_slope == HighPassSlope::Twelve)
                                            .to_string()
                                    }
                                    disabled=move || {
                                        !status.get().is_active()
                                            || !settings.get().highpass_enabled
                                    }
                                    on:click=move |_| {
                                        let mut next = state_highpass_12.settings.get_untracked();
                                        next.highpass_slope = HighPassSlope::Twelve;
                                        state_highpass_12.update_settings(next);
                                    }
                                >
                                    "12 dB/oct"
                                </button>
                                <button
                                    type="button"
                                    class=move || segment_class(
                                        settings.get().highpass_slope == HighPassSlope::TwentyFour,
                                        false,
                                    )
                                    aria-pressed=move || {
                                        (settings.get().highpass_slope == HighPassSlope::TwentyFour)
                                            .to_string()
                                    }
                                    disabled=move || {
                                        !status.get().is_active()
                                            || !settings.get().highpass_enabled
                                    }
                                    on:click=move |_| {
                                        let mut next = state_highpass_24.settings.get_untracked();
                                        next.highpass_slope = HighPassSlope::TwentyFour;
                                        state_highpass_24.update_settings(next);
                                    }
                                >
                                    "24 dB/oct"
                                </button>
                            </div>
                        </div>
                    </div>
                </div>
            </div>
        </section>
    }
}

fn segment_class(selected: bool, _extra: bool) -> &'static str {
    if selected {
        "segment is-selected"
    } else {
        "segment"
    }
}

fn toggle_class(on: bool) -> &'static str {
    if on {
        "toggle is-on"
    } else {
        "toggle"
    }
}
