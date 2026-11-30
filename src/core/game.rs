//! Game state and rules. Scoring is ported from tetris-cpp `Game.cpp`; movement adds
//! SRS rotation, 7-bag, hold, lock delay and pause. No rendering or windowing in here.

use std::collections::VecDeque;

use super::bag::Bag;
use super::board::{Board, HIDDEN_ROWS, WIDTH};
use super::piece::{kicks, Kind};

const LINE_SCORES: [u32; 5] = [0, 100, 300, 500, 800];
const COMBO_BONUS_PER_CHAIN: u32 = 50;
pub const CLEAR_DURATION: f32 = 0.2;
pub const LOCK_DELAY: f32 = 0.5;
pub const MAX_LOCK_RESETS: u32 = 15;
pub const SOFT_DROP_FACTOR: f32 = 20.0;
/// Points for each row a piece falls while soft-dropping (hard drop gives 2).
const SOFT_DROP_POINTS_PER_CELL: u32 = 1;
pub const NEXT_PREVIEWS: usize = 5;
const SPAWN_X: i32 = WIDTH as i32 / 2 - 2;

/// Discrete actions for one frame. Auto-repeat (DAS/ARR) is handled by the caller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    MoveLeft,
    MoveRight,
    RotateCw,
    RotateCcw,
    HardDrop,
    Hold,
    TogglePause,
    Restart,
}

#[derive(Clone, Debug, Default)]
pub struct Input {
    pub actions: Vec<Action>,
    pub soft_drop: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Moved,
    Rotated,
    Locked {
        kind: Kind,
        cells: [(i32, i32); 4],
    },
    HardDrop {
        kind: Kind,
        cells: [(i32, i32); 4],
        distance: i32,
    },
    /// Rows are full and about to be flashed/removed.
    ClearStarted {
        rows: Vec<usize>,
    },
    /// Rows removed. `cells` are the removed blocks (for particles).
    LinesCleared {
        count: u32,
        points: u32,
        label: String,
        cells: Vec<(i32, i32, Kind)>,
    },
    LevelUp(u32),
    Hold,
    Spawned,
    GameOver,
    Paused(bool),
    Restarted,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    Playing,
    /// Line-clear animation; timer counts up to [`CLEAR_DURATION`].
    Clearing(f32),
    /// Seconds since game over (drives the game-over animation).
    GameOver(f32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Active {
    pub kind: Kind,
    pub rotation: u8,
    pub x: i32,
    pub y: i32,
}

impl Active {
    pub fn cells(&self) -> [(i32, i32); 4] {
        self.kind
            .cells(self.rotation)
            .map(|(cx, cy)| (self.x + cx, self.y + cy))
    }
}

/// Per-run statistics for the results card.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stats {
    /// Seconds of actual play (paused time and the game-over screen don't count).
    pub time: f32,
    /// Pieces locked into the stack.
    pub pieces: u32,
    /// 4-line clears.
    pub quads: u32,
    /// Longest combo, as displayed (a chain of N clears shows as combo N-1).
    pub best_combo: u32,
}

pub struct Game {
    pub board: Board,
    bag: Bag,
    pub active: Active,
    pub queue: VecDeque<Kind>,
    pub hold: Option<Kind>,
    pub hold_used: bool,
    pub score: u32,
    pub high_score: u32,
    pub level: u32,
    pub lines: u32,
    /// Consecutive clearing locks (C++ `comboCount_`). Display value is `combo - 1`.
    pub combo: u32,
    pub back_to_back: bool,
    pub phase: Phase,
    pub paused: bool,
    pub pending_rows: Vec<usize>,
    pub stats: Stats,
    gravity_acc: f32,
    lock_timer: f32,
    lock_resets: u32,
    lowest_y: i32,
    events: Vec<Event>,
}

impl Game {
    pub fn new(seed: u64, high_score: u32) -> Self {
        let mut bag = Bag::new(seed);
        let first = bag.next();
        let mut g = Self {
            board: Board::new(),
            bag,
            active: Active {
                kind: first,
                rotation: 0,
                x: SPAWN_X,
                y: 0,
            },
            queue: VecDeque::new(),
            hold: None,
            hold_used: false,
            score: 0,
            high_score,
            level: 1,
            lines: 0,
            combo: 0,
            back_to_back: false,
            phase: Phase::Playing,
            paused: false,
            pending_rows: Vec::new(),
            stats: Stats::default(),
            gravity_acc: 0.0,
            lock_timer: 0.0,
            lock_resets: 0,
            lowest_y: 0,
            events: Vec::new(),
        };
        g.reset_with_first(first);
        g
    }

