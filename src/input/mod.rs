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
/// Also notes when the app went into the background.
#[derive(Default)]
struct TouchLog {
    events: Vec<(u64, Phase, Vec2)>,
    minimized: bool,
}

impl EventHandler for TouchLog {
    fn update(&mut self) {}
    fn draw(&mut self) {}

    fn window_minimized_event(&mut self) {
        self.minimized = true;
    }

    fn touch_event(&mut self, phase: TouchPhase, id: u64, x: f32, y: f32) {
        let phase = match phase {
            TouchPhase::Started => Phase::Started,
            TouchPhase::Moved => Phase::Moved,
            TouchPhase::Ended => Phase::Ended,
            TouchPhase::Cancelled => Phase::Cancelled,
        };
        self.events.push((id, phase, vec2(x, y)));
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
    went_away: bool,
}

impl Controls {
    pub fn new() -> Self {
        Self {
            keys: Keyboard::default(),
            touch: Touch::new(platform::touch_px_per_dp()),
            subscriber: platform::is_touch_device().then(register_input_subscriber),
            log: TouchLog::default(),
            gestures: Vec::new(),
            went_away: false,
        }
    }

    /// Read this frame's touches. Call once a frame, before asking anything else.
    pub fn poll(&mut self, targets: Targets) {
        self.gestures.clear();
        self.went_away = false;
        let Some(subscriber) = self.subscriber else {
            return;
        };
        repeat_all_miniquad_input(&mut self.log, subscriber);
        if std::mem::take(&mut self.log.minimized) {
            // Android stopped us: drop the touch in progress, and the game should pause.
            self.went_away = true;
            self.touch.reset();
            self.log.events.clear();
            return;
        }
        let now = get_time();
        for (id, phase, at) in self.log.events.drain(..) {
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

    /// A tap that began and ended in `r`.
    pub fn tapped_in(&self, r: Rect) -> bool {
        self.tap()
            .is_some_and(|(start, end)| r.contains(start) && r.contains(end))
    }

    /// Whether the app was switched away from since the last frame (touch devices only).
    pub fn went_away(&self) -> bool {
        self.went_away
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

    /// This frame's game input: keys first, then gestures in the order made. Gestures only
    /// steer while `live` (not paused or over), so a tap on a pause screen button doesn't
    /// also rotate the piece as play resumes; the pause button works either way.
    pub fn game_input(&mut self, dt: f32, targets: Targets, live: bool) -> Input {
        let mut input = self.keys.poll(dt);
        if self.back() {
            input.actions.push(Action::TogglePause);
        }
        let on_pause = |start: Vec2, end: Vec2| {
            targets
                .pause
                .is_some_and(|r| r.contains(start) && r.contains(end))
        };
        for g in &self.gestures {
            if !live {
                if let Gesture::Tap { start, end } = *g {
                    if on_pause(start, end) {
                        input.actions.push(Action::TogglePause);
                    }
                }
                continue;
            }
            input.actions.push(match *g {
                Gesture::Step(d) if d < 0 => Action::MoveLeft,
                Gesture::Step(_) => Action::MoveRight,
                Gesture::FlickDown => Action::HardDrop,
                Gesture::FlickUp => Action::Hold,
                Gesture::Tap { start, end } => {
                    if on_pause(start, end) {
                        Action::TogglePause
                    } else if start.x >= targets.middle_x {
                        Action::RotateCw
                    } else {
                        Action::RotateCcw
                    }
                }
            });
        }
        input.soft_drop |= live && self.touch.soft_drop();
        input
    }
}
