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
- `STACKFALL_REDUCED_MOTION=1` turns off screen shake and motion smoothing. On Android it starts on
  when the system's "Remove animations" is on.
- SRS rotation with wall kicks (both directions), 7-bag randomizer,
  500 ms lock delay (15 resets), DAS 170 ms / ARR 50 ms
- Scoring: 100/300/500/800 × level, +50% for back-to-back quads,
  a combo bonus of 50 × chain × level, +1 per soft-dropped cell and +2 per hard-dropped cell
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
- Resizable window. On a screen clearly taller than wide, the side columns move into a strip above the hold.
- Plays on Android phones, held upright, with touch controls (see [Android](#android))

## Build and run

```bash
cargo run --release
```

Needs a Rust toolchain, OpenGL and X11 (it falls back to Wayland), and ALSA for sound.
Text uses TeX Gyre Heros Condensed, URW's Nimbus Sans Narrow design, which is built into the game
(see [`assets/fonts/README.md`](assets/fonts/README.md)).

To put Stackfall in your Linux program list, run `./linux/install.sh`. It builds the
game into `~/.local/bin/stackfall` and adds its icon and a menu entry for your user, no
root needed. Run it again after pulling to update, or with `--uninstall` to remove
it. Your high score stays either way.

## Android

Stackfall builds into an APK with [cargo-quad-apk](https://github.com/not-fl3/cargo-quad-apk).
The settings are in `[package.metadata.android]` in `Cargo.toml`: the package is
`rust.stackfall`, it targets Android SDK 31, runs fullscreen in portrait, and builds
for 32- and 64-bit ARM. Build it in Docker, which has the SDK and NDK:

```bash
./android/build-apk.sh
```

The script builds `android/Dockerfile` first. That file is the `notfl3/cargo-apk`
image with current Rust and cargo-quad-apk from its GitHub master, because the
image's own Rust 1.79 and cargo-quad-apk 0.1.4 can't build Stackfall. The first run
downloads the image (several GB) and compiles everything; later runs are quick.
The script also keeps the debug signing key in `~/.config/stackfall-android` (set
`STACKFALL_ANDROID_KEYS` to move it) and gives the build files back to your user.

The APK lands in `target/android-artifacts/release/apk/`. With USB debugging on,
install or update it and read its log:

```bash
adb install -r target/android-artifacts/release/apk/stackfall.apk
adb logcat --pid=$(adb shell pidof -s rust.stackfall)
```

### Signing

By default the APK is signed with the debug key the script keeps. That's fine for
your own phone but not for sharing or Google Play. To sign with your own key, make
a keystore once and keep it safe:

```bash
keytool -v -genkey -keystore stackfall.keystore -alias stackfall -keyalg RSA -validity 10000
```

Then build unsigned and sign it. `zipalign` and `apksigner` come with the Android
build tools, and are also in the image under `/opt/android-sdk-linux/build-tools/`.

```bash
./android/build-apk.sh --nosign
zipalign -f -p 4 target/android-artifacts/release/apk/stackfall.apk stackfall-aligned.apk
apksigner sign --ks stackfall.keystore --ks-key-alias stackfall stackfall-aligned.apk
apksigner verify stackfall-aligned.apk
```

Android only installs an update over an app signed with the same key. Sign every
release with the same keystore, and raise `version_code` in `Cargo.toml` each
time. If the key is lost, players have to uninstall (which deletes their best
score) to install a build signed with a new one. The same goes for switching
between the debug key and your own.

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

### Touch

On a phone one finger steers. Gestures work anywhere on the screen.

| Gesture | Action |
| --- | --- |
| Drag sideways | Move: the piece follows the finger, a column per cell travelled |
| Tap the right half | Rotate clockwise |
| Tap the left half | Rotate counter-clockwise |
| Drag down and hold | Soft drop |
| Flick down | Hard drop |
| Flick up | Hold, or swap the held piece back in (once per piece) |
| Pause button (top right) or Back | Pause |
| Tap | Start (title screen) |

A flick is fast: 48 dp within a tenth of a second. A slow drag down only soft-drops. After a flick
the finger does nothing more until it lifts, so the rest of the motion doesn't push the next piece.
The pause screen has Resume, Restart, Sound and Music buttons, and the results slip has Play again.
Back pauses and resumes a game, goes from the results to the title screen, and from the title screen
sends the app to the background. Switching away from the app pauses the game.

## High score

Stored as a plain number in `$XDG_DATA_HOME/stackfall/highscore` (default
`~/.local/share/stackfall/highscore`; `~/Library/Application Support/stackfall` on macOS,
`%APPDATA%\stackfall` on Windows). On Android it's in the app's private storage, so
uninstalling removes it.

## Project layout

- `src/core/`: game logic with no graphics dependency (board, pieces and SRS kicks, 7-bag, rules and scoring).
  Unit tested with `cargo test`.
- `src/input/`: `keyboard.rs` maps keys with DAS/ARR auto-repeat, `touch.rs` turns touches into
  gestures (unit tested), and `mod.rs` merges both into the game's input
- `src/render.rs`: layout and all drawing
- `src/fx.rs`: particles, screen shake, popups, trails and background
- `src/synth.rs`: procedural sound-effect synthesis and WAV encoding (unit tested)
- `src/music.rs`: procedural music: chord progression, melody and stem synthesis (unit tested)
- `src/audio.rs`: maps game events to sound effects and mixes the music stems
- `src/highscore.rs`: persistence
- `src/platform.rs`: what differs between desktop and Android (save folder, reduced motion)
- `assets/fonts/`: the bundled TeX Gyre Heros Condensed font and its license
- `linux/`: the menu entry (`stackfall.desktop`) and `install.sh`
- `android/`: the launcher icon (`icon.svg`, rendered into `res/`), the build image
  (`Dockerfile`) and `build-apk.sh`

## License

MIT. See [LICENSE](LICENSE).
