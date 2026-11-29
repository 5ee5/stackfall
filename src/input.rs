//! Keyboard → [`core::Input`], including DAS/ARR auto-repeat for sideways movement.

use macroquad::prelude::*;

use crate::core::{Action, Input};

pub const DAS: f32 = 0.170;
pub const ARR: f32 = 0.050;

/// Delayed auto shift for one axis. Pure logic so it can be tested without a window.
#[derive(Default)]
pub struct AutoShift {
    /// -1 left, 1 right, 0 none. Last-pressed direction wins.
    dir: i32,
    held_for: f32,
    repeat_acc: f32,
}

impl AutoShift {
    /// Returns how many cells to move this frame (negative = left).
    pub fn update(
        &mut self,
        dt: f32,
        left_down: bool,
        right_down: bool,
        left_pressed: bool,
        right_pressed: bool,
    ) -> i32 {
        let mut moves = 0;
        if left_pressed || right_pressed {
            self.dir = if right_pressed && !left_pressed {
                1
            } else {
                -1
            };
            self.held_for = 0.0;
            self.repeat_acc = 0.0;
            moves += self.dir;
        } else if (self.dir == -1 && !left_down) || (self.dir == 1 && !right_down) {
            // Released the active direction: fall back to the other one if still held.
            self.dir = match (left_down, right_down) {
                (true, false) => -1,
                (false, true) => 1,
                _ => 0,
            };
            self.held_for = 0.0;
            self.repeat_acc = 0.0;
            return 0;
        } else if self.dir != 0 {
            self.held_for += dt;
            if self.held_for >= DAS {
                self.repeat_acc += dt;
                while self.repeat_acc >= ARR {
                    self.repeat_acc -= ARR;
                    moves += self.dir;
                }
            }
        }
        moves
    }
}

#[derive(Default)]
pub struct Controls {
    shift: AutoShift,
}

impl Controls {
    pub fn poll(&mut self, dt: f32) -> Input {
        let mut actions = Vec::new();
        let pressed = |keys: &[KeyCode]| keys.iter().any(|&k| is_key_pressed(k));

        if pressed(&[KeyCode::P, KeyCode::Escape]) {
            actions.push(Action::TogglePause);
        }
        if pressed(&[KeyCode::R]) {
            actions.push(Action::Restart);
        }
        if pressed(&[KeyCode::C, KeyCode::LeftShift, KeyCode::RightShift]) {
            actions.push(Action::Hold);
        }
        if pressed(&[KeyCode::Up, KeyCode::X]) {
            actions.push(Action::RotateCw);
        }
        if pressed(&[KeyCode::Z, KeyCode::LeftControl, KeyCode::RightControl]) {
            actions.push(Action::RotateCcw);
        }

        let moves = self.shift.update(
            dt,
            is_key_down(KeyCode::Left),
            is_key_down(KeyCode::Right),
            is_key_pressed(KeyCode::Left),
            is_key_pressed(KeyCode::Right),
        );
        let step = if moves < 0 {
            Action::MoveLeft
        } else {
            Action::MoveRight
        };
        actions.extend(std::iter::repeat_n(step, moves.unsigned_abs() as usize));

        // Hard drop last, so a same-frame move/rotate applies first.
        if pressed(&[KeyCode::Space]) {
            actions.push(Action::HardDrop);
        }

        Input {
            actions,
            soft_drop: is_key_down(KeyCode::Down),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn das_then_arr() {
        let mut s = AutoShift::default();
        assert_eq!(s.update(0.016, true, false, true, false), -1);
        // Held, but before DAS: no moves.
        assert_eq!(s.update(0.15, true, false, false, false), 0);
        // Crossing DAS starts the repeat clock; 0.1s more = 2 ARR steps.
        assert_eq!(s.update(0.02, true, false, false, false), 0);
        assert_eq!(s.update(0.1, true, false, false, false), -2);
        // Pressing right while left is held: right wins immediately.
        assert_eq!(s.update(0.016, true, true, false, true), 1);
        // Release right: back to left, which restarts its DAS.
        assert_eq!(s.update(0.016, true, false, false, false), 0);
        assert_eq!(s.update(0.1, true, false, false, false), 0);
    }
}
