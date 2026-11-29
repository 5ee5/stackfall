//! Visual effects driven by game events: particles, screen shake, popups, trails, background drift.
//! Positions are stored in board cell units (x: 0..10, y: 0..20 visible rows) so they survive resizes.

use macroquad::prelude::*;
use macroquad::rand::gen_range;

use crate::core::{Event, Game, Kind, HIDDEN_ROWS};
use crate::render::palette;

pub struct Particle {
    pub pos: Vec2,
    pub vel: Vec2,
    pub age: f32,
    pub life: f32,
    pub size: f32,
    pub color: Color,
    pub rot: f32,
    pub spin: f32,
    pub gravity: f32,
}

pub struct Popup {
    pub text: String,
    pub pos: Vec2,
    pub age: f32,
    pub color: Color,
}

pub struct Banner {
    pub text: String,
    pub age: f32,
    pub color: Color,
}

pub struct Trail {
    pub x: f32,
    pub y_top: f32,
    pub y_bottom: f32,
    pub color: Color,
    pub age: f32,
}

pub struct LockFlash {
    pub cells: [(i32, i32); 4],
    pub age: f32,
}

pub struct BgPiece {
    pub kind: Kind,
    pub rotation: u8,
    /// Normalized screen position (0..1).
    pub pos: Vec2,
    pub speed: f32,
    pub scale: f32,
    pub alpha: f32,
}

pub struct Star {
    pub pos: Vec2,
    pub phase: f32,
    pub size: f32,
}

pub struct Fx {
    pub particles: Vec<Particle>,
    pub popups: Vec<Popup>,
    pub banner: Option<Banner>,
    pub level_banner: Option<Banner>,
    pub trails: Vec<Trail>,
    pub lock_flashes: Vec<LockFlash>,
    pub bg_pieces: Vec<BgPiece>,
    pub stars: Vec<Star>,
    /// 0..1, squared for the actual shake magnitude.
    pub trauma: f32,
    pub shake: Vec2,
    pub level_pulse: f32,
    pub shown_score: f32,
    /// Smoothed position of the active piece (cell units, board coordinates incl. hidden rows).
    pub piece_visual: Vec2,
    pub time: f32,
}

const PARTICLE_CAP: usize = 2500;

impl Fx {
    pub fn new() -> Self {
        let bg_pieces = (0..14)
            .map(|_| BgPiece {
                kind: Kind::ALL[gen_range(0, 7)],
                rotation: gen_range(0, 4),
                pos: vec2(gen_range(0.0, 1.0), gen_range(-0.2, 1.0)),
                speed: gen_range(0.008, 0.025),
                scale: gen_range(0.6, 1.4),
                alpha: gen_range(0.04, 0.09),
            })
            .collect();
        let stars = (0..120)
            .map(|_| Star {
                pos: vec2(gen_range(0.0, 1.0), gen_range(0.0, 1.0)),
                phase: gen_range(0.0, std::f32::consts::TAU),
                size: gen_range(0.6, 1.8),
            })
            .collect();
        Self {
            particles: Vec::new(),
            popups: Vec::new(),
            banner: None,
            level_banner: None,
            trails: Vec::new(),
            lock_flashes: Vec::new(),
            bg_pieces,
            stars,
            trauma: 0.0,
            shake: Vec2::ZERO,
            level_pulse: 0.0,
            shown_score: 0.0,
            piece_visual: Vec2::ZERO,
            time: 0.0,
        }
    }

    fn add_trauma(&mut self, amount: f32) {
        self.trauma = (self.trauma + amount).min(1.0);
    }

    fn snap_piece(&mut self, game: &Game) {
        self.piece_visual = vec2(game.active.x as f32, game.active.y as f32);
    }

    fn burst(&mut self, at: Vec2, color: Color, count: usize, speed: f32, life: f32) {
        for _ in 0..count {
            if self.particles.len() >= PARTICLE_CAP {
                break;
            }
            let ang = gen_range(0.0, std::f32::consts::TAU);
            let spd = gen_range(0.3, 1.0) * speed;
            self.particles.push(Particle {
                pos: at + vec2(gen_range(-0.4, 0.4), gen_range(-0.4, 0.4)),
                vel: vec2(ang.cos() * spd, ang.sin() * spd - speed * 0.4),
                age: 0.0,
                life: gen_range(life * 0.6, life),
                size: gen_range(0.12, 0.3),
                color,
                rot: gen_range(0.0, std::f32::consts::TAU),
                spin: gen_range(-8.0, 8.0),
                gravity: 18.0,
            });
        }
    }