    fn reset_with_first(&mut self, first: Kind) {
        self.board.reset();
        self.queue.clear();
        while self.queue.len() < NEXT_PREVIEWS {
            let k = self.bag.next();
            self.queue.push_back(k);
        }
        self.hold = None;
        self.hold_used = false;
        self.score = 0;
        self.level = 1;
        self.lines = 0;
        self.combo = 0;
        self.back_to_back = false;
        self.phase = Phase::Playing;
        self.paused = false;
        self.pending_rows.clear();
        self.stats = Stats::default();
        self.spawn(first);
    }

    pub fn restart(&mut self) {
        self.update_high_score();
        let first = self.bag.next();
        self.reset_with_first(first);
        self.events.push(Event::Restarted);
    }

    /// Drain events produced since the last call.
    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    pub fn is_over(&self) -> bool {
        matches!(self.phase, Phase::GameOver(_))
    }

    /// Gravity interval in seconds — same curve as the C++ `dropIntervalMs()`.
    pub fn gravity_interval(&self) -> f32 {
        let ms = 700i32 - (self.level as i32 - 1) * 60;
        ms.max(100) as f32 / 1000.0
    }

    pub fn ghost_y(&self) -> i32 {
        let a = self.active;
        let mut y = a.y;
        while self.board.can_place(a.kind, a.rotation, a.x, y + 1) {
            y += 1;
        }
        y
    }

    /// Fraction of lock delay elapsed while grounded (0..1), for rendering.
    pub fn lock_progress(&self) -> f32 {
        (self.lock_timer / LOCK_DELAY).clamp(0.0, 1.0)
    }

    pub fn update(&mut self, dt: f32, input: &Input) {
        for &action in &input.actions {
            match action {
                Action::TogglePause if !self.is_over() => {
                    self.paused = !self.paused;
                    self.events.push(Event::Paused(self.paused));
                }
                Action::Restart if self.is_over() || self.paused => self.restart(),
                _ => {}
            }
        }

        if self.paused {
            return;
        }

        match self.phase {
            Phase::GameOver(t) => {
                self.phase = Phase::GameOver(t + dt);
            }
            Phase::Clearing(t) => {
                self.stats.time += dt;
                let t = t + dt;
                if t >= CLEAR_DURATION {
                    self.finish_line_clear();
                } else {
                    self.phase = Phase::Clearing(t);
                }
            }
            Phase::Playing => {
                self.stats.time += dt;
                self.update_playing(dt, input);
            }
        }
    }

    fn update_playing(&mut self, dt: f32, input: &Input) {
        for &action in &input.actions {
            if self.phase != Phase::Playing {
                return;
            }
            match action {
                Action::MoveLeft => self.try_move(-1),
                Action::MoveRight => self.try_move(1),
                Action::RotateCw => self.try_rotate(true),
                Action::RotateCcw => self.try_rotate(false),
                Action::HardDrop => self.hard_drop(),
                Action::Hold => self.do_hold(),
                Action::TogglePause | Action::Restart => {}
            }
        }
        if self.phase != Phase::Playing {
            return;
        }

        // Gravity
        let mut interval = self.gravity_interval();
        if input.soft_drop {
            interval /= SOFT_DROP_FACTOR;
            // Don't spend time banked at normal speed all at once when Down is pressed.
            self.gravity_acc = self.gravity_acc.min(interval);
        }
        self.gravity_acc += dt;
        while self.gravity_acc >= interval {
            if self.on_ground() {
                self.gravity_acc = 0.0;
                break;
            }
            self.gravity_acc -= interval;
            self.active.y += 1;
            self.note_descent();
            if input.soft_drop {
                self.score += SOFT_DROP_POINTS_PER_CELL;
                self.update_high_score();
            }
        }

        // Lock delay. The timer only runs while grounded and is only reset by a manipulation
        // (within the reset budget) or by reaching a new lowest row. Being briefly airborne
        // doesn't reset it, otherwise rotating in place could stall forever.
        if self.on_ground() {
            self.lock_timer += dt;
            if self.lock_timer >= LOCK_DELAY {
                self.lock_active();
            }
        }
    }

