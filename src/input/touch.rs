//! Touches to gestures. This is pure: touch positions and times go in and gestures come
//! out, so it's tested without a window. `mod.rs` feeds it macroquad's touch events once
//! a frame.
//!
//! One finger steers. Sideways the piece follows it: the piece is moved to keep it the
//! same number of columns from where it started as the finger is, to the nearest column. Dragged down and held, it soft-drops. A fast
//! flick down hard-drops and a fast flick up holds; either ends the touch's part in the
//! game until the finger lifts. A touch that barely moves and lifts quickly is a tap.
//!
//! Distances are in dp (Android's density-independent pixels, about 1/160 inch) and
//! converted with the screen's density, except the column step, which is the hold's
//! own cell width.

use std::collections::VecDeque;

use macroquad::math::Vec2;

/// A flick is at least this far, in dp, along the vertical...
pub const FLICK_DP: f32 = 48.0;
/// ...within this many seconds: 480 dp/s or faster.
pub const FLICK_WINDOW: f32 = 0.10;
/// A drag down this far, in dp from where the finger landed, soft-drops while it's held.
pub const SOFT_DROP_DP: f32 = 24.0;
/// How far past the halfway point between columns, as a fraction of a column, the finger
/// must go to move the piece. It stops a finger resting near a boundary from jittering.
pub const STEP_HYSTERESIS: f32 = 0.15;
/// A touch that ends within this many dp of where it began, and within `TAP_TIME`,
/// without moving the piece, is a tap.
pub const TAP_SLOP_DP: f32 = 10.0;
pub const TAP_TIME: f32 = 0.30;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Started,
    Moved,
    Ended,
    Cancelled,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gesture {
    /// One column: -1 left, 1 right.
    Step(i32),
    FlickDown,
    FlickUp,
    /// Where the tap began and ended.
    Tap {
        start: Vec2,
        end: Vec2,
    },
}

/// The finger being followed.
struct Track {
    id: u64,
    /// Where and when it touched down.
    start: Vec2,
    start_t: f64,
    /// How many columns it has moved the piece, right positive.
    columns: i32,
    /// Recent positions, for telling a flick from a drag.
    recent: VecDeque<(f64, Vec2)>,
    /// It has moved the piece, so lifting it isn't a tap.
    stepped: bool,
    /// It has flicked; it does nothing more until it lifts.
    spent: bool,
}

impl Track {
    fn new(id: u64, at: Vec2, now: f64) -> Self {
        Self {
            id,
            start: at,
            start_t: now,
            columns: 0,
            recent: VecDeque::from([(now, at)]),
            stepped: false,
            spent: false,
        }
    }
}

/// Follows one finger at a time; others are ignored until it lifts.
pub struct Touch {
    px_per_dp: f32,
    track: Option<Track>,
}

impl Touch {
    pub fn new(px_per_dp: f32) -> Self {
        Self {
            px_per_dp,
            track: None,
        }
    }

    /// Forget the finger, as when the app is switched away from mid-touch.
    pub fn reset(&mut self) {
        self.track = None;
    }

    /// Whether the finger is dragged down far enough to soft-drop.
    pub fn soft_drop(&self) -> bool {
        self.track.as_ref().is_some_and(|t| {
            let d = t.recent.back().map_or(t.start, |r| r.1) - t.start;
            !t.spent && d.y >= SOFT_DROP_DP * self.px_per_dp && d.y > d.x.abs()
        })
    }

    /// One touch event at time `now` (seconds). `column` is the hold's cell width in touch
    /// pixels. Gestures it makes are pushed onto `out`. A start that went missing is
    /// tolerated: a move with no start begins a track, and an end with no start is a tap.
    pub fn feed(
        &mut self,
        id: u64,
        phase: Phase,
        at: Vec2,
        now: f64,
        column: f32,
        out: &mut Vec<Gesture>,
    ) {
        match phase {
            Phase::Started | Phase::Moved if self.track.is_none() => {
                self.track = Some(Track::new(id, at, now));
            }
            Phase::Started => {}
            Phase::Moved => {
                if let Some(t) = self.track.as_mut().filter(|t| t.id == id) {
                    Self::follow(t, at, now, column, self.px_per_dp, out);
                }
            }
            Phase::Ended => match self.track.take_if(|t| t.id == id) {
                Some(mut t) => {
                    Self::follow(&mut t, at, now, column, self.px_per_dp, out);
                    let still = at.distance(t.start) <= TAP_SLOP_DP * self.px_per_dp;
                    let quick = now - t.start_t <= TAP_TIME as f64;
                    if !t.spent && !t.stepped && still && quick {
                        out.push(Gesture::Tap {
                            start: t.start,
                            end: at,
                        });
                    }
                }
                None if self.track.is_none() => out.push(Gesture::Tap { start: at, end: at }),
                None => {}
            },
            Phase::Cancelled => {
                self.track.take_if(|t| t.id == id);
            }
        }
    }

