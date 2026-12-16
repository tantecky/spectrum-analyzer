# AGENTS.md

Real-time microphone spectrum analyzer: Leptos 0.8 CSR + Rust/RustFFT WASM + Canvas 2D + offline PWA.
No backend. `README.md` has the fuller architecture and deployment notes.

## Commands

- Fresh shells here do not have `~/.cargo/bin` on `PATH`. Run `. "$HOME/.cargo/env"` before direct
  `cargo`/`trunk` calls. `scripts/build-release.sh` sources it automatically if needed.
- Prerequisites: `wasm32-unknown-unknown` target, Trunk 0.22.2, `python3` (standard library only).
- Dev server: `trunk serve --open` (debug build; service worker registration is disabled).
- One test: `cargo test <substring>` (for example `cargo test amplitude_calibration`).
- Verification gate: `cargo fmt --check && cargo test && cargo clippy --target wasm32-unknown-unknown -- -D warnings && ./scripts/build-release.sh`.
- PWA testing: use `./scripts/build-release.sh`, then serve `dist/` (for example
  `python3 -m http.server 8080 --directory dist`) and open `http://localhost:8080`. `trunk build --release`
  alone does not produce `dist/sw.js`. Microphone and service workers need localhost or HTTPS.
- Icons are committed. Only run `python3 scripts/generate_icons.py` when changing the icon; it needs
  Pillow.

## What Runs Where

- `cargo test` is native and only compiles `src/dsp/` and `src/render/scale.rs` (plus `#[cfg(test)]`
  modules). `app.rs`, `audio/`, `components/`, `pwa.rs` and `storage.rs` are gated to `wasm32` in
  `src/main.rs`, and `render/renderer.rs` is gated in `src/render/mod.rs`, so native tests never
  exercise them. Check those with wasm clippy, the release build and a browser.
- `src/dsp/engine.rs` owns analysis state. The AudioWorklet callback only calls `push_samples`; the
  `requestAnimationFrame` loop calls `update(dt, columns)` then renders. Never add DOM or Leptos
  signal updates to that loop. The 200 ms interval calling `AppState::poll()` is the only readout /
  disconnect path.
- Change live settings through `AppState::update_settings` (in `src/app.rs`), which updates both the
  Leptos signal and `SpectrumEngine`. Calling only `set_settings` desynchronizes UI and analysis.
- `SpectrumRenderer` caches grid/axes on an offscreen canvas; the per-frame path blits that layer and
  draws in CSS pixels under a DPR transform. DPR is capped at 2 (`MAX_DPR`) and columns at 8192.

## Analysis Invariants

- The ring buffer capacity is fixed at 8192 (`MAX_FFT_SIZE`) and matches the largest selectable FFT.
  Worklet blocks are 1024 samples. Do not start an FFT before a full window is buffered: zero-padding
  creates broadband startup transients.
- Peak hold ignores its first 8 FFT frames after capture reset and FFT-size changes
  (`PEAK_WARMUP_FRAMES` in `engine.rs`). Do not remove this; it prevents startup and window-switch
  clicks from being latched for seconds.
- FFT-size changes reset smoothing and peaks. Axis log/linear switches also reset both envelopes
  because column indices represent different frequencies on the other axis (otherwise peak ghosts
  appear). Tests in `src/dsp/engine.rs` cover both.
- Log-axis resampling takes the maximum over each column's FFT-bin span, not the nearest bin.
  FFT calibration normalizes by the periodic Hann window sum so a full-scale on-bin sine reads
  ~0 dBFS; peak search ignores DC and frequencies below 20 Hz.
- Analysis bounds stay `DB_MIN`/`DB_MAX` (`-100` to `0 dBFS`), while the displayed Y axis uses
  `DISPLAY_DB_MIN`/`DISPLAY_DB_MAX` (`-100` to `-20 dBFS`, in `src/dsp/settings.rs`).
- The optional high-pass filter (`src/dsp/filter.rs`, 12/24 dB/oct Butterworth biquads) runs in the
  time domain before the sample ring. Changing any filter setting clears display, smoothing, peak
  and peak warm-up.