    fn on_ground(&self) -> bool {
        let a = self.active;
        !self.board.can_place(a.kind, a.rotation, a.x, a.y + 1)
    }

    /// Reaching a new lowest row refreshes the reset budget (guideline behaviour).
    fn note_descent(&mut self) {
        if self.active.y > self.lowest_y {
            self.lowest_y = self.active.y;
            self.lock_resets = 0;
            self.lock_timer = 0.0;
        }
    }

    fn after_successful_manipulation(&mut self) {
        if self.lock_resets < MAX_LOCK_RESETS {
            self.lock_resets += 1;
            self.lock_timer = 0.0;
        }
    }

    fn try_move(&mut self, dx: i32) {
        let a = self.active;
        if self.board.can_place(a.kind, a.rotation, a.x + dx, a.y) {
            self.active.x += dx;
            self.after_successful_manipulation();
            self.events.push(Event::Moved);
        }
    }

    fn try_rotate(&mut self, clockwise: bool) {
        let a = self.active;
        let to = if clockwise {
            (a.rotation + 1) % 4
        } else {
            (a.rotation + 3) % 4
        };
        for (kx, ky) in kicks(a.kind, a.rotation, clockwise) {
            if self.board.can_place(a.kind, to, a.x + kx, a.y + ky) {
                self.active.rotation = to;
                self.active.x += kx;
                self.active.y += ky;
                self.note_descent();
                self.after_successful_manipulation();
                self.events.push(Event::Rotated);
                return;
            }
        }
    }

    fn hard_drop(&mut self) {
        let target = self.ghost_y();
        let distance = target - self.active.y;
        self.active.y = target;
        self.score += 2 * distance as u32;
        self.update_high_score();
        self.events.push(Event::HardDrop {
            kind: self.active.kind,
            cells: self.active.cells(),
            distance,
        });
        self.lock_active();
    }

    fn do_hold(&mut self) {
        if self.hold_used {
            return;
        }
        let current = self.active.kind;
        let next = match self.hold.replace(current) {
            Some(k) => k,
            None => self.pop_queue(),
        };
        self.hold_used = true;
        self.events.push(Event::Hold);
        self.spawn(next);
    }

    fn pop_queue(&mut self) -> Kind {
        let k = self.queue.pop_front().expect("queue is always full");
        let refill = self.bag.next();
        self.queue.push_back(refill);
        k
    }

    fn spawn(&mut self, kind: Kind) {
        self.active = Active {
            kind,
            rotation: 0,
            x: SPAWN_X,
            y: 0,
        };
        self.gravity_acc = 0.0;
        self.lock_timer = 0.0;
        self.lock_resets = 0;
        if !self.board.can_place(kind, 0, SPAWN_X, 0) {
            self.game_over();
            return;
        }
        // Guideline: drop one row immediately so the piece pokes into the visible field.
        if self.board.can_place(kind, 0, SPAWN_X, 1) {
            self.active.y = 1;
        }
        self.lowest_y = self.active.y;
        self.events.push(Event::Spawned);
    }

    fn game_over(&mut self) {
        self.update_high_score();
        self.phase = Phase::GameOver(0.0);
        self.events.push(Event::GameOver);
    }

