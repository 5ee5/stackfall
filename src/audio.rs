//! Plays the synthesized sound effects in response to game events, and mixes the music stems.

use std::collections::HashMap;

use macroquad::audio::{
    load_sound_from_bytes, play_sound, set_sound_volume, stop_sound, PlaySoundParams, Sound,
};

use crate::core::{Event, Game};
use crate::music::{self, Stem};
use crate::synth::{self, Sfx, COMBO_STEPS};

/// Music sits under the effects.
const MUSIC_VOLUME: f32 = 0.55;
/// How fast stems fade toward their target volume (per second).
const FADE_RATE: f32 = 1.5;

pub struct Audio {
    sounds: HashMap<Sfx, Sound>,
    combo: Vec<Sound>,
    stems: Vec<Sound>,
    stem_volume: [f32; 4],
    music_started: bool,
    pub muted: bool,
    pub music_on: bool,
}

impl Audio {
    /// Synthesizes and uploads every effect. Missing sounds are skipped, never fatal.
    pub async fn load() -> Self {
        let mut sounds = HashMap::new();
        for sfx in Sfx::ALL {
            if let Ok(s) = load_sound_from_bytes(&synth::to_wav(&synth::render(sfx))).await {
                sounds.insert(sfx, s);
            }
        }
        let mut combo = Vec::new();
        for step in 0..COMBO_STEPS {
            if let Ok(s) = load_sound_from_bytes(&synth::to_wav(&synth::combo_ping(step))).await {
                combo.push(s);
            }
        }
        let mut stems = Vec::new();
        for stem in Stem::ALL {
            match load_sound_from_bytes(&synth::to_wav(&music::render(stem))).await {
                Ok(s) => stems.push(s),
                Err(_) => {
                    // Layers must stay in sync, so drop the music entirely if one fails.
                    stems.clear();
                    break;
                }
            }
        }
        Self {
            sounds,
            combo,
            stems,
            stem_volume: [0.0; 4],
            music_started: false,
            muted: false,
            music_on: true,
        }
    }

    /// Start every stem on the same frame (the mixer starts them on the same sample).
    fn start_music(&mut self) {
        for s in &self.stems {
            stop_sound(s);
        }
        for (s, v) in self.stems.iter().zip(&mut self.stem_volume) {
            *v = 0.0;
            play_sound(
                s,
                PlaySoundParams {
                    looped: true,
                    volume: 0.0,
                },
            );
        }
        self.music_started = true;
    }

    /// Per-frame music mixing: fade each stem toward its target for the game state.
    /// Leaving the title screen for the first game.
    pub fn game_start(&self) {
        self.play(Sfx::Start, 0.6);
    }

    /// The title container landing.
    pub fn title_landing(&self) {
        self.play(Sfx::HardDrop, 0.8);
    }

    /// `title` is true while the title screen shows: just the base and bells.
    pub fn update_music(&mut self, dt: f32, game: &Game, title: bool) {
        if self.stems.is_empty() {
            return;
        }
        if !self.music_started {
            self.start_music();
        }
        let mut target = if title {
            [1.0, 1.0, 0.0, 0.0]
        } else {
            music::target_mix(game.level, game.paused, game.is_over())
        };
        if self.muted || !self.music_on {
            target = [0.0; 4];
        }
        let step = FADE_RATE * dt;
        for (i, s) in self.stems.iter().enumerate() {
            let cur = self.stem_volume[i];
            let next = if cur < target[i] {
                (cur + step).min(target[i])
            } else {
                (cur - step).max(target[i])
            };
            if next != cur {
                self.stem_volume[i] = next;
                set_sound_volume(s, next * MUSIC_VOLUME);
            }
        }
    }

    fn play(&self, sfx: Sfx, volume: f32) {
        if self.muted {
            return;
        }
        if let Some(s) = self.sounds.get(&sfx) {
            play_sound(
                s,
                PlaySoundParams {
                    looped: false,
                    volume,
                },
            );
        }
    }

    /// React to one frame's worth of events. `game` is the state after the update.
    pub fn handle(&mut self, events: &[Event], game: &Game) {
        if events.contains(&Event::Restarted) && !self.stems.is_empty() {
            // Fresh game, fresh song.
            self.start_music();
        }
        let hard_dropped = events.iter().any(|e| matches!(e, Event::HardDrop { .. }));
        for event in events {
            match event {
                Event::Moved => self.play(Sfx::Move, 0.45),
                Event::Rotated => self.play(Sfx::Rotate, 0.6),
                Event::Hold => self.play(Sfx::Hold, 0.6),
                Event::HardDrop { .. } => self.play(Sfx::HardDrop, 0.9),
                // A hard drop already has its own thud.
                Event::Locked { .. } if !hard_dropped => self.play(Sfx::Lock, 0.7),
                Event::ClearStarted { rows } => {
                    let sfx = match rows.len() {
                        1 => Sfx::Clear1,
                        2 => Sfx::Clear2,
                        3 => Sfx::Clear3,
                        _ => Sfx::Quad,
                    };
                    self.play(sfx, 0.85);
                    // `combo` increments when the clear finishes, so this clear makes it +1.
                    let chain = game.combo + 1;
                    if chain > 1 && !self.muted {
                        let i = (chain as usize - 2).min(self.combo.len().saturating_sub(1));
                        if let Some(s) = self.combo.get(i) {
                            play_sound(
                                s,
                                PlaySoundParams {
                                    looped: false,
                                    volume: 0.8,
                                },
                            );
                        }
                    }
                }
                Event::LevelUp(_) => self.play(Sfx::LevelUp, 0.8),
                Event::GameOver => self.play(Sfx::GameOver, 0.9),
                Event::Paused(true) => self.play(Sfx::Pause, 0.6),
                Event::Paused(false) => self.play(Sfx::Resume, 0.6),
                Event::Restarted => self.play(Sfx::Start, 0.6),
                Event::Locked { .. } | Event::LinesCleared { .. } | Event::Spawned => {}
            }
        }
    }
}
