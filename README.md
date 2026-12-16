# Spectrum — Real-time Microphone Spectrum Analyzer

A private, offline-capable spectrum analyzer that runs entirely in the browser. It captures
microphone audio with an AudioWorklet, computes the spectrum with RustFFT in a Rust/WebAssembly
core, and draws a smooth live plot on a Canvas 2D surface. The interface is built with Leptos, and
a generated service worker makes the app installable and fully usable offline.

Audio never leaves the device. There is no backend, no analytics and no recording.

[Source code on GitHub](https://github.com/tantecky/spectrum-analyzer)

![Spectrum analyzer showing a live microphone spectrum](docs/screenshot.png)

## Features

- Live microphone spectrum with logarithmic (20 Hz–20 kHz) or linear (0–Nyquist) frequency axis,
  switchable between line and bin views.
- Amplitude-calibrated dBFS scale with a -100 to -20 dBFS display range, Hann windowing and
  single-sided FFT bins.
- Switchable time-domain high-pass filter with adjustable cutoff (10–1000 Hz) and 12/24 dB/oct
  Butterworth slope.
- Selectable FFT size (1024, 2048, 4096, 8192 samples) with live switching — capture does not restart.
- Release smoothing with time-based coefficients, so the response is the same at 60 Hz and 120 Hz.
- Peak-hold trace with fixed dB/second decay and a guarded warm-up after capture start or FFT changes.
- Peak-frequency readout refined by parabolic interpolation, plus peak level and actual sample rate.
- Explicit microphone permission flow, pause/resume/stop, and specific messages for denied
  permission, missing device, busy device, insecure context and unexpected disconnects.
- Analyzer settings persist in local storage across reloads, with a Reset settings button to
  restore defaults.
- Responsive, high-DPI canvas; installable PWA with offline launch and an in-app update prompt.
- Works in current Chromium-based browsers and Firefox (tested in Brave 159 and Firefox 162).

## Quick start

Prerequisites: Rust (stable), the `wasm32-unknown-unknown` target, and Trunk 0.22.2 (prebuilt binary
recommended).

```bash
rustup target add wasm32-unknown-unknown

# Development server with hot reload. Service worker registration is disabled in debug builds.
trunk serve --open
```

Open the printed URL (usually <http://127.0.0.1:8080>). `localhost` and `127.0.0.1` count as secure
contexts, so the microphone and AudioWorklet work there. Deployments need HTTPS.

```bash
# Unit tests for DSP and axis geometry
cargo test

# Lint the wasm target (fails on warnings)
cargo clippy --target wasm32-unknown-unknown -- -D warnings

# Production PWA build into dist/ (runs Trunk, then generates dist/sw.js)
./scripts/build-release.sh

# Serve the production build locally to test the service worker / offline mode
python3 -m http.server 8080 --directory dist
```

The release script needs Python 3 (standard library only). `scripts/generate_icons.py` is only
needed when changing the app icon and additionally requires Pillow.

## How it works

```
microphone
   │  getUserMedia (raw-ish constraints where supported)
   ▼
AudioWorklet (public/audio-capture-worklet.js)
   │  Float32Array blocks of 1024 mono samples, transferred to the main thread
   │  worklet output is silent, so audio is never echoed to the speakers
   ▼
SpectrumEngine (src/dsp/)
   │  fixed 8192-sample ring buffer (src/dsp/ring.rs)
   │  waits for a full FFT window, periodic Hann window, RustFFT (src/dsp/fft.rs)
   │  single-sided dBFS bins, peak search with parabolic refinement
   │  log/linear resampling to one value per device pixel column
   │  attack/release smoothing and peak-hold envelopes (src/dsp/smoother.rs)
   ▼
SpectrumRenderer (src/render/renderer.rs)
   │  requestAnimationFrame loop in src/components/analyzer_panel.rs
   │  cached background/grid layer + per-frame curve, fill and peak trace
   ▼
<canvas> + throttled readout (5 Hz)
```

### Separation of concerns

- **DSP is pure Rust and browser-free** (`src/dsp/`). `cargo test` runs natively without a browser and
  covers calibration, windowing, peak interpolation, frequency mapping, ring buffering, smoothing,
  frame-rate independence and axis geometry.
- **Leptos owns UI state only** (`src/app.rs`, `src/components/`). Signals hold microphone status,
  settings, readouts and PWA prompts. The 60 fps loop never updates signals or the DOM.
- **Audio and PWA browser glue are small and isolated**: the AudioWorklet processor, the inline
  service-worker/install-prompt plumbing in `src/pwa.rs`, and the generated service worker.
- **Live settings** mutate both a Leptos signal and a plain copy inside `SpectrumEngine`. Changing a
  setting never restarts capture. FFT-size changes reset the display and use a short warm-up so
  window-switch clicks are not latched by peak-hold. Axis changes reset envelopes because each
  column represents a different frequency on the new axis.

### Audio details

- Capture uses 1024-sample blocks (about 21 ms at 48 kHz). The ring holds 8192 samples so the
  largest FFT can be served from the same buffer.
- FFT output is calibrated so a full-scale sine on a bin reads about 0 dBFS:
  `20·log10(2·|X[k]| / Σw[n])`, with DC and Nyquist handled single-sided.
- A full window must be buffered before the first FFT. Zero-padding a partial window creates a
  broadband startup transient that peak-hold would otherwise keep visible for seconds.
- Smoothing is exponential in dB with separate attack and release time constants derived from the
  elapsed frame time (`dt` clamped on return from a background tab).
- Log-axis columns take the maximum over their FFT-bin span (so narrow peaks cannot fall between
  columns) and interpolate at bin boundaries where several columns share one bin.
- The microphone is requested with `echoCancellation`, `noiseSuppression` and `autoGainControl`
  set to `false` as non-failing constraints. Some devices/browsers may still apply processing.
- Stop releases tracks, disconnects nodes, closes the AudioContext and clears the analysis buffers.
  Unplugging the microphone triggers a disconnect state via the track's `ended` event.

### PWA details

- `public/manifest.webmanifest` uses root-scoped URLs, standalone display, and 192/512/maskable
  icons. `scripts/generate_icons.py` renders the icons from a single design.
- Service worker registration is compiled in only for release builds (`#[cfg(not(debug_assertions))]`),
  so `trunk serve` cannot serve stale development files.
- `scripts/build-release.sh` runs `trunk build --release`, then `scripts/generate_sw.py`. The latter
  hashes every file in `dist/` to produce a cache version and embeds the actual (hashed) asset names
  into `dist/sw.js` from `scripts/sw.template.js`. Nothing needs updating by hand when Trunk changes
  output filenames.
- The worker precaches the complete shell, including the AudioWorklet, before activating. Fetches
  are cache-first with a cached `index.html` fallback for navigations; old `spectrum-shell-*` caches
  are deleted on activation.
- When a new worker is installed while an old one controls the page, the app shows a
  “Reload to update” banner. Clicking it activates the waiting worker, and the page reloads once on
  `controllerchange`.
- Chromium shows an “Install app” button when `beforeinstallprompt` fires. iOS uses Share → Add to
  Home Screen instead; the installed app still works offline.

## Project layout

```text
index.html                       page shell and Trunk asset directives
style.css                        responsive dark UI
Trunk.toml                       Trunk build configuration
public/
  audio-capture-worklet.js       PCM capture worklet (silent output)
  manifest.webmanifest           PWA manifest
  icon-192.png, icon-512.png     standard icons
  icon-maskable-512.png          maskable icon
  apple-touch-icon.png           iOS home-screen icon
docs/
  screenshot.png                 README app screenshot
scripts/
  build-release.sh               production build + service worker generation
  generate_sw.py                 builds dist/sw.js from the real dist/ contents
  sw.template.js                 service worker logic and cache strategy
  generate_icons.py              icon renderer (Pillow)
src/
  main.rs                        WASM entry point
  app.rs                         AppState, capture lifecycle, settings, readout polling
  pwa.rs                         service worker / install prompt bridge and signals
  dsp/                           pure Rust DSP and geometry-independent analysis
    settings.rs, ring.rs, fft.rs, smoother.rs, engine.rs
  audio/capture.rs               AudioContext, getUserMedia, worklet bridge, cleanup
  render/
    scale.rs                     plot geometry and axis helpers (unit-tested natively)
    renderer.rs                  Canvas 2D static layer + per-frame spectrum drawing
  components/
    header.rs, analyzer_panel.rs, controls.rs, footer.rs, icons.rs
```

## Deployment

The app is designed to be served from the **root of a domain** over HTTPS. Upload the contents of
`dist/` after running `./scripts/build-release.sh`. All app, manifest, worklet and service-worker
URLs are root-relative (`/...`).

Recommended cache headers:

| Path | Header |
| --- | --- |
| `/sw.js`, `/index.html`, `/manifest.webmanifest` | `Cache-Control: no-cache` |
| Hashed JS/WASM/CSS and stable icons/worklet | `Cache-Control: public, max-age=31536000, immutable` is fine for hashed files; use a short cache for stable files, which are refreshed by the service worker's versioned precache |

The service worker uses a versioned cache generated from the build contents, so a normal deploy plus
a page reload (or the in-app update prompt) rolls clients forward. Microphone access requires a
secure context; `localhost` is the only HTTP exception in modern browsers.

## Testing notes

The release build was exercised in a real Chromium browser (via Playwright) with a deterministic
1 kHz fake microphone WAV and in Firefox (via geckodriver):

- 1 kHz tone reads ≈ 1.000 kHz and a stable dBFS level; canvas contains the expected bright curve.
- FFT 1024/4096/8192, linear/log toggle, smoothing, peak-hold toggle, pause/resume and restart all
  work without restarting capture; no console or page errors.
- Permission denial, missing device, busy device, unexpected error and a pending prompt (Cancel)
  all produce the intended overlay and return to a usable state.
- Service worker installs and caches the complete shell (12 precached URLs, including `/`); after
  going offline the app reloads from cache, loads the AudioWorklet from cache and still analyzes the
  microphone.
- A simulated second deployment triggers the update banner, activates the waiting worker, reloads
  once and removes the old cache.
- Mobile viewport (390×844, DPR 3, canvas backing store capped at DPR 2) has no horizontal overflow.
- Frame cadence while analyzing was a steady 16.67 ms average in headless Chromium.

## License

Apache License 2.0. See [LICENSE](LICENSE).
