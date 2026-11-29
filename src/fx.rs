//! Effects that answer game events: dust, sliding row clears, lock outlines, callouts, shake,
//! and the crane's motion. Positions are in board cell units (x 0..10, y 0..20 visible rows).
//! There is deliberately no ambient decoration here; see docs/DESIGN.md.

use macroquad::prelude::*;
use macroquad::rand::gen_range;

use crate::core::{Event, Game, Kind, Phase, HEIGHT, HIDDEN_ROWS};

pub struct Dust {
    pub pos: Vec2,
    pub vel: Vec2,
    pub age: f32,
    pub life: f32,
    pub size: f32,
}

/// A container sliding out of the hold after its row cleared.
pub struct Slider {
    pub x: f32,
    pub y: f32,
    pub kind: Kind,
    pub age: f32,
    pub delay: f32,
}

pub struct Popup {
    pub text: String,
    pub pos: Vec2,
    pub age: f32,
}

pub struct Callout {
    pub text: String,
    pub age: f32,
    pub strong: bool,
}

pub struct LockFlash {
    pub cells: [(i32, i32); 4],
    pub age: f32,
}

pub const SLIDE_TIME: f32 = 0.45;
pub const LOCK_FLASH_TIME: f32 = 0.14;
pub const POPUP_TIME: f32 = 0.9;
pub const CALLOUT_TIME: f32 = 1.5;

pub struct Fx {
    pub dust: Vec<Dust>,
    pub sliders: Vec<Slider>,
    pub popups: Vec<Popup>,
    pub callout: Option<Callout>,
    pub level_callout: Option<Callout>,
    pub lock_flashes: Vec<LockFlash>,
    pub trauma: f32,
    pub shake: Vec2,
    pub shown_score: f32,
    /// Smoothed active-piece origin (cell units, board coordinates including hidden rows).
    pub piece_visual: Vec2,
    /// Crane trolley x (cell units) and spreader top y (board coordinates incl. hidden rows).
    pub crane: Vec2,
    pub time: f32,
    pub reduced_motion: bool,
}

impl Fx {
    pub fn new(reduced_motion: bool) -> Self {
        Self {
            dust: Vec::new(),
            sliders: Vec::new(),
            popups: Vec::new(),
            callout: None,
            level_callout: None,
            lock_flashes: Vec::new(),
            trauma: 0.0,
            shake: Vec2::ZERO,
            shown_score: 0.0,
            piece_visual: Vec2::ZERO,
            crane: vec2(5.0, HIDDEN_ROWS as f32 - 1.0),
            time: 0.0,
            reduced_motion,
        }
    }

    fn add_trauma(&mut self, amount: f32) {
        if !self.reduced_motion {
            self.trauma = (self.trauma + amount).min(1.0);
        }
    }

    fn snap_piece(&mut self, game: &Game) {
        self.piece_visual = vec2(game.active.x as f32, game.active.y as f32);
    }

    fn puff(&mut self, at: Vec2, count: usize, spread: f32) {
        for _ in 0..count {
            let dir = if gen_range(0, 2) == 0 { -1.0 } else { 1.0 };
            self.dust.push(Dust {
                pos: at + vec2(gen_range(-0.3, 0.3), 0.0),
                vel: vec2(
                    dir * gen_range(0.5, 1.0) * spread,
                    -gen_range(0.2, 1.0) * spread * 0.5,
                ),
                age: 0.0,
                life: gen_range(0.35, 0.6),
                size: gen_range(0.08, 0.18),
            });
        }
    }

    /// The title container touching down: dust along its bottom edge and a small jolt.
    /// Coordinates are in cells relative to the top-left of the visible hold.
    pub fn title_landing(&mut self, x0: f32, x1: f32, y: f32) {
        let mut x = x0 + 0.3;
        while x < x1 {
            self.puff(vec2(x, y), 2, 3.5);
            x += 0.9;
        }
        self.add_trauma(0.3);
    }

