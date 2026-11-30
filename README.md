# Stackfall

A container-yard falling-block puzzle game in Rust, using [macroquad](https://macroquad.rs).
It's a rewrite of the earlier ncurses C++ version (`../tetris-cpp`), with a real window,
GPU-drawn graphics and modern movement rules.

## Features

- Set in a container port: the well is a ship's hold, every block is a container end face
  in a shipping-line livery, and a gantry crane's trolley and spreader carry the falling piece
  (design notes in [docs/DESIGN.md](docs/DESIGN.md))
- Chalk-dashed ghost piece, hold slot, 5-piece next queue on painted yard slots, keycap key help
- A hazard band on the hold's rim warns as the stack nears the top. Cleared rows slide out of the hold,
  hard drops kick up dust, and 4-line clears shake the screen.
- Score popups, a smooth score counter and short callouts ("Quad", "Combo x2", "Level 3")
- `STACKFALL_REDUCED_MOTION=1` turns off screen shake and motion smoothing
- SRS rotation with wall kicks (both directions), 7-bag randomizer,
  500 ms lock delay (15 resets), DAS 170 ms / ARR 50 ms
- Same scoring as the C++ version: 100/300/500/800 × level, +50% for back-to-back quads,
  a combo bonus of 50 × chain × level, and +2 per hard-dropped cell
- Dockside sound, all synthesized in code at startup (no audio files):
  - Effects: ratchet ticks when moving and rotating, a crane whir on hold, container clanks
    and chain rattles on locks and hard drops, and ship's-bell dings per cleared line.
    A 4-line clear gets a ship's-horn toot. Level-ups get a steam whistle, and game over gets a foghorn.
  - Music: an original sea-shanty loop in 6/8, about 29 s long, in four layers:
    tuba and accordion oom-pah, harbour bells with the odd gull, dock percussion, and a tin whistle on the tune.
    The layers build up as you level, duck while paused and fade out at game over.
- A title screen where the crane lowers the game's name, painted on a container, into the hold
- A results slip at game over, laid out like a manifest: score, best, lines, level, pieces, quads,
  best combo and time played
- Pause, restart, mute, persistent high score
- Resizable window

## Build and run

```bash
cargo run --release
```

Needs a Rust toolchain, OpenGL and X11 (it falls back to Wayland), and ALSA for sound.
Text uses TeX Gyre Heros Condensed, URW's Nimbus Sans Narrow design, which is built into the game
(see [`assets/fonts/README.md`](assets/fonts/README.md)).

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
| Enter or Space | Start (title screen) |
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
