use leptos::prelude::*;

use crate::app::use_app;
use crate::components::icons;
use crate::pwa;

#[component]
pub fn SiteFooter() -> impl IntoView {
    view! {
        <footer class="site-footer">
            <p class="privacy-note">
                <span class="privacy-icon" aria-hidden="true">{icons::shield_icon()}</span>
                <span>"Audio stays on this device. Nothing is uploaded or recorded."</span>
            </p>
            <p class="footer-meta">"Leptos · RustFFT · WebAssembly · Works offline"</p>
        </footer>
    }
}

#[component]
pub fn UpdateBanner() -> impl IntoView {
    let state = use_app();
    let update_available = state.update_available;

    view! {
        {move || {
            update_available.get().then(|| {
                view! {
                    <div class="update-banner" role="status" aria-live="polite">
                        <span class="update-dot" aria-hidden="true"></span>
                        <span class="update-text">"A new version of Spectrum is ready."</span>
                        <button
                            type="button"
                            class="btn btn-primary btn-sm"
                            on:click=move |_| pwa::reload_for_update()
                        >
                            {icons::refresh_icon()}
                            <span>"Reload to update"</span>
                        </button>
                    </div>
                }
                .into_any()
            })
        }}
    }
}