    fn lock_active(&mut self) {
        let a = self.active;
        self.board.lock_piece(a.kind, a.rotation, a.x, a.y);
        self.events.push(Event::Locked {
            kind: a.kind,
            cells: a.cells(),
        });
        self.hold_used = false;
        self.stats.pieces += 1;

        // Lock-out: the whole piece is above the visible field.
        if a.cells().iter().all(|&(_, y)| y < HIDDEN_ROWS as i32) {
            self.game_over();
            return;
        }

        self.pending_rows = self.board.full_rows();
        if !self.pending_rows.is_empty() {
            self.phase = Phase::Clearing(0.0);
            self.events.push(Event::ClearStarted {
                rows: self.pending_rows.clone(),
            });
            return;
        }

        self.combo = 0;
        self.back_to_back = false;
        let next = self.pop_queue();
        self.spawn(next);
    }

    /// Port of C++ `finishLineClearAnimation()`.
    fn finish_line_clear(&mut self) {
        let rows = std::mem::take(&mut self.pending_rows);
        let mut cells = Vec::new();
        for &y in &rows {
            for (x, c) in self.board.row(y).iter().enumerate() {
                if let Some(k) = c {
                    cells.push((x as i32, y as i32, *k));
                }
            }
        }
        self.board.clear_rows(&rows);
        self.phase = Phase::Playing;

        let cleared = rows.len() as u32;
        self.lines += cleared;

        let was_b2b = self.back_to_back;
        let is_quad = cleared == 4;
        let mut points = LINE_SCORES[cleared.min(4) as usize] * self.level;
        if is_quad && was_b2b {
            points += points / 2;
        }

        self.combo += 1;
        if self.combo > 1 {
            points += COMBO_BONUS_PER_CHAIN * (self.combo - 1) * self.level;
        }
        self.back_to_back = is_quad;
        if is_quad {
            self.stats.quads += 1;
        }
        self.stats.best_combo = self.stats.best_combo.max(self.combo - 1);

        self.score += points;
        self.update_high_score();
        let old_level = self.level;
        self.level = 1 + self.lines / 10;

        let label = if is_quad {
            let mut s = String::from(if was_b2b {
                "BACK-TO-BACK QUAD!"
            } else {
                "QUAD!"
            });
            if self.combo > 1 {
                s.push_str(" + COMBO!");
            }
            s
        } else if self.combo > 1 {
            format!("COMBO x{}", self.combo - 1)
        } else {
            match cleared {
                2 => "DOUBLE!".into(),
                3 => "TRIPLE!".into(),
                _ => "LINE CLEAR!".into(),
            }
        };

        self.events.push(Event::LinesCleared {
            count: cleared,
            points,
            label,
            cells,
        });
        if self.level > old_level {
            self.events.push(Event::LevelUp(self.level));
        }

        let next = self.pop_queue();
        self.spawn(next);
    }

