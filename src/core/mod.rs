//! Platform-independent game logic. Nothing in here touches macroquad, so it is unit-testable headless.

pub mod bag;
pub mod board;
pub mod game;
pub mod piece;

pub use board::{HEIGHT, HIDDEN_ROWS, VISIBLE_HEIGHT, WIDTH};
pub use game::{Action, Event, Game, Input, Phase};
pub use piece::Kind;
