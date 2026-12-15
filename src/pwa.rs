use leptos::prelude::{Set, WriteSignal};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

// Browser PWA events are callback-shaped and have no convenient web-sys
// bindings. This small module owns the listener plumbing; all UI state still
// lives in Leptos signals and all visible controls are rendered by Rust.
#[wasm_bindgen(inline_js = r#"
let reloadOnControllerChange = false;

export function pwaRegister(onUpdateAvailable) {
  if (!("serviceWorker" in navigator)) return;

  navigator.serviceWorker.addEventListener("controllerchange", () => {
    if (!reloadOnControllerChange || window.__spectrumReloading) return;
    window.__spectrumReloading = true;
    window.location.reload();
  });

  navigator.serviceWorker
    .register("/sw.js", { scope: "/" })
    .then((registration) => {
      const notifyIfWaiting = () => {
        if (registration.waiting) onUpdateAvailable();
      };
      notifyIfWaiting();
      registration.addEventListener("updatefound", () => {
        const worker = registration.installing;
        if (!worker) return;
        worker.addEventListener("statechange", () => {
          if (worker.state === "installed" && navigator.serviceWorker.controller) {
            onUpdateAvailable();
          }
        });
      });
    })
    .catch((error) => {
      console.error("Service worker registration failed:", error);
    });
}

export async function pwaActivateUpdate() {
  try {
    const registration = await navigator.serviceWorker.getRegistration();
    if (registration && registration.waiting) {
      reloadOnControllerChange = true;
      registration.waiting.postMessage({ type: "SKIP_WAITING" });
    }
  } catch (error) {
    console.error("Could not activate the update:", error);
  }
}

export function pwaInitInstall(onAvailable, onUnavailable, onInstalled) {
  let deferredPrompt = null;

  window.addEventListener("beforeinstallprompt", (event) => {
    event.preventDefault();
    deferredPrompt = event;
    onAvailable();
  });

  window.addEventListener("appinstalled", () => {
    deferredPrompt = null;
    onInstalled();
  });

  window.__spectrumPromptInstall = () => {
    if (!deferredPrompt) return;
    const promptEvent = deferredPrompt;
    deferredPrompt = null;
    promptEvent.prompt();
    Promise.resolve(promptEvent.userChoice)
      .catch(() => {})
      .finally(() => onUnavailable());
  };
}

export function pwaPromptInstall() {
  if (window.__spectrumPromptInstall) window.__spectrumPromptInstall();
}
"#)]
extern "C" {
    #[wasm_bindgen(js_name = pwaRegister)]
    fn register_service_worker(on_update_available: &js_sys::Function);

    #[wasm_bindgen(js_name = pwaActivateUpdate)]
    fn activate_update();

    #[wasm_bindgen(js_name = pwaInitInstall)]
    fn init_install(
        on_available: &js_sys::Function,
        on_unavailable: &js_sys::Function,
        on_installed: &js_sys::Function,
    );

    #[wasm_bindgen(js_name = pwaPromptInstall)]
    fn prompt_install();
}

/// Owns JS closures registered with the browser for the lifetime of the app.
pub struct PwaRuntime {
    _on_available: Closure<dyn FnMut()>,
    _on_unavailable: Closure<dyn FnMut()>,
    _on_installed: Closure<dyn FnMut()>,
    _on_update: Closure<dyn FnMut()>,
}

pub fn init(
    set_install_available: WriteSignal<bool>,
    set_update_available: WriteSignal<bool>,
) -> PwaRuntime {
    let on_available = Closure::<dyn FnMut()>::new(move || set_install_available.set(true));
    let on_unavailable = Closure::<dyn FnMut()>::new(move || set_install_available.set(false));
    let on_installed = Closure::<dyn FnMut()>::new(move || set_install_available.set(false));
    let on_update = Closure::<dyn FnMut()>::new(move || set_update_available.set(true));

    init_install(
        on_available.as_ref().unchecked_ref(),
        on_unavailable.as_ref().unchecked_ref(),
        on_installed.as_ref().unchecked_ref(),
    );

    // Only the generated release build includes a service worker. Keeping it
    // off in debug builds stops `trunk serve` from caching development assets.
    #[cfg(not(debug_assertions))]
    register_service_worker(on_update.as_ref().unchecked_ref());

    PwaRuntime {
        _on_available: on_available,
        _on_unavailable: on_unavailable,
        _on_installed: on_installed,
        _on_update: on_update,
    }
}

pub fn prompt_app_install() {
    prompt_install();
}

pub fn reload_for_update() {
    activate_update();
}