    fn update_high_score(&mut self) {
        if self.score > self.high_score {
            self.high_score = self.score;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::board::{HEIGHT, WIDTH};

    const BOTTOM: i32 = HEIGHT as i32 - 1;

    fn game() -> Game {
        Game::new(42, 0)
    }

    fn step(g: &mut Game, dt: f32, actions: &[Action]) {
        g.update(
            dt,
            &Input {
                actions: actions.to_vec(),
                soft_drop: false,
            },
        );
    }

    fn set_active(g: &mut Game, kind: Kind, rotation: u8, x: i32, y: i32) {
        g.active = Active {
            kind,
            rotation,
            x,
            y,
        };
        g.lowest_y = y;
        g.lock_timer = 0.0;
        g.lock_resets = 0;
        g.gravity_acc = 0.0;
    }

    /// Fill the bottom `n` rows completely except column `gap`.
    fn fill_bottom_except(g: &mut Game, n: i32, gap: i32) {
        for y in (BOTTOM - n + 1)..=BOTTOM {
            for x in 0..WIDTH as i32 {
                if x != gap {
                    g.board.set(x, y, Some(Kind::O));
                }
            }
        }
    }

    fn finish_clear(g: &mut Game) {
        step(g, CLEAR_DURATION + 0.01, &[]);
        assert_eq!(g.phase, Phase::Playing);
    }

    /// Drop a vertical I into column `gap` (I rotation 1 occupies box column 2).
    fn drop_vertical_i(g: &mut Game, gap: i32) {
        set_active(g, Kind::I, 1, gap - 2, 2);
        step(g, 0.0, &[Action::HardDrop]);
    }

    #[test]
    fn single_at_level_one_scores_100() {
        let mut g = game();
        fill_bottom_except(&mut g, 1, 9);
        drop_vertical_i(&mut g, 9);
        let drop_pts = g.score;
        finish_clear(&mut g);
        assert_eq!(g.score - drop_pts, 100);
        assert_eq!(g.lines, 1);
    }

    #[test]
    fn quad_then_back_to_back_quad() {
        let mut g = game();
        fill_bottom_except(&mut g, 4, 0);
        drop_vertical_i(&mut g, 0);
        let before = g.score;
        let ev = g.take_events();
        assert!(ev
            .iter()
            .any(|e| matches!(e, Event::ClearStarted { rows } if rows.len() == 4)));
        finish_clear(&mut g);
        assert_eq!(g.score - before, 800);
        assert!(g.back_to_back);

        fill_bottom_except(&mut g, 4, 0);
        drop_vertical_i(&mut g, 0);
        let before = g.score;
        finish_clear(&mut g);
        // 800 * 1.5 = 1200, plus combo bonus 50 * 1 * level(1) since it chained.
        assert_eq!(g.score - before, 1200 + 50);
        let ev = g.take_events();
        assert!(ev.iter().any(
            |e| matches!(e, Event::LinesCleared { label, .. } if label.starts_with("BACK-TO-BACK QUAD!"))
        ));
    }

    #[test]
    fn combo_bonus_and_reset_on_non_clearing_lock() {
        let mut g = game();
        fill_bottom_except(&mut g, 1, 9);
        drop_vertical_i(&mut g, 9); // vertical I clears 1 row, leaves 3 cells in column 9
        finish_clear(&mut g);
        assert_eq!(g.combo, 1);
        // Start from an empty board and clear another single row.
        g.board.clear_rows(&(0..HEIGHT).collect::<Vec<_>>());
        fill_bottom_except(&mut g, 1, 9);
        drop_vertical_i(&mut g, 9);
        let before = g.score;
        finish_clear(&mut g);
        assert_eq!(g.combo, 2);
        assert_eq!(g.score - before, 100 + 50);

        // Non-clearing lock resets combo and b2b.
        g.back_to_back = true;
        g.board.clear_rows(&(0..HEIGHT).collect::<Vec<_>>());
        set_active(&mut g, Kind::O, 0, 3, 5);
        step(&mut g, 0.0, &[Action::HardDrop]);
        assert_eq!(g.combo, 0);
        assert!(!g.back_to_back);
    }

    #[test]
    fn hard_drop_scores_two_per_cell() {
        let mut g = game();
        set_active(&mut g, Kind::O, 0, 3, 2);
        // O occupies box rows 0..1 so it lands with y = BOTTOM - 1.
        let distance = BOTTOM - 1 - 2;
        step(&mut g, 0.0, &[Action::HardDrop]);
        assert_eq!(g.score, 2 * distance as u32);
    }

    #[test]
    fn level_up_every_ten_lines_and_gravity_curve() {
        let mut g = game();
        assert!((g.gravity_interval() - 0.7).abs() < 1e-6);
        g.lines = 9;
        fill_bottom_except(&mut g, 1, 9);
        drop_vertical_i(&mut g, 9);
        finish_clear(&mut g);
        assert_eq!(g.level, 2);
        assert!(g.take_events().contains(&Event::LevelUp(2)));
        assert!((g.gravity_interval() - 0.64).abs() < 1e-6);
        g.level = 20;
        assert!((g.gravity_interval() - 0.1).abs() < 1e-6);
    }

    #[test]
    fn lock_delay_and_reset_cap() {
        let mut g = game();
        set_active(&mut g, Kind::O, 0, 0, BOTTOM - 1);
        // Grounded: 0.4s isn't enough to lock.
        step(&mut g, 0.4, &[]);
        assert_eq!(g.active.kind, Kind::O);
        assert!(g.board.get(1, BOTTOM).is_none());
        // Moving resets the timer.
        step(&mut g, 0.0, &[Action::MoveRight]);
        step(&mut g, 0.4, &[]);
        assert!(
            g.board.get(2, BOTTOM).is_none(),
            "should not have locked yet"
        );
        // Use up the remaining resets (1 used above).
        for i in 0..14 {
            let a = if i % 2 == 0 {
                Action::MoveLeft
            } else {
                Action::MoveRight
            };
            step(&mut g, 0.0, &[a]);
        }
        assert_eq!(g.lock_resets, MAX_LOCK_RESETS);
        step(&mut g, 0.4, &[]);
        // 16th manipulation does not reset the timer, so the next 0.1s locks it.
        step(&mut g, 0.0, &[Action::MoveRight]);
        step(&mut g, 0.11, &[]);
        assert!(
            g.board.row(BOTTOM as usize).iter().any(Option::is_some),
            "piece should be locked"
        );
    }

    #[test]
    fn hold_only_once_per_piece() {
        let mut g = game();
        let first = g.active.kind;
        let next = g.queue[0];
        step(&mut g, 0.0, &[Action::Hold]);
        assert_eq!(g.hold, Some(first));
        assert_eq!(g.active.kind, next);
        step(&mut g, 0.0, &[Action::Hold]);
        assert_eq!(g.hold, Some(first), "second hold ignored");
        assert_eq!(g.active.kind, next);
        // After a lock, hold works again and swaps the held piece back in.
        step(&mut g, 0.0, &[Action::HardDrop]);
        let current = g.active.kind;
        step(&mut g, 0.0, &[Action::Hold]);
        assert_eq!(g.active.kind, first);
        assert_eq!(g.hold, Some(current));
    }

    #[test]
    fn pause_freezes_gravity_and_lock() {
        let mut g = game();
        let y = g.active.y;
        step(&mut g, 0.0, &[Action::TogglePause]);
        assert!(g.paused);
        step(&mut g, 10.0, &[Action::HardDrop, Action::MoveLeft]);
        assert_eq!(g.active.y, y);
        assert_eq!(g.score, 0);
        step(&mut g, 0.0, &[Action::TogglePause]);
        step(&mut g, 0.71, &[]);
        assert_eq!(g.active.y, y + 1);
    }

    #[test]
    fn blocked_spawn_is_game_over() {
        let mut g = game();
        for x in 0..WIDTH as i32 {
            for y in 0..4 {
                if x != 0 {
                    g.board.set(x, y, Some(Kind::Z));
                }
            }
        }
        set_active(&mut g, Kind::I, 1, -2, 0);
        step(&mut g, 0.0, &[Action::HardDrop]);
        assert!(g.is_over());
        assert!(g.take_events().contains(&Event::GameOver));
        step(&mut g, 0.0, &[Action::Restart]);
        assert!(!g.is_over());
        assert_eq!(g.score, 0);
    }

    #[test]
    fn i_piece_wall_kick_off_left_wall() {
        let mut g = game();
        // Vertical I (state L = 3, box column 1) hugging the left wall: x + 1 == 0.
        set_active(&mut g, Kind::I, 3, -1, 10);
        // L -> 0 clockwise: kick #1 (0,0) would put cells at x=-1..2 → blocked; kick #2 is (+1, 0).
        step(&mut g, 0.0, &[Action::RotateCw]);
        assert_eq!(g.active.rotation, 0);
        assert_eq!(g.active.x, 0);
        assert_eq!(g.active.y, 10);
    }

    #[test]
    fn t_kick_uses_y_down_offsets() {
        let mut g = game();
        // T in state 0 at (4, 10): cells (5,10) (4,11) (5,11) (6,11).
        set_active(&mut g, Kind::T, 0, 4, 10);
        // Block the plain rotation (0->R adds (5,12)) and kick #2 (-1,0) which needs (4,12).
        g.board.set(5, 12, Some(Kind::O));
        g.board.set(4, 12, Some(Kind::O));
        // Kick #3 is published (-1,+1) = left and UP; on the board that's (-1,-1).
        step(&mut g, 0.0, &[Action::RotateCw]);
        assert_eq!(g.active.rotation, 1);
        assert_eq!((g.active.x, g.active.y), (3, 9));
    }

    #[test]
    fn o_never_moves_on_rotate() {
        let mut g = game();
        set_active(&mut g, Kind::O, 0, 3, 10);
        step(
            &mut g,
            0.0,
            &[Action::RotateCw, Action::RotateCcw, Action::RotateCw],
        );
        assert_eq!((g.active.x, g.active.y), (3, 10));
    }

    #[test]
    fn spawns_into_visible_field_and_queue_is_full() {
        let g = game();
        assert_eq!(g.queue.len(), NEXT_PREVIEWS);
        assert_eq!(g.active.y, 1);
    }

    #[test]
    fn soft_drop_does_not_spend_banked_gravity() {
        let mut g = game();
        step(&mut g, 0.5, &[]); // bank 0.5s at normal speed (interval 0.7s)
        let y = g.active.y;
        g.update(
            0.016,
            &Input {
                actions: vec![],
                soft_drop: true,
            },
        );
        assert!(
            g.active.y - y <= 1,
            "moved {} rows in one frame",
            g.active.y - y
        );
    }

    #[test]
    fn soft_drop_scores_one_per_cell() {
        let mut g = game();
        let soft = Input {
            actions: vec![],
            soft_drop: true,
        };
        let y = g.active.y;
        // Soft-drop interval at level 1 is 0.7 / 20 = 0.035s; take a few steps short of the floor.
        for _ in 0..5 {
            g.update(0.035, &soft);
        }
        let fallen = (g.active.y - y) as u32;
        assert!(fallen > 0);
        assert_eq!(g.score, fallen);

        // Normal gravity scores nothing.
        let before = g.score;
        step(&mut g, 0.7, &[]);
        assert_eq!(g.score, before);
    }

    #[test]
    fn rotating_in_place_cannot_stall_forever() {
        let mut g = game();
        set_active(&mut g, Kind::T, 0, 3, BOTTOM - 1);
        g.take_events();
        let mut locked = false;
        for _ in 0..400 {
            step(&mut g, 0.05, &[Action::RotateCw]);
            if g.take_events()
                .iter()
                .any(|e| matches!(e, Event::Locked { .. }))
            {
                locked = true;
                break;
            }
        }
        assert!(locked, "piece should lock once the reset budget runs out");
    }

    #[test]
    fn stats_track_the_run_and_reset_on_restart() {
        let mut g = game();
        step(&mut g, 0.3, &[]);
        step(&mut g, 0.0, &[Action::TogglePause]);
        step(&mut g, 5.0, &[]); // paused time doesn't count
        step(&mut g, 0.0, &[Action::TogglePause]);
        assert!((g.stats.time - 0.3).abs() < 1e-4);

        // Quad, then a chained single: 2 pieces, 1 quad, best combo 1.
        fill_bottom_except(&mut g, 4, 0);
        drop_vertical_i(&mut g, 0);
        finish_clear(&mut g);
        fill_bottom_except(&mut g, 1, 9);
        drop_vertical_i(&mut g, 9);
        finish_clear(&mut g);
        assert_eq!(g.stats.pieces, 2);
        assert_eq!(g.stats.quads, 1);
        assert_eq!(g.stats.best_combo, 1);

        // A non-clearing lock ends the chain but keeps the best.
        set_active(&mut g, Kind::O, 0, 3, 5);
        step(&mut g, 0.0, &[Action::HardDrop]);
        assert_eq!(g.combo, 0);
        assert_eq!(g.stats.best_combo, 1);
        assert_eq!(g.stats.pieces, 3);

        step(&mut g, 0.0, &[Action::TogglePause]);
        step(&mut g, 0.0, &[Action::Restart]);
        assert_eq!(g.stats, Stats::default());
    }
}
