# Stackfall

A neon falling-block puzzle game in Rust, using [macroquad](https://macroquad.rs).
It's a rewrite of the earlier ncurses C++ version (`../tetris-cpp`), with a real window,
GPU-drawn graphics and modern movement rules.

## Features

- Beveled, glossy blocks in a custom neon palette, a glowing well that shifts hue each level,
  and a drifting animated background
- Ghost piece, hold slot, 5-piece next queue
- Line clears flash and shatter into particles. Hard drops leave light trails. 4-line clears shake the screen.
- Floating score popups, a smooth score counter and animated callouts (`QUAD!`, `COMBO x2`, `LEVEL 3`)
- SRS rotation with wall kicks (both directions), 7-bag randomizer,
  500 ms lock delay (15 resets), DAS 170 ms / ARR 50 ms
- Same scoring as the C++ version: 100/300/500/800 × level, +50% for back-to-back quads,
  a combo bonus of 50 × chain × level, and +2 per hard-dropped cell
- Pause, restart, persistent high score
- Resizable window

## Build and run

```bash
cargo run --release
```

Needs a Rust toolchain plus OpenGL and X11 (it falls back to Wayland) development libraries.
Text uses Liberation Sans Bold from `/usr/share/fonts` when it's installed, and the built-in font otherwise.

## Controls

| Key | Action |
| --- | --- |
| ← / → | Move (hold to auto-repeat) |
| ↓ | Soft drop |
| Space | Hard drop |
| ↑ or X | Rotate clockwise |
| Z or Ctrl | Rotate counter-clockwise |
| C or Shift | Hold |
| P or Esc | Pause |
| R | Restart (paused or game over) |
| Q | Quit |

## High score

Stored as a plain number in `$XDG_DATA_HOME/stackfall/highscore`
(default `~/.local/share/stackfall/highscore`).

## Project layout

- `src/core/`: game logic with no graphics dependency (board, pieces and SRS kicks, 7-bag, rules and scoring).
  Unit tested with `cargo test`.
- `src/input.rs`: keyboard mapping and DAS/ARR auto-repeat
- `src/render.rs`: layout and all drawing
- `src/fx.rs`: particles, screen shake, popups, trails and background
- `src/highscore.rs`: persistence

## License

MIT. See [LICENSE](LICENSE).
