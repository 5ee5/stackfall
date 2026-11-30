//! Stackfall — a neon falling-block puzzle game. Rust rewrite of tetris-cpp.

mod audio;
mod core;
mod fx;
mod highscore;
mod input;
mod music;
mod platform;
mod render;
mod synth;

use macroquad::miniquad::conf::{LinuxBackend, Platform};
use macroquad::prelude::*;

use crate::audio::Audio;
use crate::core::{Event, Game};
use crate::fx::Fx;
use crate::input::Controls;
use crate::render::{Fonts, Renderer, TITLE_LAND, TITLE_WIDTH};

/// Nimbus Sans Narrow is the condensed grotesque the design calls for (see docs/DESIGN.md);
/// Liberation Sans is the fallback, then macroquad's built-in font.
const BOLD_FONTS: &[&str] = &[
    "/usr/share/fonts/urw-fonts/NimbusSansNarrow-Bold.ttf",
    "/usr/share/fonts/urw-base35/NimbusSansNarrow-Bold.otf",
    "/usr/share/fonts/opentype/urw-base35/NimbusSansNarrow-Bold.otf",
    "/usr/share/fonts/liberation-fonts/LiberationSans-Bold.ttf",
    "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
    "/usr/share/fonts/liberation/LiberationSans-Bold.ttf",
    "/usr/share/fonts/TTF/LiberationSans-Bold.ttf",
];
const REGULAR_FONTS: &[&str] = &[
    "/usr/share/fonts/urw-fonts/NimbusSansNarrow-Regular.ttf",
    "/usr/share/fonts/urw-base35/NimbusSansNarrow-Regular.otf",
    "/usr/share/fonts/opentype/urw-base35/NimbusSansNarrow-Regular.otf",
    "/usr/share/fonts/liberation-fonts/LiberationSans-Regular.ttf",
    "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
    "/usr/share/fonts/liberation/LiberationSans-Regular.ttf",
    "/usr/share/fonts/TTF/LiberationSans-Regular.ttf",
];

fn window_conf() -> Conf {
    Conf {
        window_title: "Stackfall".to_owned(),
        window_width: 1100,
        window_height: 800,
        high_dpi: true,
        sample_count: 4,
        window_resizable: true,
        platform: Platform {
            linux_backend: LinuxBackend::X11WithWaylandFallback,
            ..Default::default()
        },
        ..Default::default()
    }
}

fn load_font(paths: &[&str]) -> Option<Font> {
    paths
        .iter()
        .filter_map(|p| std::fs::read(p).ok())
        .find_map(|bytes| load_ttf_font_from_bytes(&bytes).ok())
}

fn time_seed() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x5eed)
}

#[macroquad::main(window_conf)]
async fn main() {
    let seed = time_seed();
    macroquad::rand::srand(seed);

    let renderer = Renderer::new(Fonts {
        bold: load_font(BOLD_FONTS),
        regular: load_font(REGULAR_FONTS),
    });
    let mut audio = Audio::load().await;
    let mut saved_high = highscore::load();
    let mut game = Game::new(seed, saved_high);
    let mut controls = Controls::default();
    let reduced_motion = match std::env::var_os("STACKFALL_REDUCED_MOTION") {
        Some(v) => v != "0",
        None => platform::reduced_motion_default(),
    };
    let mut fx = Fx::new(reduced_motion);
    fx.handle(&Event::Restarted, &game);
    // The title screen's clock; `None` once a game is under way.
    let mut title: Option<f32> = Some(if reduced_motion {
        TITLE_LAND + 1.0
    } else {
        0.0
    });

    // Let us save the high score when the window is closed.
    prevent_quit();

    let mut save_if_higher = |game: &Game| {
        if game.high_score > saved_high {
            saved_high = game.high_score;
            highscore::save(saved_high);
        }
    };

    loop {
        // Clamp so a dragged window or a hitch doesn't teleport pieces.
        let dt = get_frame_time().min(0.05);

        if is_key_pressed(KeyCode::Q) || is_quit_requested() {
            save_if_higher(&game);
            break;
        }

        if is_key_pressed(KeyCode::M) {
            audio.muted = !audio.muted;
        }
        if is_key_pressed(KeyCode::N) {
            audio.music_on = !audio.music_on;
        }

        if let Some(t) = title.as_mut() {
            let before = *t;
            *t += dt;
            if before < TITLE_LAND && *t >= TITLE_LAND {
                let x0 = (core::WIDTH as f32 - TITLE_WIDTH) / 2.0;
                fx.title_landing(x0, x0 + TITLE_WIDTH, core::VISIBLE_HEIGHT as f32);
                audio.title_landing();
            }
            let start = [KeyCode::Enter, KeyCode::KpEnter, KeyCode::Space];
            if *t > 0.3 && start.iter().any(|&k| is_key_pressed(k)) {
                title = None;
                // The game built at launch hasn't been updated yet, so it's already fresh:
                // no restart (which would also cut the music back to bar 1). Game input starts
                // next frame, so this key press doesn't also hard-drop.
                audio.game_start();
            }
        } else {
            let input = controls.poll(dt);
            game.update(dt, &input);
        }
        let events = game.take_events();
        audio.handle(&events, &game);
        audio.update_music(dt, &game, title.is_some());
        for event in &events {
            if matches!(event, Event::GameOver | Event::Restarted) {
                save_if_higher(&game);
            }
            fx.handle(event, &game);
        }
        fx.update(dt, &game);

        renderer.draw(&game, &fx, audio.muted, audio.music_on, title);
        next_frame().await;
    }
}
