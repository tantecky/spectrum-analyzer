use leptos::prelude::*;

#[component]
pub fn PwaBanner() -> impl IntoView {
    view! {
        <div style="padding: 0.5rem; background: #1e1e1e; border-bottom: 1px solid #333; text-align: center; font-size: 0.875rem;">
            "Install this app for offline use"
        </div>
    }
}
