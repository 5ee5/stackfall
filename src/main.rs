//! Stackfall — a neon falling-block puzzle game. Rust rewrite of tetris-cpp.

mod audio;
mod core;
mod fx;
mod highscore;
mod input;
mod music;
mod render;
mod synth;

use macroquad::miniquad::conf::{LinuxBackend, Platform};
use macroquad::prelude::*;

use crate::audio::Audio;
use crate::core::{Event, Game};
use crate::fx::Fx;
use crate::input::Controls;
use crate::render::Renderer;

const FONT_PATHS: &[&str] = &[
    "/usr/share/fonts/liberation-fonts/LiberationSans-Bold.ttf",
    "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
    "/usr/share/fonts/liberation/LiberationSans-Bold.ttf",
    "/usr/share/fonts/TTF/LiberationSans-Bold.ttf",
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

fn load_font() -> Option<Font> {
    FONT_PATHS
        .iter()
        .find_map(|p| std::fs::read(p).ok())
        .and_then(|bytes| load_ttf_font_from_bytes(&bytes).ok())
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

    let renderer = Renderer::new(load_font());
    let mut audio = Audio::load().await;
    let mut saved_high = highscore::load();
    let mut game = Game::new(seed, saved_high);
    let mut controls = Controls::default();
    let mut fx = Fx::new();
    fx.handle(&Event::Restarted, &game);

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

        let input = controls.poll(dt);
        game.update(dt, &input);
        let events = game.take_events();
        audio.handle(&events, &game);
        audio.update_music(dt, &game);
        for event in &events {
            if matches!(event, Event::GameOver | Event::Restarted) {
                save_if_higher(&game);
            }
            fx.handle(event, &game);
        }
        fx.update(dt, &game);

        clear_background(BLACK);
        renderer.draw(&game, &fx, audio.muted, audio.music_on);
        next_frame().await;
    }
}
