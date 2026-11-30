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
use crate::core::{Action, Event, Game, Phase};
use crate::fx::Fx;
use crate::input::Controls;
use crate::render::{Fonts, PauseButton, Renderer, RESULTS_IN, TITLE_LAND, TITLE_WIDTH};

/// TeX Gyre Heros Condensed: URW's Nimbus Sans Narrow design under a license that lets it
/// be built in (see assets/fonts/README.md). macroquad's built-in font is the fallback.
const BOLD_FONT: &[u8] = include_bytes!("../assets/fonts/texgyreheroscn-bold.otf");
const REGULAR_FONT: &[u8] = include_bytes!("../assets/fonts/texgyreheroscn-regular.otf");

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
        bold: load_ttf_font_from_bytes(BOLD_FONT).ok(),
        regular: load_ttf_font_from_bytes(REGULAR_FONT).ok(),
    });
    let mut audio = Audio::load().await;
    let mut saved_high = highscore::load();
    let mut game = Game::new(seed, saved_high);
    let mut controls = Controls::new();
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

        controls.poll(render::touch_targets(&game, title.is_some()));
        // Android's back button leaves from the title screen; in a game it pauses.
        let back_out = title.is_some() && controls.back() && platform::leave();
        if is_key_pressed(KeyCode::Q) || is_quit_requested() || back_out {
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
            if *t > 0.3 && controls.start() {
                title = None;
                // The game built at launch hasn't been updated yet, so it's already fresh:
                // no restart (which would also cut the music back to bar 1). Game input starts
                // next frame, so this key press doesn't also hard-drop.
                audio.game_start();
            }
        } else {
            let live = !game.paused && !game.is_over();
            let mut input = controls.game_input(dt, render::touch_targets(&game, false), live);
            if game.paused {
                for (button, r) in render::pause_buttons() {
                    if !controls.tapped_in(r) {
                        continue;
                    }
                    match button {
                        PauseButton::Resume => input.actions.push(Action::TogglePause),
                        PauseButton::Restart => input.actions.push(Action::Restart),
                        PauseButton::Sound => audio.muted = !audio.muted,
                        PauseButton::Music => audio.music_on = !audio.music_on,
                    }
                }
            }
            if let Phase::GameOver(t) = game.phase {
                if t >= RESULTS_IN && controls.tapped_in(render::results_button()) {
                    input.actions.push(Action::Restart);
                } else if controls.back() {
                    // Back from the results goes to the title screen, with a fresh game.
                    game.restart();
                    title = Some(TITLE_LAND + 1.0);
                }
            }
            // Switched away from mid-game: be paused on the way back.
            if live && controls.went_away() {
                input.actions.push(Action::TogglePause);
            }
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
