//! Player input. `keyboard` maps keys with DAS/ARR auto-repeat, and `touch` turns one
//! finger's drags, flicks and taps into gestures. `Controls` merges both into the game's
//! `Input` and answers the screens' questions, so they don't care which the player used.

mod keyboard;
mod touch;

use macroquad::input::utils::{register_input_subscriber, repeat_all_miniquad_input};
use macroquad::math::Rect;
use macroquad::miniquad::{EventHandler, TouchPhase};
use macroquad::prelude::{get_time, is_key_pressed, vec2, KeyCode, Vec2};

use crate::core::{Action, Input};
use crate::platform;

use keyboard::Keyboard;
use touch::{Gesture, Phase, Touch};

/// Every touch event since the last frame, in order. macroquad's `touches()` keeps only
/// each finger's latest state, so a finger that lands and moves within one frame would be
/// measured from where it had got to, and a quick flick could lose most of its travel.
#[derive(Default)]
struct TouchLog(Vec<(u64, Phase, Vec2)>);

impl EventHandler for TouchLog {
    fn update(&mut self) {}
    fn draw(&mut self) {}

    fn touch_event(&mut self, phase: TouchPhase, id: u64, x: f32, y: f32) {
        let phase = match phase {
            TouchPhase::Started => Phase::Started,
            TouchPhase::Moved => Phase::Moved,
            TouchPhase::Ended => Phase::Ended,
            TouchPhase::Cancelled => Phase::Cancelled,
        };
        self.0.push((id, phase, vec2(x, y)));
    }
}

/// Where the screens' touch targets are this frame, from the layout.
#[derive(Clone, Copy, Default)]
pub struct Targets {
    /// The hold's cell width: a finger moves the piece a column per cell it travels.
    pub column: f32,
    /// The pause button, while it's shown.
    pub pause: Option<Rect>,
    /// The screen's middle: a tap right of it rotates clockwise, left of it back.
    pub middle_x: f32,
}

pub struct Controls {
    keys: Keyboard,
    touch: Touch,
    /// macroquad's id for replaying input events to us, on touch devices only: events
    /// queue for every subscriber until it reads them.
    subscriber: Option<usize>,
    log: TouchLog,
    gestures: Vec<Gesture>,
}

impl Controls {
    pub fn new() -> Self {
        Self {
            keys: Keyboard::default(),
            touch: Touch::new(platform::touch_px_per_dp()),
            subscriber: platform::is_touch_device().then(register_input_subscriber),
            log: TouchLog::default(),
            gestures: Vec::new(),
        }
    }

    /// Read this frame's touches. Call once a frame, before asking anything else.
    pub fn poll(&mut self, targets: Targets) {
        self.gestures.clear();
        let Some(subscriber) = self.subscriber else {
            return;
        };
        repeat_all_miniquad_input(&mut self.log, subscriber);
        let now = get_time();
        for (id, phase, at) in self.log.0.drain(..) {
            self.touch
                .feed(id, phase, at, now, targets.column, &mut self.gestures);
        }
    }

    /// Where this frame's tap began and ended, if there was one.
    fn tap(&self) -> Option<(Vec2, Vec2)> {
        self.gestures.iter().find_map(|g| match *g {
            Gesture::Tap { start, end } => Some((start, end)),
            _ => None,
        })
    }

    /// A tap anywhere.
    pub fn tapped(&self) -> bool {
        self.tap().is_some()
    }

    /// Android's back button. It does what Esc does.
    pub fn back(&self) -> bool {
        is_key_pressed(KeyCode::Back)
    }

    /// Enter, Space or a tap: start from the title screen.
    pub fn start(&self) -> bool {
        let keys = [KeyCode::Enter, KeyCode::KpEnter, KeyCode::Space];
        keys.iter().any(|&k| is_key_pressed(k)) || self.tapped()
    }

    /// This frame's game input: keys first, then gestures in the order made.
    pub fn game_input(&mut self, dt: f32, targets: Targets) -> Input {
        let mut input = self.keys.poll(dt);
        if self.back() {
            input.actions.push(Action::TogglePause);
        }
        for g in &self.gestures {
            input.actions.push(match *g {
                Gesture::Step(d) if d < 0 => Action::MoveLeft,
                Gesture::Step(_) => Action::MoveRight,
                Gesture::FlickDown => Action::HardDrop,
                Gesture::FlickUp => Action::Hold,
                Gesture::Tap { start, end } => {
                    if targets
                        .pause
                        .is_some_and(|r| r.contains(start) && r.contains(end))
                    {
                        Action::TogglePause
                    } else if start.x >= targets.middle_x {
                        Action::RotateCw
                    } else {
                        Action::RotateCcw
                    }
                }
            });
        }
        input.soft_drop |= self.touch.soft_drop();
        input
    }
}
