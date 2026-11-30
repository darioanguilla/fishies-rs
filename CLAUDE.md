# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## What this is

A Rust port of `fishies`, a Perl variant of Asciiquarium that draws on the terminal's own (transparent) background. Rust library + binary + WebAssembly web crate (`web/`), edition 2024. Terminal version uses crossterm (no curses), targets Windows, Linux, macOS and Linux RISC-V. Web version compiles to `wasm32-unknown-unknown` and runs in browsers.

## Commands

CI runs these exact checks, so run them before pushing:

```sh
cargo fmt --all --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
```

For the web crate:

```sh
cargo clippy -p fishies-web --target wasm32-unknown-unknown --locked -- -D warnings
cargo test -p fishies-web  # native unit tests
cd web && trunk serve      # dev server at http://127.0.0.1:8080
```

- Single test: `cargo test <name_substring>`, e.g. `cargo test hooked_fish_reels_everything_up`
- Run: `cargo run` (or `cargo run --release`). `fishies --detect` prints what graphics the terminal reported.
- Debug a specific visitor: `FISHIES_OBJECT=shark cargo run`. Valid names are in `objects::OBJECT_NAMES`. Other env vars: `FISHIES_DATE=[YYYY-]MM-DD` (pretend it is that day, for the seasonal visitors), `FISHIES_GRAPHICS=auto|sixel|kitty|off`, `FISHIES_CELL=WxH`, `FISHIES_STATS=1`.
- Ignored tests that write files:
  - `scripts/screenshots.sh` regenerates `docs/screenshots/*.png`. It runs `cargo test screenshots -- --ignored` and then takes the screenshots with a headless Chromium/Edge (set `BROWSER` to pick one).
  - `cargo test --release graphics_frames -- --ignored --nocapture` writes the `graphics-*.png` files and prints Sixel/kitty frame size and encode-time stats.

## Commits and releases

Commit messages **must** follow Conventional Commits, because releases are automatic. After CI passes on `master`, `.github/workflows/release.yml` works out the next version from the commits since the last tag (`.github/scripts/next-version.sh`):

| Commit type | Version bump |
|---|---|
| `feat:` | minor |
| `fix:` or `perf:` | patch |
| `!` or `BREAKING CHANGE` | major (minor while the version is 0.x) |
| `docs:`, `ci:`, `test:`, `chore:`, `style:` | no release |

If `Cargo.toml` already has a version higher than the last tag, that version is released as is; after editing it, run `cargo build` so `Cargo.lock` is updated too. The workflow then commits `release: X.Y.Z` and rewrites the README section between `<!-- release:start -->` and `<!-- release:end -->`. Don't edit that section by hand.

## Workflow rules for agents

When working with subagents or autonomous workflows:

- **Every commit must pass all 3 checks** (fmt, clippy, test). Verify with `git rebase -x 'cargo fmt --all --check && cargo clippy --all-targets --locked -- -D warnings && cargo test --locked' master` before push.
- **Code review fixes are committed before push**, not left in the working tree. If review runs after push, open a follow-up PR.
- **Before push**: `git status` must be clean, and all 3 checks pass locally.
- **After push**: verify `gh pr view --json headRefOid -q .headRefOid` matches `git rev-parse HEAD`.
- **Before merging to master**: explicit human confirmation required. Merging to master triggers the release workflow.
- **CI failures**: read the full log (`gh run view --log-failed`) before re-running. Understand the failure, don't retry blindly.
- **Never claim tests in a PR that weren't actually run.** If the PR body says "tested with X", that command must have been executed and its output checked.
- **Plans must contain promised artifacts.** If a plan promises ASCII art drafts or examples, include them in the plan file.
- **Record the model used by each agent** for cost tracking and audit.

## Architecture

There are three render modes, which the `a` key cycles through (`View` in `main.rs`):

- **ASCII**: the original art in 16 colors.
- **ANSI**: truecolor half-block pixel art, two pixels per cell.
- **Graphics**: real pixels sent over Sixel or the kitty protocol. Only available when the startup terminal query detects support.

The modes share one simulation. Only the drawing differs.

- **`engine/`**: a small reimplementation of the parts of Perl's `Term::Animation` the script uses. `Animation` holds the `Entity` list.
  - Entities added during a tick are queued in `pending` and only become active on `flush()`.
  - Perl closures became enums: `Behavior` (per-tick callback), `CollHandler` (collision handler), `DeathAction` (death callback).
  - Rendering sorts entities by z, back (high z) to front (low z). `render.rs` holds the cell `Buffer` and `Screen`, which writes to the terminal incrementally.
