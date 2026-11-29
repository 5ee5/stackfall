//! Plays the synthesized sound effects in response to game events.

use std::collections::HashMap;

use macroquad::audio::{load_sound_from_bytes, play_sound, PlaySoundParams, Sound};

use crate::core::{Event, Game};
use crate::synth::{self, Sfx, COMBO_STEPS};

pub struct Audio {
    sounds: HashMap<Sfx, Sound>,
    combo: Vec<Sound>,
    pub muted: bool,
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
        Self {
            sounds,
            combo,
            muted: false,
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
    pub fn handle(&self, events: &[Event], game: &Game) {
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
