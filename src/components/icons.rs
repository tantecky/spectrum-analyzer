use leptos::prelude::*;

pub fn spectrum_logo() -> impl IntoView {
    view! {
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" aria-hidden="true">
            <path d="M3 13v-2"></path>
            <path d="M7.5 18V6"></path>
            <path d="M12 15V9"></path>
            <path d="M16.5 20V4"></path>
            <path d="M21 13v-2"></path>
        </svg>
    }
}

pub fn mic_icon() -> impl IntoView {
    view! {
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <rect x="9" y="2.5" width="6" height="11.5" rx="3"></rect>
            <path d="M5.5 11a6.5 6.5 0 0 0 13 0"></path>
            <path d="M12 17.5V21"></path>
            <path d="M8.5 21h7"></path>
        </svg>
    }
}

pub fn pause_icon() -> impl IntoView {
    view! {
        <svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
            <rect x="6" y="5" width="4" height="14" rx="1.2"></rect>
            <rect x="14" y="5" width="4" height="14" rx="1.2"></rect>
        </svg>
    }
}

pub fn play_icon() -> impl IntoView {
    view! {
        <svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
            <path d="M8 5.2v13.6a1 1 0 0 0 1.52.85l11-6.8a1 1 0 0 0 0-1.7l-11-6.8A1 1 0 0 0 8 5.2Z"></path>
        </svg>
    }
}

pub fn stop_icon() -> impl IntoView {
    view! {
        <svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
            <rect x="6" y="6" width="12" height="12" rx="2"></rect>
        </svg>
    }
}

pub fn install_icon() -> impl IntoView {
    view! {
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M12 3v12"></path>
            <path d="m7 10 5 5 5-5"></path>
            <path d="M5 21h14"></path>
        </svg>
    }
}

pub fn warning_icon() -> impl IntoView {
    view! {
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M10.3 3.9 2.4 17.5a2 2 0 0 0 1.7 3h15.8a2 2 0 0 0 1.7-3L13.7 3.9a2 2 0 0 0-3.4 0Z"></path>
            <path d="M12 9v4.5"></path>
            <path d="M12 17h.01"></path>
        </svg>
    }
}

pub fn shield_icon() -> impl IntoView {
    view! {
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M12 3 5 6v5c0 4.4 2.9 7.8 7 10 4.1-2.2 7-5.6 7-10V6l-7-3Z"></path>
            <path d="m9.2 12 2 2 3.6-4"></path>
        </svg>
    }
}

pub fn refresh_icon() -> impl IntoView {
    view! {
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M20 11a8 8 0 0 0-14.9-3.6L4 9"></path>
            <path d="M4 4v5h5"></path>
            <path d="M4 13a8 8 0 0 0 14.9 3.6L20 15"></path>
            <path d="M20 20v-5h-5"></path>
        </svg>
    }
}

pub fn waves_icon() -> impl IntoView {
    view! {
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" aria-hidden="true">
            <path d="M3 12h2"></path>
            <path d="M7 8v8"></path>
            <path d="M11 5v14"></path>
            <path d="M15 9v6"></path>
            <path d="M19 7v10"></path>
            <path d="M21.5 12H23"></path>
        </svg>
    }
}