- **`objects/`**: the aquarium logic, i.e. what the Perl script does on top of the engine. `populate` builds the scene. `tick` runs four phases in order: movement/behaviors, collisions, automatic deaths (offscreen/time/frame), then death callbacks, repeated until nothing else dies. Some death actions spawn the next random object (`random.rs`).
  - The `depth` module defines the z layers.
  - `season.rs` decides which seasonal visitors (santa, ghost, fireworks, bunny) are in season: fixed date windows (which may wrap around the new year) or days around Easter. `random_object` goes through `season::choose`: about 1 in 3 spawns goes to an in-season visitor, and out of season they only appear with `FISHIES_OBJECT`. In `random::OBJECT_NAMES` the seasonal visitors follow the `ORDINARY` objects, in the order of `season::SEASONS`.
  - `rand_int`/`rand_f` mimic Perl's `int(rand(n))`/`rand(n)`, including the rule that `rand(0)` behaves like `rand(1)`.
- **`art.rs`**: ASCII art copied verbatim from the Perl `q{...}` literals. The Perl quoting rules are applied at runtime by `engine::shape::perl_q`/`perl_lines`, so keep the literals byte-for-byte. The seasonal art at the end of the file is original to this port (no doubled backslashes, so `perl_q` leaves it alone); its pixel art is in `pixel_art/seasonal.rs`.
- **`color.rs`**: Term::Animation color-mask letters (`rgbcmywk`, uppercase = bright) plus RGB helpers.
- **`pixel_art/`**: original pixel art for ANSI and graphics mode. Each sprite is drawn once through a `pen::Pen` at a given `Res`:
  - `Res::Low` gives ANSI half blocks.
  - `Res::High` gives graphics mode, with `HIRES` = 4× the pixels each way.
  - `Res::upscale` (Scale2x) enlarges grid-based art.
  - Entities carry `pixels` (low) and `hires` (high) frames, set together by the `Art` trait in `objects/mod.rs`.
- **`graphics/`**:
  - `detect`/`query` ask the terminal for kitty, DA1 Sixel (attribute 4) and the cell size in pixels; kitty wins when both are available.
  - `canvas` composes the scene into an RGBA image at real pixel size.
  - `sixel`/`kitty` encode the frames, wrapped in synchronized-output escapes.
  - The image covers every row except the last. A Sixel image that touches the bottom row makes the terminal scroll, so the last row is drawn as ANSI and holds the status messages.
- **`web/`** (crate `fishies-web`): WebAssembly version for browsers.
  - `lib.rs` (wasm_bindgen entry): collega DOM→App, keyboard, resize, 100ms loop, debug API (`window.fishies.state()`).
  - `app.rs` (puro): `App{Animation, View, paused, stopped, message}`. Metodi `on_key`, `on_tick`, `on_resize`. 10 unit test.
  - `draw.rs` (puro): `enum DrawOp{Text,Rect,Image}`, `buffer_to_ops` produce le op per ASCII/ANSI/Graphics. Campbell palette. 15 test.
  - `params.rs` (puro): parsing query string (`?object=&date=&view=&stats=&debug=`). 8 test.
  - `tests/browser.rs`: wasm-bindgen-test eseguiti in Chrome/Firefox headless. 13 test.
  - `e2e/`: Playwright test (Chromium + Firefox). 11 test case (caricamento, spawn, tastiera, resize, trasparenza).
  - Trunk.toml: `public_url = "./"` per deploy in sottocartella.

### Invariants to preserve

- **Pixel sprites match their ASCII footprint.** An ANSI frame is exactly as wide as the ASCII frame and twice as tall. Hires frames are `HIRES` times that. Collisions and gameplay use the ASCII frames, so behavior doesn't change between modes.
- **Empty cells stay transparent.** Empty cells and empty pixels (`None`, or `0` in the canvas) must never paint a background color. That is the point of this variant.
- **Pixel animation rate is decoupled.** `Entity::pixel_rate` lets pixel frames advance faster than the ASCII frames.
- **The terminal is restored on every exit.** `main.rs` restores it through `TermGuard` and a panic hook. Keep that working when touching startup and shutdown.
- **Shared code (lib) must not depend on crossterm.** The library (src/lib.rs, engine/, objects/, pixel_art/, graphics/canvas) compiles for `wasm32-unknown-unknown`. Terminal-only code (render::Screen, graphics::{detect,sixel,kitty}) is `cfg(not(target_arch = "wasm32"))`.