- Settings persist under `spectrum-analyzer.settings.v1` via `src/storage.rs`; unknown or invalid
  fields fall back to defaults. Load, save and reset go through `AnalysisSettings` encoding and
  `AppState::update_settings` / `reset_settings`.
- Audio context creation/resume happens synchronously in `AppState::start` (`create_context`), before
  `AudioSession::start` awaits permission (`getUserMedia` must stay behind an explicit click).
  Stale async starts are rejected by the `generation` counter and shut down.
- The worklet must output silence (it is still connected to `destination` to keep the graph pulling
  input), otherwise the microphone is echoed to speakers.
- The rAF closure lives in a self-referential `callback_holder` cycle. Cleanup must set `active=false`,
  cancel the frame, set the holder to `None`, disconnect the `ResizeObserver`, remove the resize
  listener and clear the interval (`setup_analyzer` in `components/analyzer_panel.rs`).

## Leptos Quirks

- `AppState` contains `Rc`/`RefCell` and is not `Send`; it is provided via `SendWrapper<AppState>`
  (`AppCtx` / `use_app()`). `on_cleanup` requires a `Send + Sync` closure, so cleanup callbacks are
  wrapped in `SendWrapper` and consumed with `.take()`; follow that pattern.
- `AppState::new()` initializes PWA listeners through inline JS in `src/pwa.rs`; the returned
  runtime must stay alive for the app's lifetime (stored in `AppState`).

## PWA And Assets

- Trunk 0.22 ignores the old `[[assets]]` config format. Static files are copied from `public/` by
  `<link data-trunk rel="copy-file" href="public/...">` entries in `index.html`. Omit
  `data-target-path` to copy into the `dist/` root; it names a directory, not an output filename.
- `dist/sw.js` is generated by `scripts/generate_sw.py` from `scripts/sw.template.js`. It walks
  `dist/` to build the versioned precache list, so new dist files need no manual list update. Never
  hand-edit `dist/sw.js` or hardcode Trunk's hashed filenames elsewhere.
- Service worker registration is compiled only with `#[cfg(not(debug_assertions))]`. Use debug
  `trunk serve` for iterative work; use `scripts/build-release.sh` plus a static server to test the
  worker, offline launch and update banner.
- URLs are root-scoped by design (`/`, `/sw.js`, `/audio-capture-worklet.js`, manifest scope and
  `start_url`). Deploying under a subpath requires changing all of them; do not assume relative paths.
- The update flow depends on a waiting worker triggering the banner, `SKIP_WAITING`, and a guarded
  reload on `controllerchange` (`reloadOnControllerChange`; first install must not reload). Fetches
  are cache-first with `/index.html` as the navigation fallback.
- CI (`.github/workflows/ci.yml`) runs fmt, tests, wasm clippy and `scripts/build-release.sh` on
  pushes and pull requests. Keep it aligned with the verification gate above.

## UI Notes

- The site header (including the Install button) is hidden on narrow viewports and touch landscape
  phones; desktop keeps it. Installation on iOS uses Safari's Share → Add to Home Screen because
  `beforeinstallprompt` is Chromium-only.
- The peak-frequency readout uses a fixed-width, left-aligned number so the `Hz` unit does not move.
- The footer links to the GitHub repository and shows the app version from `Cargo.toml`
  (`CARGO_PKG_VERSION`); `docs/screenshot.png` is embedded in `README.md`.

<!-- BEGIN BEADS INTEGRATION v:1 profile:full hash:bacef91e -->
## Issue Tracking with bd (beads)

**IMPORTANT**: This project uses **bd (beads)** for ALL issue tracking. Do NOT use markdown TODOs, task lists, or other tracking methods.

### Why bd?

- Dependency-aware: Track blockers and relationships between issues
- Git-friendly: Dolt-powered version control with native sync
- Agent-optimized: JSON output, ready work detection, discovered-from links
- Prevents duplicate tracking systems and confusion

### Quick Start

**Check for ready work:**

```bash
bd ready --json
```

**Create new issues:**

```bash
bd create "Issue title" --description="Detailed context" -t bug|feature|task -p 0-4 --json
bd create "Issue title" --description="What this issue is about" -p 1 --deps discovered-from:bd-123 --json
```

