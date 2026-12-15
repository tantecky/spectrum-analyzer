use leptos::prelude::*;

use crate::app::{use_app, MicStatus};
use crate::components::icons;
use crate::pwa;

#[component]
pub fn SiteHeader() -> impl IntoView {
    let state = use_app();
    let status = state.status;
    let install_available = state.install_available;

    view! {
        <header class="site-header">
            <div class="brand">
                <span class="brand-mark" aria-hidden="true">{icons::spectrum_logo()}</span>
                <div class="brand-text">
                    <h1>"Spectrum"</h1>
                    <p>"Live microphone FFT analyzer"</p>
                </div>
            </div>

            <div class="header-actions">
                {move || {
                    install_available.get().then(|| {
                        view! {
                            <button
                                type="button"
                                class="btn btn-ghost btn-install"
                                on:click=move |_| pwa::prompt_app_install()
                            >
                                {icons::install_icon()}
                                <span>"Install app"</span>
                            </button>
                        }
                        .into_any()
                    })
                }}
                <div
                    class=move || format!("status-chip {}", status_tone(status.get()))
                    role="status"
                    aria-live="polite"
                >
                    <span class="status-dot" aria-hidden="true"></span>
                    <span>{move || status.get().label()}</span>
                </div>
            </div>
        </header>
    }
}

fn status_tone(status: MicStatus) -> &'static str {
    match status {
        MicStatus::Idle => "is-idle",
        MicStatus::Requesting => "is-requesting",
        MicStatus::Running => "is-live",
        MicStatus::Paused => "is-paused",
    }
}
