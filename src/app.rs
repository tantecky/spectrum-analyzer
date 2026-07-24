use leptos::prelude::*;

use crate::components::analyzer_canvas::AnalyzerCanvas;
use crate::components::pwa_banner::PwaBanner;

#[component]
pub fn App() -> impl IntoView {
    Effect::new(|_| {
        if let Some(window) = web_sys::window() {
            let navigator = window.navigator();
            let sw_container = navigator.service_worker();
            let _ = sw_container.register("/sw.js");
        }
    });

    view! {
        <PwaBanner />
        <main style="padding: 1rem;">
            <h1>"Audio Spectrum Analyzer"</h1>
            <AnalyzerCanvas />
        </main>
    }
}