    fn follow(
        t: &mut Track,
        at: Vec2,
        now: f64,
        column: f32,
        px_per_dp: f32,
        out: &mut Vec<Gesture>,
    ) {
        t.recent.push_back((now, at));
        while t.recent.len() > 1 && t.recent[0].0 < now - FLICK_WINDOW as f64 {
            t.recent.pop_front();
        }
        if t.spent {
            return;
        }

        // A flick: far enough, fast enough and mostly vertical over the recent window.
        let d = at - t.recent[0].1;
        if d.y.abs() >= FLICK_DP * px_per_dp && d.y.abs() > d.x.abs() * 1.5 {
            out.push(if d.y > 0.0 {
                Gesture::FlickDown
            } else {
                Gesture::FlickUp
            });
            t.spent = true;
            return;
        }

        // Column steps, to the column nearest the finger's travel.
        let travel = (at.x - t.start.x) / column.max(1.0);
        while travel >= t.columns as f32 + 0.5 + STEP_HYSTERESIS {
            t.columns += 1;
            t.stepped = true;
            out.push(Gesture::Step(1));
        }
        while travel <= t.columns as f32 - 0.5 - STEP_HYSTERESIS {
            t.columns -= 1;
            t.stepped = true;
            out.push(Gesture::Step(-1));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use macroquad::math::vec2;

    /// A phone at density 2.625 (420 dpi), with 78 px cells.
    const DENSITY: f32 = 2.625;
    const COLUMN: f32 = 78.0;

    /// One finger: down at the first point, through the middle, up at the last, with
    /// `dt` seconds between events. Returns every gesture it made.
    fn path(points: &[Vec2], dt: f64) -> Vec<Gesture> {
        let mut touch = Touch::new(DENSITY);
        let mut out = Vec::new();
        let last = points.len() - 1;
        for (i, &at) in points.iter().enumerate() {
            let phase = match i {
                0 => Phase::Started,
                i if i == last => Phase::Ended,
                _ => Phase::Moved,
            };
            touch.feed(1, phase, at, i as f64 * dt, COLUMN, &mut out);
        }
        out
    }

    /// `n` evenly spaced points from `a` to `b`.
    fn line(a: Vec2, b: Vec2, n: usize) -> Vec<Vec2> {
        (0..=n)
            .map(|i| a + (b - a) * (i as f32 / n as f32))
            .collect()
    }

    const O: Vec2 = vec2(500.0, 1200.0);

    #[test]
    fn a_quick_still_touch_is_a_tap() {
        let out = path(&[O, O + vec2(4.0, 3.0)], 0.08);
        assert_eq!(
            out,
            [Gesture::Tap {
                start: O,
                end: O + vec2(4.0, 3.0)
            }]
        );
    }

    #[test]
    fn a_long_press_is_not_a_tap() {
        assert_eq!(path(&[O, O, O + vec2(2.0, 0.0)], 0.3), []);
    }

    #[test]
    fn a_tap_within_one_frame_still_counts() {
        let mut touch = Touch::new(DENSITY);
        let mut out = Vec::new();
        touch.feed(7, Phase::Ended, O, 0.0, COLUMN, &mut out);
        assert_eq!(out, [Gesture::Tap { start: O, end: O }]);
    }

    #[test]
    fn the_piece_follows_the_finger_a_column_at_a_time() {
        let mut points = line(O, O + vec2(COLUMN * 3.5, 0.0), 20);
        points.extend(line(
            O + vec2(COLUMN * 3.5, 0.0),
            O + vec2(COLUMN * 2.4, 0.0),
            10,
        ));
        // Three and a half columns right is three steps, and back to 2.4 is still three.
        // Back to 2.2 is past the hysteresis: one step back.
        points.extend(line(
            O + vec2(COLUMN * 2.4, 0.0),
            O + vec2(COLUMN * 2.2, 0.0),
            2,
        ));
        let out = path(&points, 0.05);
        let steps: Vec<_> = out
            .iter()
            .map(|g| match g {
                Gesture::Step(d) => *d,
                g => panic!("unexpected {g:?}"),
            })
            .collect();
        assert_eq!(steps, [1, 1, 1, -1]);
    }

    #[test]
    fn a_short_drift_moves_nothing() {
        // Past the tap slop but short of the step point, and slow.
        assert_eq!(path(&line(O, O + vec2(COLUMN * 0.6, 0.0), 8), 0.05), []);
        assert_eq!(
            path(&line(O, O + vec2(COLUMN * 0.7, 0.0), 8), 0.05),
            [Gesture::Step(1)]
        );
    }

    #[test]
    fn a_fast_flick_down_hard_drops_once() {
        // 300 px (114 dp) in 0.06 s, then the finger carries on down.
        let mut points = line(O, O + vec2(10.0, 300.0), 3);
        points.extend(line(O + vec2(10.0, 320.0), O + vec2(10.0, 700.0), 4));
        let out = path(&points, 0.02);
        assert_eq!(out, [Gesture::FlickDown]);
    }

    #[test]
    fn a_fast_flick_up_holds() {
        assert_eq!(
            path(&line(O, O - vec2(0.0, 300.0), 3), 0.02),
            [Gesture::FlickUp]
        );
    }

    #[test]
    fn a_slow_drag_down_soft_drops_but_does_not_hard_drop() {
        let mut touch = Touch::new(DENSITY);
        let mut out = Vec::new();
        touch.feed(1, Phase::Started, O, 0.0, COLUMN, &mut out);
        assert!(!touch.soft_drop());
        // 200 px over a second: 76 dp/s, far below a flick.
        for (i, at) in line(O, O + vec2(0.0, 200.0), 20)
            .into_iter()
            .enumerate()
            .skip(1)
        {
            touch.feed(1, Phase::Moved, at, i as f64 * 0.05, COLUMN, &mut out);
        }
        assert!(touch.soft_drop());
        touch.feed(
            1,
            Phase::Ended,
            O + vec2(0.0, 200.0),
            1.05,
            COLUMN,
            &mut out,
        );
        assert!(!touch.soft_drop());
        assert_eq!(out, []);
    }

    #[test]
    fn a_sideways_flick_is_steps_not_a_drop() {
        // 300 px is 3.85 columns, so the piece goes four columns over.
        let out = path(&line(O, O + vec2(300.0, 60.0), 3), 0.02);
        assert_eq!(out, [Gesture::Step(1); 4]);
    }

    #[test]
    fn move_then_flick_in_one_touch() {
        let mut points = line(O, O + vec2(COLUMN * 2.2, 0.0), 10);
        let turn = *points.last().unwrap();
        points.extend(line(turn, turn + vec2(0.0, 300.0), 3).into_iter().skip(1));
        // Slow sideways, then the last three moves come every 0.02 s.
        let mut touch = Touch::new(DENSITY);
        let mut out = Vec::new();
        let mut t = 0.0;
        for (i, &at) in points.iter().enumerate() {
            let phase = match i {
                0 => Phase::Started,
                i if i == points.len() - 1 => Phase::Ended,
                _ => Phase::Moved,
            };
            touch.feed(1, phase, at, t, COLUMN, &mut out);
            t += if i < 10 { 0.05 } else { 0.02 };
        }
        assert_eq!(
            out,
            [Gesture::Step(1), Gesture::Step(1), Gesture::FlickDown]
        );
    }

    #[test]
    fn a_flick_within_one_frame_still_counts() {
        // Every event of a quick flick can land in the same frame, with the same time.
        let mut touch = Touch::new(DENSITY);
        let mut out = Vec::new();
        touch.feed(1, Phase::Started, O, 1.0, COLUMN, &mut out);
        touch.feed(1, Phase::Moved, O + vec2(0.0, 150.0), 1.0, COLUMN, &mut out);
        touch.feed(1, Phase::Ended, O + vec2(0.0, 160.0), 1.0, COLUMN, &mut out);
        assert_eq!(out, [Gesture::FlickDown]);
    }

    #[test]
    fn a_second_finger_is_ignored() {
        let mut touch = Touch::new(DENSITY);
        let mut out = Vec::new();
        touch.feed(1, Phase::Started, O, 0.0, COLUMN, &mut out);
        touch.feed(
            2,
            Phase::Started,
            O + vec2(300.0, 0.0),
            0.01,
            COLUMN,
            &mut out,
        );
        touch.feed(
            2,
            Phase::Moved,
            O + vec2(600.0, 0.0),
            0.02,
            COLUMN,
            &mut out,
        );
        touch.feed(
            2,
            Phase::Ended,
            O + vec2(600.0, 0.0),
            0.03,
            COLUMN,
            &mut out,
        );
        touch.feed(1, Phase::Ended, O, 0.05, COLUMN, &mut out);
        assert_eq!(out, [Gesture::Tap { start: O, end: O }]);
    }

    #[test]
    fn a_cancelled_touch_does_nothing() {
        let mut touch = Touch::new(DENSITY);
        let mut out = Vec::new();
        touch.feed(1, Phase::Started, O, 0.0, COLUMN, &mut out);
        touch.feed(1, Phase::Cancelled, O, 0.05, COLUMN, &mut out);
        assert_eq!(out, []);
        assert!(!touch.soft_drop());
    }
}