**Claim and update:**

```bash
bd update <id> --claim --json
bd update bd-42 --priority 1 --json
```

**Complete work:**

```bash
bd close bd-42 --reason "Completed" --json
```

### Issue Types

- `bug` - Something broken
- `feature` - New functionality
- `task` - Work item (tests, docs, refactoring)
- `epic` - Large feature with subtasks
- `chore` - Maintenance (dependencies, tooling)

### Priorities

- `0` - Critical (security, data loss, broken builds)
- `1` - High (major features, important bugs)
- `2` - Medium (default, nice-to-have)
- `3` - Low (polish, optimization)
- `4` - Backlog (future ideas)

### Workflow for AI Agents

1. **Check ready work**: `bd ready` shows unblocked issues
2. **Claim your task atomically**: `bd update <id> --claim`
3. **Work on it**: Implement, test, document
4. **Discover new work?** Create linked issue:
   - `bd create "Found bug" --description="Details about what was found" -p 1 --deps discovered-from:<parent-id>`
5. **Complete**: `bd close <id> --reason "Done"`

### Quality
- Use `--acceptance` and `--design` fields when creating issues
- Use `--validate` to check description completeness

### Lifecycle
- `bd defer <id>` / `bd supersede <id>` for issue management
- `bd stale` / `bd orphans` / `bd lint` for hygiene
- `bd human <id>` to flag for human decisions
- `bd formula list` / `bd mol pour <name>` for structured workflows

### Sync

bd stores issue history in Dolt:

- Each write auto-commits to Dolt history
- Use `bd dolt push`/`bd dolt pull` for remote sync
- Do not treat `.beads/issues.jsonl` as the sync protocol

**Architecture in one line:** issues live in a local Dolt DB; sync uses `refs/dolt/data` on your git remote; `.beads/issues.jsonl` is a passive export. See https://github.com/gastownhall/beads/blob/main/docs/core-concepts/sync-concepts.md for details and anti-patterns.

### Important Rules

- ✅ Use bd for ALL task tracking
- ✅ Always use `--json` flag for programmatic use
- ✅ Link discovered work with `discovered-from` dependencies
- ✅ Check `bd ready` before asking "what should I work on?"
- ❌ Do NOT create markdown TODO lists
- ❌ Do NOT use external issue trackers
- ❌ Do NOT duplicate tracking systems

For more details, see README.md and https://github.com/gastownhall/beads/blob/main/docs/getting-started/quickstart.md.

## Agent Context Profiles

The managed Beads block is task-tracking guidance, not permission to override repository, user, or orchestrator instructions.

- **Conservative (default)**: Use `bd` for task tracking. Do not run git commits, git pushes, or Dolt remote sync unless explicitly asked. At handoff, report changed files, validation, and suggested next commands.
- **Minimal**: Keep tool instruction files as pointers to `bd prime`; use the same conservative git policy unless active instructions say otherwise.
- **Team-maintainer**: Only when the repository explicitly opts in, agents may close beads, run quality gates, commit, and push as part of session close. A current "do not commit" or "do not push" instruction still wins.

## Session Completion

This protocol applies when ending a Beads implementation workflow. It is subordinate to explicit user, repository, and orchestrator instructions.

1. **File issues for remaining work** - Create beads for anything that needs follow-up
2. **Run quality gates** (if code changed) - Tests, linters, builds
3. **Update issue status** - Close finished work, update in-progress items
4. **Handle git/sync by active profile**:
   ```bash
   # Conservative/minimal/default: report status and proposed commands; wait for approval.
   git status

   # Team-maintainer opt-in only, unless current instructions forbid it:
   git pull --rebase
   bd dolt push
   git push
   git status
   ```
5. **Hand off** - Summarize changes, validation, issue status, and any blocked sync/commit/push step

**Critical rules:**
- Explicit user or orchestrator instructions override this Beads block.
- Do not commit or push without clear authority from the active profile or the current user request.
- If a required sync or push is blocked, stop and report the exact command and error.

<!-- END BEADS INTEGRATION -->