    pub fn handle(&mut self, event: &Event, game: &Game) {
        let hidden = HIDDEN_ROWS as f32;
        match event {
            Event::Spawned | Event::Hold => self.snap_piece(game),
            Event::Restarted => {
                self.dust.clear();
                self.sliders.clear();
                self.popups.clear();
                self.callout = None;
                self.level_callout = None;
                self.shown_score = 0.0;
                self.snap_piece(game);
            }
            Event::HardDrop {
                cells, distance, ..
            } => {
                // Dust only where a container actually landed on something.
                for &(x, y) in cells {
                    let landed = y + 1 >= HEIGHT as i32 || game.board.is_filled(x, y + 1);
                    if landed {
                        self.puff(vec2(x as f32 + 0.5, y as f32 + 1.0 - hidden), 3, 4.0);
                    }
                }
                if *distance > 2 {
                    self.add_trauma(0.12 + *distance as f32 / 20.0 * 0.1);
                }
            }
            Event::Locked { cells, .. } => {
                self.lock_flashes.push(LockFlash {
                    cells: *cells,
                    age: 0.0,
                });
            }
            Event::LinesCleared {
                count,
                points,
                label,
                cells,
            } => {
                // Containers slide out of the hold to the right, the far column first.
                for &(x, y, kind) in cells {
                    self.sliders.push(Slider {
                        x: x as f32,
                        y: y as f32 - hidden,
                        kind,
                        age: 0.0,
                        delay: (9 - x) as f32 * 0.012,
                    });
                }
                let mid_y = if cells.is_empty() {
                    10.0
                } else {
                    cells.iter().map(|c| c.1 as f32).sum::<f32>() / cells.len() as f32 - hidden
                };
                self.popups.push(Popup {
                    text: format!("+{points}"),
                    pos: vec2(5.0, mid_y),
                    age: 0.0,
                });
                self.callout = Some(Callout {
                    text: sentence_case(label),
                    age: 0.0,
                    strong: *count >= 4,
                });
                if *count >= 4 {
                    self.add_trauma(0.5);
                }
            }
            Event::LevelUp(n) => {
                self.level_callout = Some(Callout {
                    text: format!("Level {n}"),
                    age: 0.0,
                    strong: false,
                });
            }
            Event::GameOver => self.add_trauma(0.35),
            Event::Moved | Event::Rotated | Event::ClearStarted { .. } | Event::Paused(_) => {}
        }
    }

    pub fn update(&mut self, dt: f32, game: &Game) {
        self.time += dt;
        if game.paused {
            self.shake = Vec2::ZERO;
            return;
        }

        let target = vec2(game.active.x as f32, game.active.y as f32);
        if self.reduced_motion {
            self.piece_visual = target;
        } else {
            self.piece_visual += (target - self.piece_visual) * (1.0 - (-dt * 40.0).exp());
            if (target - self.piece_visual).length() > 3.0 {
                self.piece_visual = target;
            }
        }

        // Crane: trolley follows the piece's centre; when no piece is in play it parks up top.
        let crane_target = if game.phase == Phase::Playing {
            let cells = game.active.kind.cells(game.active.rotation);
            let min_x = cells.iter().map(|c| c.0).min().unwrap_or(0) as f32;
            let max_x = cells.iter().map(|c| c.0).max().unwrap_or(0) as f32;
            let min_y = cells.iter().map(|c| c.1).min().unwrap_or(0) as f32;
            vec2(
                self.piece_visual.x + (min_x + max_x + 1.0) / 2.0,
                self.piece_visual.y + min_y,
            )
        } else {
            vec2(5.0, HIDDEN_ROWS as f32 - 1.0)
        };
        let k = if self.reduced_motion {
            1.0
        } else {
            1.0 - (-dt * 18.0).exp()
        };
        self.crane.x += (crane_target.x - self.crane.x) * k;
        self.crane.y = if game.phase == Phase::Playing {
            crane_target.y
        } else {
            self.crane.y + (crane_target.y - self.crane.y) * k
        };

        let s = game.score as f32;
        self.shown_score += (s - self.shown_score) * (1.0 - (-dt * 10.0).exp());
        if (s - self.shown_score).abs() < 0.5 || self.reduced_motion {
            self.shown_score = s;
        }

        for d in &mut self.dust {
            d.age += dt;
            d.vel *= 1.0 - (4.0 * dt).min(0.9);
            d.vel.y += 1.5 * dt;
            d.pos += d.vel * dt;
        }
        self.dust.retain(|d| d.age < d.life);

        for s in &mut self.sliders {
            s.age += dt;
        }
        self.sliders.retain(|s| s.age < SLIDE_TIME + s.delay);

        for p in &mut self.popups {
            p.age += dt;
            p.pos.y -= dt * 1.2;
        }
        self.popups.retain(|p| p.age < POPUP_TIME);

        for f in &mut self.lock_flashes {
            f.age += dt;
        }
        self.lock_flashes.retain(|f| f.age < LOCK_FLASH_TIME);

        for c in [&mut self.callout, &mut self.level_callout] {
            if let Some(cal) = c {
                cal.age += dt;
                if cal.age > CALLOUT_TIME {
                    *c = None;
                }
            }
        }

        self.trauma = (self.trauma - dt * 1.8).max(0.0);
        let mag = self.trauma * self.trauma;
        let t = self.time * 40.0;
        self.shake = vec2(
            (t * 1.3).sin() + (t * 2.9).cos() * 0.5,
            (t * 1.7).cos() * 0.6,
        ) * mag;
    }
}

/// "BACK-TO-BACK QUAD! + COMBO!" → "Back-to-back quad + combo"
fn sentence_case(label: &str) -> String {
    let lower = label.replace('!', "").to_lowercase();
    let mut chars = lower.trim().chars();
    match chars.next() {
        Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::sentence_case;

    #[test]
    fn callouts_read_in_sentence_case() {
        assert_eq!(sentence_case("QUAD!"), "Quad");
        assert_eq!(
            sentence_case("BACK-TO-BACK QUAD! + COMBO!"),
            "Back-to-back quad + combo"
        );
        assert_eq!(sentence_case("COMBO x2"), "Combo x2");
        assert_eq!(sentence_case("LINE CLEAR!"), "Line clear");
    }
}
