# Implementation Plan: Real-Time Audio Spectrum Analyzer (Leptos + RustFFT + Canvas + PWA)

## Overview & Architecture Goals
Build a high-performance, offline-first Progressive Web App (PWA) in Rust using Leptos for UI and HTML5 Canvas for real-time visualization.

### Core Architectural Decisions
1. **Audio Engine (Path B):** Capture raw audio using `web_sys` (`MediaStreamAudioSourceNode` + `AudioWorkletNode` or `ScriptProcessorNode`), route raw time-domain PCM samples into Rust memory, apply windowing (Hann), and compute frequency magnitudes using `RustFFT`.
2. **Rendering Engine:** Render directly to an `<HtmlCanvasElement>` via `CanvasRenderingContext2d` inside a `requestAnimationFrame` loop.
3. **Reactivity Isolation:** **Zero DOM or Leptos Signal updates inside the 60 FPS loop.** Leptos handles application state, controls, layout, and PWA integration. Audio data is transferred to the renderer using shared Rust buffers (`Arc<Mutex<Vec<f32>>>` or `Rc<RefCell<Vec<f32>>>`).
4. **PWA & Tooling:** Use `Trunk` for WASM bundling, asset copying, and hosting the service worker.

---

## Workspace Directory Structure

Create the project with the following file layout:

```text
my-spectrum-analyzer/
├── Cargo.toml
├── Trunk.toml
├── index.html
├── public/
│   ├── manifest.json
│   ├── sw.js
│   ├── icon-192.png
│   └── icon-512.png
└── src/
    ├── main.rs
    ├── app.rs
    ├── audio/
    │   ├── mod.rs
    │   ├── capture.rs       # MediaStream & Web Audio Context setup
    │   └── fft.rs           # Windowing, RustFFT, and dB conversion
    ├── graphics/
    │   ├── mod.rs
    │   ├── renderer.rs      # Canvas 2D drawing logic
    │   └── render_loop.rs  # requestAnimationFrame orchestration
    └── components/
        ├── mod.rs
        ├── analyzer_canvas.rs  # Holds <canvas>, mounts rendering loop
        ├── controls.rs         # Gain, FFT size, smoothing UI
        └── pwa_banner.rs       # SW registration & install status
```

---

## Step-by-Step Implementation Instructions

### Step 1: Project Setup & Configuration

#### `Cargo.toml`
```toml
[package]
name = "spectrum-analyzer"
version = "0.1.0"
edition = "2021"

[dependencies]
leptos = { version = "0.7", features = ["csr"] }
rustfft = "6.2"
wasm-bindgen = "0.2"
wasm-bindgen-futures = "0.4"
console_error_panic_hook = "0.1"

[dependencies.web-sys]
version = "0.3"
features = [
  "AudioContext",
  "AudioContextOptions",
  "AudioNode",
  "AudioProcessingEvent",
  "CanvasRenderingContext2d",
  "Document",
  "Element",
  "HtmlCanvasElement",
  "MediaDevices",
  "MediaStream",
  "MediaStreamAudioSourceNode",
  "MediaStreamConstraints",
  "Navigator",
  "ScriptProcessorNode",
  "ServiceWorker",
  "ServiceWorkerContainer",
  "ServiceWorkerRegistration",
  "Window",
]
```

#### `Trunk.toml`
```toml
[build]
target = "index.html"
dist = "dist"

[[assets]]
file = "public/manifest.json"

[[assets]]
file = "public/sw.js"

[[assets]]
file = "public/icon-192.png"

[[assets]]
file = "public/icon-512.png"
```

#### `index.html`
```html
<!DOCTYPE html>
<html lang="en">
  <head>
    <meta charset="utf-8"/>
    <meta name="viewport" content="width=device-width, initial-scale=1.0"/>
    <title>Rust FFT Spectrum Analyzer</title>
    <link rel="manifest" href="manifest.json"/>
    <meta name="theme-color" content="#121212"/>
    <style>
      body { margin: 0; background-color: #121212; color: #fff; font-family: system-ui, sans-serif; }
      canvas { display: block; width: 100%; height: 100%; }
    </style>
  </head>
  <body></body>
</html>
```

---

### Step 2: Implement FFT & Signal Processing (`src/audio/fft.rs`)

Create a struct `FftProcessor` that manages the `RustFFT` planner and window functions.

**Requirements:**
1. Maintain an internal input buffer, Hann window lookup table, and FFT output buffers.
2. Provide a method `process_time_domain_samples(&mut self, samples: &[f32], output_mags: &mut [f32])`.
3. Apply a Hann window: W[n] = 0.5 * (1 - cos(2*pi*n / (N - 1))).
4. Convert complex outputs to magnitude and normalize to decibels (or normalized [0.0, 1.0] scale for drawing).

```rust
use rustfft::{FftPlanner, num_complex::Complex};
use std::sync::Arc;

pub struct FftProcessor {
    pub fft_size: usize,
    planner_fft: Arc<dyn rustfft::Fft<f32>>,
    hann_window: Vec<f32>,
    complex_buffer: Vec<Complex<f32>>,
    scratch_buffer: Vec<Complex<f32>>,
}

impl FftProcessor {
    pub fn new(fft_size: usize) -> Self {
        let mut planner = FftPlanner::new();
        let planner_fft = planner.plan_fft_forward(fft_size);
        let hann_window = (0..fft_size)
            .map(|n| 0.5 * (1.0 - (2.0 * std::f32::consts::PI * n as f32 / (fft_size - 1) as f32).cos()))
            .collect();

        Self {
            fft_size,
            planner_fft,
            hann_window,
            complex_buffer: vec![Complex::zero(); fft_size],
            scratch_buffer: vec![Complex::zero(); fft_size],
        }
    }

    pub fn process(&mut self, input: &[f32], output_bins: &mut [f32]) {
        let len = input.len().min(self.fft_size);
        for i in 0..len {
            self.complex_buffer[i] = Complex::new(input[i] * self.hann_window[i], 0.0);
        }

        self.planner_fft.process_with_scratch(&mut self.complex_buffer, &mut self.scratch_buffer);

        // Convert positive frequencies (first half of buffer) to magnitude
        let num_bins = output_bins.len().min(self.fft_size / 2);
        for i in 0..num_bins {
            let mag = self.complex_buffer[i].norm();
            // Convert to approximate decibels / normalized scale
            let db = 20.0 * (mag / (self.fft_size as f32)).max(1e-5).log10();
            output_bins[i] = ((db + 80.0) / 80.0).clamp(0.0, 1.0); // Normalize -80dB..0dB to 0.0..1.0
        }
    }
}
```

