# Spectrum Analyzer - Rust WASM PWA

Real-time audio spectrum analyzer: Leptos CSR + RustFFT + Canvas 2D + PWA.

## Build & Run

```bash
trunk serve --open    # dev server + open browser
trunk build           # production build to dist/
cargo check --target wasm32-unknown-unknown           # type-check only (fast), run it after code modification
cargo clippy --target wasm32-unknown-unknown          # linting, run it after code modification
```

**Prerequisites:** `wasm32-unknown-unknown` target must be installed:
```bash
rustup target add wasm32-unknown-unknown
```

**Trunk version:** Use `trunk 0.17.5`. Newer versions (0.19+) have `lightningcss`/`parcel_selectors` dependency conflicts.

## Architecture

- **Entry:** `src/main.rs` → mounts `App` component
- **Audio pipeline:** `AudioCapture` (ScriptProcessorNode, 2048 buffer) → shared `Rc<RefCell<Vec<f32>>>` → `FftProcessor` (Hann window + RustFFT) → normalized dB bins
- **Render loop:** `requestAnimationFrame` closure; zero DOM/Leptos updates inside the 60fps loop
- **Reactivity:** Leptos signals only for UI controls (FFT size, smoothing); audio/render data flows through shared buffers outside Leptos

## Key Files

| File | Role |
|------|------|
| `src/audio/fft.rs` | FFT processing, Hann windowing, dB normalization |
| `src/audio/capture.rs` | Web Audio API mic capture via ScriptProcessorNode |
| `src/graphics/render_loop.rs` | requestAnimationFrame closure pattern |
| `src/graphics/renderer.rs` | Canvas 2D spectrum drawing + smoothing |
| `src/components/analyzer_canvas.rs` | Wires audio→FFT→renderer; owns shared buffers |
| `Trunk.toml` | Asset config (PWA files declared here) |

## Gotchas

- `ScriptProcessorNode` is deprecated; future migration to AudioWorklet may be needed, but do NOT migrate it now.
- PWA assets (manifest.json, sw.js) must be declared in `Trunk.toml` `[[assets]]` sections
- Canvas resizes via `devicePixelRatio` for high-DPI displays
- Service worker caches hardcoded filenames (`spectrum-analyzer.js`, `_bg.wasm`) — update `public/sw.js` if output names change