    pub fn handle(&mut self, event: &Event, game: &Game) {
        let hidden = HIDDEN_ROWS as f32;
        match event {
            Event::Spawned | Event::Hold => self.snap_piece(game),
            Event::Restarted => {
                self.particles.clear();
                self.popups.clear();
                self.trails.clear();
                self.banner = None;
                self.level_banner = None;
                self.shown_score = 0.0;
                self.snap_piece(game);
            }
            Event::HardDrop {
                kind,
                cells,
                distance,
            } => {
                let color = palette(*kind);
                let mut cols: Vec<i32> = cells.iter().map(|c| c.0).collect();
                cols.sort_unstable();
                cols.dedup();
                for x in cols {
                    let bottom = cells
                        .iter()
                        .filter(|c| c.0 == x)
                        .map(|c| c.1)
                        .max()
                        .unwrap_or(0);
                    let top = cells
                        .iter()
                        .filter(|c| c.0 == x)
                        .map(|c| c.1)
                        .min()
                        .unwrap_or(0);
                    self.trails.push(Trail {
                        x: x as f32,
                        y_top: (top - distance) as f32 - hidden,
                        y_bottom: bottom as f32 + 1.0 - hidden,
                        color,
                        age: 0.0,
                    });
                }
                // Dust where the piece lands.
                for &(x, y) in cells {
                    let below_filled =
                        game.board.is_filled(x, y + 1) || y + 1 >= crate::core::HEIGHT as i32;
                    if below_filled {
                        let at = vec2(x as f32 + 0.5, y as f32 + 1.0 - hidden);
                        self.burst(at, Color::new(1.0, 1.0, 1.0, 0.8), 5, 5.0, 0.35);
                    }
                }
                if *distance > 0 {
                    self.add_trauma(0.18 + (*distance as f32 / 20.0) * 0.12);
                }
                self.snap_piece(game);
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
                for &(x, y, kind) in cells {
                    let at = vec2(x as f32 + 0.5, y as f32 + 0.5 - hidden);
                    let n = if *count >= 4 { 10 } else { 6 };
                    self.burst(at, palette(kind), n, 9.0 + *count as f32 * 2.0, 1.1);
                    self.burst(at, Color::new(1.0, 1.0, 1.0, 0.9), 2, 12.0, 0.5);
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
                    color: Color::new(1.0, 0.95, 0.7, 1.0),
                });
                let color = if *count >= 4 {
                    Color::new(1.0, 0.85, 0.3, 1.0)
                } else {
                    WHITE
                };
                self.banner = Some(Banner {
                    text: label.clone(),
                    age: 0.0,
                    color,
                });
                self.add_trauma(if *count >= 4 {
                    0.75
                } else {
                    0.12 * *count as f32
                });
            }
            Event::LevelUp(n) => {
                self.level_pulse = 1.0;
                self.level_banner = Some(Banner {
                    text: format!("LEVEL {n}"),
                    age: 0.0,
                    color: Color::new(0.6, 1.0, 0.95, 1.0),
                });
            }
            Event::GameOver => self.add_trauma(0.6),
            Event::Moved | Event::Rotated | Event::ClearStarted { .. } | Event::Paused(_) => {}
        }
    }

    pub fn update(&mut self, dt: f32, game: &Game) {
        self.time += dt;
        let frozen = game.paused;

        // Background always drifts slowly, even when paused.
        for p in &mut self.bg_pieces {
            p.pos.y += p.speed * dt;
            if p.pos.y > 1.15 {
                p.pos.y = -0.15;
                p.pos.x = gen_range(0.0, 1.0);
                p.kind = Kind::ALL[gen_range(0, 7)];
            }
        }

        if frozen {
            self.shake = Vec2::ZERO;
            return;
        }

        // Smooth piece motion toward the logical position.
        let target = vec2(game.active.x as f32, game.active.y as f32);
        let k = 1.0 - (-dt * 40.0).exp();
        self.piece_visual += (target - self.piece_visual) * k;
        if (target - self.piece_visual).length() > 3.0 {
            self.piece_visual = target;
        }

        // Score counter eases toward the real value.
        let s = game.score as f32;
        self.shown_score += (s - self.shown_score) * (1.0 - (-dt * 10.0).exp());
        if (s - self.shown_score).abs() < 0.5 {
            self.shown_score = s;
        }

        for p in &mut self.particles {
            p.age += dt;
            p.vel.y += p.gravity * dt;
            p.vel *= 1.0 - (1.5 * dt).min(0.5);
            p.pos += p.vel * dt;
            p.rot += p.spin * dt;
        }
        self.particles.retain(|p| p.age < p.life);

        for p in &mut self.popups {
            p.age += dt;
            p.pos.y -= dt * 1.6;
        }
        self.popups.retain(|p| p.age < 1.1);

        for t in &mut self.trails {
            t.age += dt;
        }
        self.trails.retain(|t| t.age < 0.28);

        for f in &mut self.lock_flashes {
            f.age += dt;
        }
        self.lock_flashes.retain(|f| f.age < 0.18);

        for b in [&mut self.banner, &mut self.level_banner] {
            if let Some(ban) = b {
                ban.age += dt;
                if ban.age > 1.6 {
                    *b = None;
                }
            }
        }

        self.level_pulse = (self.level_pulse - dt * 0.8).max(0.0);
        self.trauma = (self.trauma - dt * 1.6).max(0.0);
        let mag = self.trauma * self.trauma;
        let t = self.time * 45.0;
        self.shake = vec2(
            (t * 1.3).sin() + (t * 2.9).cos() * 0.5,
            (t * 1.7).cos() + (t * 3.1).sin() * 0.5,
        ) * mag;
    }
}
