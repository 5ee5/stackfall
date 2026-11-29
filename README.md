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
- Sound effects synthesized in code at startup (no audio files): move ticks, rotate, hold,
  lock and hard-drop thuds, line-clear chimes, rising combo pings, level-up and game-over jingles
- Original synthwave soundtrack, also generated in code: a 16-bar loop in four layers
  (pads and bass, arpeggio, drums, lead) that build up as you level, duck while paused and fade out at game over
- Pause, restart, mute, persistent high score
- Resizable window

## Build and run

```bash
cargo run --release
```

Needs a Rust toolchain, OpenGL and X11 (it falls back to Wayland), and ALSA for sound.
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
| M | Mute / unmute all sound |
| N | Music on / off |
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
- `src/synth.rs`: procedural sound-effect synthesis and WAV encoding (unit tested)
- `src/music.rs`: procedural music: chord progression, melody and stem synthesis (unit tested)
- `src/audio.rs`: maps game events to sound effects and mixes the music stems
- `src/highscore.rs`: persistence

## License

MIT. See [LICENSE](LICENSE).