---

### Step 3: Audio Capture Setup (`src/audio/capture.rs`)

Write `AudioCapture` using `web_sys`.

**Requirements:**
1. Request microphone via `navigator.media_devices().get_user_media_with_constraints()`.
2. Connect stream to `AudioContext`.
3. Create a `ScriptProcessorNode` (or `AudioWorklet`) with a buffer size (e.g., 2048 samples).
4. Inside the `onaudioprocess` callback, extract input buffer `get_channel_data(0)` and copy time-domain PCM samples into a shared thread-safe thread ring-buffer (`Rc<RefCell<Vec<f32>>>` or `Arc<Mutex<Vec<f32>>>`).

---

### Step 4: Canvas Renderer & Render Loop (`src/graphics/`)

#### `renderer.rs`
Create `SpectrumRenderer` to draw frequency bins to `CanvasRenderingContext2d`.

**Requirements:**
1. Draw background grid/gradient.
2. Draw frequency bars or a continuous smoothed line path (`context.line_to(...)`).
3. Apply exponential smoothing to frequency levels across frames to prevent flicker.
4. Support resizing based on high-DPI displays (`devicePixelRatio`).

#### `render_loop.rs`
Set up `requestAnimationFrame` recursion using `wasm_bindgen::closure::Closure`.

```rust
use std::rc::Rc;
use std::cell::RefCell;
use wasm_bindgen::prelude::*;

pub fn start_render_loop<F>(mut render_fn: F)
where
    F: FnMut() + 'static,
{
    let f = Rc::new(RefCell::new(None));
    let g = f.clone();

    *g.borrow_mut() = Some(Closure::new(move || {
        render_fn();
        web_sys::window()
            .unwrap()
            .request_animation_frame(f.borrow().as_ref().unwrap().as_ref().unchecked_ref())
            .unwrap();
    }));

    web_sys::window()
        .unwrap()
        .request_animation_frame(g.borrow().as_ref().unwrap().as_ref().unchecked_ref())
        .unwrap();
}
```

---

### Step 5: Leptos UI Layer (`src/components/`)

#### `analyzer_canvas.rs`
Mount the canvas element, acquire context, and kick off audio and rendering engines.

```rust
use leptos::prelude::*;
use web_sys::HtmlCanvasElement;

#[component]
pub fn AnalyzerCanvas() -> impl IntoView {
    let canvas_ref = NodeRef::<leptos::html::Canvas>::new();

    Effect::new(move |_| {
        if let Some(canvas) = canvas_ref.get() {
            // 1. Setup canvas context
            // 2. Instantiate FftProcessor and AudioCapture
            // 3. Pass shared buffer into start_render_loop
        }
    });

    view! {
        <div style="width: 100%; height: 70vh; position: relative;">
            <canvas node_ref=canvas_ref></canvas>
        </div>
    }
}
```

#### `controls.rs`
Provide controls for FFT Size (512, 1024, 2048, 4096), Smoothing factor, and Peak Gain. Communicate updates to the processor via Leptos signals.

---

### Step 6: PWA Implementation (`public/` & `src/components/pwa_banner.rs`)

#### `public/manifest.json`
```json
{
  "name": "Rust Spectrum Analyzer",
  "short_name": "Spectrum",
  "start_url": "/",
  "display": "standalone",
  "background_color": "#121212",
  "theme_color": "#121212",
  "icons": [
    { "src": "icon-192.png", "sizes": "192x192", "type": "image/png" },
    { "src": "icon-512.png", "sizes": "512x512", "type": "image/png" }
  ]
}
```

#### `public/sw.js`
Basic offline cache service worker:
```javascript
const CACHE_NAME = 'spectrum-v1';
const ASSETS = ['/', '/index.html', '/spectrum-analyzer.js', '/spectrum-analyzer_bg.wasm', '/manifest.json'];

self.addEventListener('install', (e) => {
  e.waitUntil(caches.open(CACHE_NAME).then((cache) => cache.addAll(ASSETS)));
});

self.addEventListener('fetch', (e) => {
  e.respondWith(caches.match(e.request).then((res) => res || fetch(e.request)));
});
```

#### Service Worker Registration in `src/app.rs`:
```rust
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
        <main style="padding: 1rem;">
            <h1>"Audio Spectrum Analyzer"</h1>
            <crate::components::analyzer_canvas::AnalyzerCanvas />
        </main>
    }
}
```

---

## Verification & Testing Plan

1. **Local Build & Test:**
   ```bash
   trunk serve --open
   ```
   * Ensure browser prompts for microphone permissions.
   * Verify audio input produces dynamic spectrum bars.
2. **Performance Audit:**
   * Open Chrome DevTools -> Performance tab. Verify rendering runs consistently at 60 FPS without DOM garbage collection spikes.
3. **PWA Audit:**
   * Open Lighthouse -> Run PWA audit to verify manifest detection, service worker registration, and offline capability.
