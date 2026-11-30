//! All drawing, in the container-yard design described in docs/DESIGN.md.
//! Layout is recomputed every frame from the window size, so resizing just works.

use macroquad::prelude::*;

use crate::core::game::{CLEAR_DURATION, NEXT_PREVIEWS};
use crate::core::{Game, Kind, Phase, HEIGHT, HIDDEN_ROWS, VISIBLE_HEIGHT, WIDTH};
use crate::fx::{self, Fx};
use crate::input::Targets;
use crate::platform;

// ---------- tokens ----------

const CONCRETE: Color = Color::new(0.765, 0.780, 0.753, 1.0); // #C3C7C0
const CONCRETE_JOINT: Color = Color::new(0.690, 0.710, 0.675, 1.0);
const HULL: Color = Color::new(0.165, 0.196, 0.227, 1.0); // #2A323A
const RIM: Color = Color::new(0.231, 0.271, 0.306, 1.0); // #3B454E
const YELLOW: Color = Color::new(0.910, 0.710, 0.125, 1.0); // #E8B520
const INK: Color = Color::new(0.122, 0.149, 0.173, 1.0); // #1F262C
const CHALK: Color = Color::new(0.945, 0.949, 0.925, 1.0); // #F1F2EC

/// Container liveries, one per piece. Each is at least 3:1 against `HULL` (WCAG non-text contrast).
pub fn livery(kind: Kind) -> Color {
    match kind {
        Kind::I => Color::from_hex(0x4A7FD0), // cobalt
        Kind::O => Color::from_hex(0xCC5A40), // oxide
        Kind::T => Color::from_hex(0xA064B5), // plum
        Kind::S => Color::from_hex(0x4A9A5E), // green
        Kind::Z => Color::from_hex(0x2B8A88), // teal
        Kind::J => Color::from_hex(0x8A939A), // silver
        Kind::L => Color::from_hex(0xE0702A), // orange
    }
}

fn mix(a: Color, b: Color, t: f32) -> Color {
    Color::new(
        a.r + (b.r - a.r) * t,
        a.g + (b.g - a.g) * t,
        a.b + (b.b - a.b) * t,
        a.a + (b.a - a.a) * t,
    )
}

fn alpha(c: Color, a: f32) -> Color {
    Color::new(c.r, c.g, c.b, c.a * a)
}

fn faded(c: Color) -> Color {
    let l = c.r * 0.3 + c.g * 0.59 + c.b * 0.11;
    mix(c, Color::new(l, l, l, c.a), 0.75)
}

/// "48210" → "48 210"
fn group_digits(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(' ');
        }
        out.push(ch);
    }
    out
}

/// Whether a screen of this size gets the upright layout: hold and next above the hold
/// instead of beside it. A phone held upright does, and so does a tall desktop window.
pub fn is_upright(w: f32, h: f32) -> bool {
    h > w * 1.2
}

/// Where this frame's touch targets are: the hold's column width, the pause button while
/// a game is under way on a touch screen, and the screen's middle.
pub fn touch_targets(game: &Game, title: bool) -> Targets {
    let l = Layout::compute(Vec2::ZERO);
    let playing = !title && !game.is_over();
    Targets {
        column: l.cell,
        pause: (playing && platform::is_touch_device()).then(|| l.pause_button()),
        middle_x: screen_width() / 2.0,
    }
}

/// The pause screen's touch buttons, top to bottom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PauseButton {
    Resume,
    Restart,
    Sound,
    Music,
}

impl PauseButton {
    pub const ALL: [Self; 4] = [Self::Resume, Self::Restart, Self::Sound, Self::Music];
}

/// Where the pause screen's touch buttons are, for hit testing taps.
pub fn pause_buttons() -> [(PauseButton, Rect); 4] {
    let l = Layout::compute(Vec2::ZERO);
    PauseButton::ALL.map(|b| (b, l.pause_menu_button(b as usize)))
}

/// Where the results slip's touch "Play again" button is, for hit testing taps.
pub fn results_button() -> Rect {
    Layout::compute(Vec2::ZERO).results_button()
}

/// Seconds into game over when the results slip and its button are fully in.
pub const RESULTS_IN: f32 = 0.95;
/// The results slip's top and height, in cells from the top of the hold.
const SLIP_TOP: f32 = 4.4;
const SLIP_H: f32 = 9.0;

/// Seconds the title container takes to be lowered into the hold.
pub const TITLE_LAND: f32 = 1.6;
/// Width of the title container, in cells.
pub const TITLE_WIDTH: f32 = 8.4;
/// Height of the title container, in cells. It comes to rest on the floor of the hold.
pub const TITLE_HEIGHT: f32 = 2.6;

// ---------- layout ----------

struct Layout {
    cell: f32,
    /// Top-left of the visible hold.
    board: Vec2,
    w: f32,
    h: f32,
    /// A screen taller than wide: the side columns move into a strip above the hold.
    upright: bool,
    /// Wide layout: the side columns.
    left_x: f32,
    right_x: f32,
    col_w: f32,
    /// Upright layout: the strip's left and right edges, and the tops of its two rows.
    strip_x0: f32,
    strip_x1: f32,
    bar_y: f32,
    slots_y: f32,
    beam_x0: f32,
    beam_x1: f32,
    beam_y: f32,
    beam_h: f32,
}

/// Upright, in cells: the strip spans the gantry legs, a cell either side of the hold.
const STRIP_W: f32 = WIDTH as f32 + 2.0;
/// Upright, in cells from the top: margin, score bar, gap, slot labels and slots, gap.
const BAR_TOP: f32 = 0.5;
const BAR_H: f32 = 2.2;
const SLOTS_TOP: f32 = BAR_TOP + BAR_H + 0.5;
pub const UPRIGHT_SLOT_H: f32 = 2.6;
/// The gantry beam sits this far above the hold.
const BEAM_ABOVE: f32 = 1.75;
const UPRIGHT_BOARD_TOP: f32 = SLOTS_TOP + 0.5 + UPRIGHT_SLOT_H + 0.7 + BEAM_ABOVE;
/// Under the hold: the rim, the gantry's feet, and a margin clear of the phone's gesture bar.
const UPRIGHT_BELOW: f32 = 1.6;

impl Layout {
    fn compute(shake: Vec2) -> Self {
        let (sw, sh) = (screen_width(), screen_height());
        let s_cells = |cell: f32| shake * cell * 0.5;
        if is_upright(sw, sh) {
            let tall = UPRIGHT_BOARD_TOP + VISIBLE_HEIGHT as f32 + UPRIGHT_BELOW;
            let cell = (sh / tall).min(sw / (STRIP_W + 0.8)).floor().max(8.0);
            let w = WIDTH as f32 * cell;
            let h = VISIBLE_HEIGHT as f32 * cell;
            let top = ((sh - tall * cell) / 2.0).floor();
            let board =
                vec2(((sw - w) / 2.0).floor(), top + UPRIGHT_BOARD_TOP * cell) + s_cells(cell);
            let strip_x0 = board.x - cell;
            let strip_x1 = board.x + w + cell;
            return Self {
                cell,
                board,
                w,
                h,
                upright: true,
                left_x: strip_x0,
                right_x: strip_x1,
                col_w: 0.0,
                strip_x0,
                strip_x1,
                bar_y: top + BAR_TOP * cell,
                slots_y: top + SLOTS_TOP * cell,
                beam_x0: strip_x0 - cell * 0.4,
                beam_x1: strip_x1 + cell * 0.4,
                beam_y: board.y - cell * BEAM_ABOVE,
                beam_h: cell * 0.42,
            };
        }

        let cell = (sh * 0.80 / VISIBLE_HEIGHT as f32)
            .min(sw / 26.0)
            .floor()
            .max(8.0);
        let w = WIDTH as f32 * cell;
        let h = VISIBLE_HEIGHT as f32 * cell;
        let gap = cell * 1.6;
        let col_w = cell * 5.6;
        let board = vec2(
            ((sw - w) / 2.0).floor(),
            ((sh - h) / 2.0 + cell * 0.7).floor(),
        ) + s_cells(cell);
        let left_x = board.x - gap - col_w;
        let right_x = board.x + w + gap;
        Self {
            cell,
            board,
            w,
            h,
            upright: false,
            left_x,
            right_x,
            col_w,
            strip_x0: 0.0,
            strip_x1: 0.0,
            bar_y: 0.0,
            slots_y: 0.0,
            beam_x0: left_x - cell * 0.4,
            beam_x1: right_x + col_w + cell * 0.4,
            beam_y: board.y - cell * BEAM_ABOVE,
            beam_h: cell * 0.42,
        }
    }

    /// The touch pause button: the upright bar's right end, or the screen's top-right
    /// corner. About 55 dp on a phone, over Android's 48 dp minimum.
    fn pause_button(&self) -> Rect {
        let c = self.cell;
        if self.upright {
            let side = c * BAR_H * 0.85;
            Rect::new(
                self.strip_x1 - side,
                self.bar_y + (c * BAR_H - side) / 2.0,
                side,
                side,
            )
        } else {
            let side = c * 1.6;
            Rect::new(screen_width() - c * 0.5 - side, c * 0.5, side, side)
        }
    }

    /// A touch button on the pause screen, `i` from the top, under "Paused".
    fn pause_menu_button(&self, i: usize) -> Rect {
        let c = self.cell;
        let (h, gap) = (c * 1.6, c * 0.45);
        let top = self.board.y + self.h * 0.42 + c * 1.4;
        Rect::new(
            self.board.x + c,
            top + i as f32 * (h + gap),
            self.w - c * 2.0,
            h,
        )
    }

    /// The touch "Play again" button under the results slip, once it's in place.
    fn results_button(&self) -> Rect {
        let c = self.cell;
        Rect::new(
            self.board.x + c,
            self.board.y + c * (SLIP_TOP + SLIP_H + 1.0),
            self.w - c * 2.0,
            c * 1.6,
        )
    }

    /// Screen position of a board cell (board y includes the hidden rows).
    fn cell_pos(&self, x: f32, y: f32) -> Vec2 {
        vec2(
            self.board.x + x * self.cell,
            self.board.y + (y - HIDDEN_ROWS as f32) * self.cell,
        )
    }

    /// Type scale (Bringhurst steps 12 / 18 / 24 / 36 / 48) relative to the cell size.
    fn t12(&self) -> f32 {
        self.cell * 0.40
    }
    fn t18(&self) -> f32 {
        self.cell * 0.60
    }
    fn t24(&self) -> f32 {
        self.cell * 0.80
    }
    fn t36(&self) -> f32 {
        self.cell * 1.20
    }
    fn t48(&self) -> f32 {
        self.cell * 1.60
    }
}

// ---------- renderer ----------

pub struct Fonts {
    pub bold: Option<Font>,
    pub regular: Option<Font>,
}

pub struct Renderer {
    fonts: Fonts,
}

#[derive(Clone, Copy)]
enum Weight {
    Bold,
    Regular,
}

impl Renderer {
    pub fn new(fonts: Fonts) -> Self {
        Self { fonts }
    }

    fn font(&self, weight: Weight) -> Option<&Font> {
        match weight {
            Weight::Bold => self.fonts.bold.as_ref(),
            Weight::Regular => self.fonts.regular.as_ref().or(self.fonts.bold.as_ref()),
        }
    }

    /// Arrow glyphs only exist in the TTFs; macroquad's built-in font is ASCII.
    fn glyph<'a>(&self, fancy: &'a str, plain: &'a str) -> &'a str {
        if self.fonts.bold.is_some() {
            fancy
        } else {
            plain
        }
    }

    fn measure(&self, s: &str, size: f32, weight: Weight) -> TextDimensions {
        measure_text(s, self.font(weight), size.round().max(1.0) as u16, 1.0)
    }

    /// Draw text with its baseline at `y`. Returns the advance width.
    fn text(&self, s: &str, x: f32, y: f32, size: f32, weight: Weight, color: Color) -> f32 {
        draw_text_ex(
            s,
            x.round(),
            y.round(),
            TextParams {
                font: self.font(weight),
                font_size: size.round().max(1.0) as u16,
                color,
                ..Default::default()
            },
        )
        .width
    }

    /// Centred on `cx`, vertical middle at `cy`; `scale` enlarges without re-rasterizing.
    #[allow(clippy::too_many_arguments)]
    fn text_centered(
        &self,
        s: &str,
        cx: f32,
        cy: f32,
        size: f32,
        scale: f32,
        weight: Weight,
        color: Color,
    ) {
        let base = size.round().max(1.0) as u16;
        let d = measure_text(s, self.font(weight), base, scale);
        draw_text_ex(
            s,
            (cx - d.width / 2.0).round(),
            (cy + d.offset_y / 2.0).round(),
            TextParams {
                font: self.font(weight),
                font_size: base,
                font_scale: scale,
                color,
                ..Default::default()
            },
        );
    }

    // ---------- frame ----------

    /// `title` is the title screen's clock while it's showing.
    pub fn draw(&self, game: &Game, fx: &Fx, muted: bool, music_on: bool, title: Option<f32>) {
        let l = Layout::compute(fx.shake);
        if let Some(t) = title {
            self.draw_title(game, fx, t, muted, music_on, &l);
            return;
        }

        self.draw_quay(&l);
        self.draw_gantry_legs(&l);
        self.draw_hold_interior(&l);
        self.draw_stack(game, fx, &l);
        if game.phase == Phase::Playing && !game.paused {
            self.draw_ghost(game, &l);
            self.draw_active(game, fx, &l);
        }
        self.draw_lock_flashes(fx, &l);
        self.draw_rim(game, fx, &l);
        self.draw_crane(game, fx, &l);
        self.draw_dust(fx, &l);

        if l.upright {
            self.draw_strip(game, fx, &l);
        } else {
            self.draw_left_column(game, muted, music_on, false, &l);
            self.draw_right_column(game, fx, &l);
        }
        self.draw_callouts(fx, &l);

        if platform::is_touch_device() && !game.is_over() {
            self.draw_pause_button(l.pause_button(), game.paused, &l);
        }

        if game.paused {
            self.draw_pause(muted, music_on, &l);
        } else if let Phase::GameOver(t) = game.phase {
            self.draw_game_over(game, t, &l);
        }
    }

    // ---------- the yard ----------

    fn draw_quay(&self, l: &Layout) {
        let (sw, sh) = (screen_width(), screen_height());
        clear_background(CONCRETE);
        // Expansion joints between concrete slabs, aligned to the hold so they read as one site.
        let slab = l.cell * 4.0;
        let ox = l.board.x.rem_euclid(slab);
        let oy = l.board.y.rem_euclid(slab);
        let mut x = ox;
        while x < sw {
            draw_line(x, 0.0, x, sh, 1.0, CONCRETE_JOINT);
            x += slab;
        }
        let mut y = oy;
        while y < sh {
            draw_line(0.0, y, sw, y, 1.0, CONCRETE_JOINT);
            y += slab;
        }
        // Shadow the hold casts on the quay.
        let r = l.cell * 0.35;
        draw_rectangle(
            l.board.x - r + l.cell * 0.25,
            l.board.y - r + l.cell * 0.3,
            l.w + 2.0 * r,
            l.h + 2.0 * r,
            Color::new(0.0, 0.0, 0.0, 0.14),
        );
    }

    fn draw_gantry_legs(&self, l: &Layout) {
        let leg_w = l.cell * 0.32;
        let bottom = l.board.y + l.h + l.cell * 0.9;
        for x in [
            l.board.x - l.cell * 1.0,
            l.board.x + l.w + l.cell * 1.0 - leg_w,
        ] {
            draw_rectangle(
                x + l.cell * 0.15,
                l.beam_y + l.cell * 0.2,
                leg_w,
                bottom - l.beam_y,
                Color::new(0.0, 0.0, 0.0, 0.12),
            );
            draw_rectangle(x, l.beam_y, leg_w, bottom - l.beam_y, YELLOW);
            draw_rectangle(
                x + leg_w * 0.62,
                l.beam_y,
                leg_w * 0.38,
                bottom - l.beam_y,
                mix(YELLOW, INK, 0.18),
            );
            // Bogie at the foot.
            draw_rectangle(
                x - leg_w * 0.6,
                bottom - l.cell * 0.3,
                leg_w * 2.2,
                l.cell * 0.3,
                INK,
            );
        }
    }

    fn draw_hold_interior(&self, l: &Layout) {
        draw_rectangle(l.board.x, l.board.y, l.w, l.h, HULL);
        // Vertical cell guides, as in a container ship's hold.
        let guide = mix(HULL, RIM, 0.7);
        for cx in 1..WIDTH {
            let gx = l.board.x + cx as f32 * l.cell;
            draw_line(
                gx,
                l.board.y,
                gx,
                l.board.y + l.h,
                (l.cell * 0.05).max(1.0),
                guide,
            );
        }
    }

    fn draw_rim(&self, game: &Game, fx: &Fx, l: &Layout) {
        let r = l.cell * 0.35;
        let (x, y, w, h) = (l.board.x, l.board.y, l.w, l.h);
        draw_rectangle(x - r, y + h, w + 2.0 * r, r, RIM);
        draw_rectangle(x - r, y, r, h, RIM);
        draw_rectangle(x + w, y, r, h, RIM);
        draw_rectangle_lines(x - r, y - r, w + 2.0 * r, h + 2.0 * r, 1.5, INK);

        // Hazard band along the top rim: brighter, then pulsing, as the stack nears the top.
        let danger = stack_danger(game);
        let pulse = if danger >= 1.0 && !fx.reduced_motion {
            0.5 + 0.5 * (fx.time * 5.0).sin()
        } else {
            0.0
        };
        let strength = 0.35 + 0.45 * danger + 0.2 * pulse;
        hazard_band(
            x - r,
            y - r,
            w + 2.0 * r,
            r,
            alpha(YELLOW, strength),
            alpha(INK, strength),
        );
    }

    // ---------- containers ----------

    fn draw_stack(&self, game: &Game, fx: &Fx, l: &Layout) {
        let clearing = match game.phase {
            Phase::Clearing(t) => Some((t / CLEAR_DURATION).clamp(0.0, 1.0)),
            _ => None,
        };
        let over_t = match game.phase {
            Phase::GameOver(t) => Some(t),
            _ => None,
        };

        // Cleared rows slide out through the hold's side, so keep them inside the hold.
        clip_to(l.board.x, l.board.y, l.w, l.h);
        for y in HIDDEN_ROWS..HEIGHT {
            let row_clearing = clearing.filter(|_| game.pending_rows.contains(&y));
            let faded_row = over_t.is_some_and(|t| (HEIGHT - 1 - y) as f32 <= t * 28.0);
            for (x, cell) in game.board.row(y).iter().enumerate() {
                let Some(kind) = cell else { continue };
                let mut color = livery(*kind);
                if faded_row {
                    color = faded(color);
                }
                let p = l.cell_pos(x as f32, y as f32);
                match row_clearing {
                    // Start sliding out; fx carries the motion on once the row is gone.
                    Some(t) => {
                        let dx = t * t * 0.25 * l.cell;
                        container(p.x + dx, p.y, l.cell, color, 1.0);
                        draw_rectangle(
                            p.x + dx,
                            p.y,
                            l.cell,
                            l.cell,
                            alpha(YELLOW, 0.35 * (1.0 - t)),
                        );
                    }
                    None => container(p.x, p.y, l.cell, color, 1.0),
                }
            }
        }

        // Accelerate out of the right side, all the way across the hold.
        for s in &fx.sliders {
            let t = ((s.age - s.delay) / fx::SLIDE_TIME).clamp(0.0, 1.0);
            let dx = (0.25 + t * t * WIDTH as f32) * l.cell;
            let a = 1.0 - t.powi(3);
            let p = vec2(l.board.x + s.x * l.cell + dx, l.board.y + s.y * l.cell);
            container(p.x, p.y, l.cell, livery(s.kind), a);
        }
        unclip();
    }

    fn draw_ghost(&self, game: &Game, l: &Layout) {
        let a = game.active;
        let gy = game.ghost_y();
        if gy == a.y {
            return;
        }
        let color = alpha(CHALK, 0.55);
        let inset = l.cell * 0.14;
        let th = (l.cell * 0.06).max(1.5);
        for (cx, cy) in a.kind.cells(a.rotation) {
            let (x, y) = (a.x + cx, gy + cy);
            if y < HIDDEN_ROWS as i32 {
                continue;
            }
            let p = l.cell_pos(x as f32, y as f32);
            dashed_rect(
                p.x + inset,
                p.y + inset,
                l.cell - 2.0 * inset,
                l.cell - 2.0 * inset,
                th,
                l.cell * 0.14,
                color,
            );
        }
    }

    fn draw_active(&self, game: &Game, fx: &Fx, l: &Layout) {
        let a = game.active;
        let vis = fx.piece_visual;
        let lock = game.lock_progress();
        let color = livery(a.kind);
        for (cx, cy) in a.kind.cells(a.rotation) {
            let (x, y) = (vis.x + cx as f32, vis.y + cy as f32);
            if y < HIDDEN_ROWS as f32 - 0.5 {
                continue;
            }
            let p = l.cell_pos(x, y);
            container(p.x, p.y, l.cell, color, 1.0);
            if lock > 0.0 {
                // The spreader is about to let go: a chalk outline grows in.
                let th = (l.cell * 0.08 * lock).max(1.0);
                draw_rectangle_lines(
                    p.x + 1.0,
                    p.y + 1.0,
                    l.cell - 2.0,
                    l.cell - 2.0,
                    th,
                    alpha(CHALK, 0.25 + 0.5 * lock),
                );
            }
        }
    }

    fn draw_lock_flashes(&self, fx: &Fx, l: &Layout) {
        for f in &fx.lock_flashes {
            let a = 1.0 - f.age / fx::LOCK_FLASH_TIME;
            for &(x, y) in &f.cells {
                if y < HIDDEN_ROWS as i32 {
                    continue;
                }
                let p = l.cell_pos(x as f32, y as f32);
                draw_rectangle_lines(
                    p.x,
                    p.y,
                    l.cell,
                    l.cell,
                    (l.cell * 0.08).max(1.5),
                    alpha(CHALK, 0.8 * a),
                );
            }
        }
    }

    // ---------- the crane ----------

    fn draw_crane(&self, game: &Game, fx: &Fx, l: &Layout) {
        let c = l.cell;
        let trolley_x = l.board.x + fx.crane.x * c;
        // Spreader: locked onto the piece itself; only the trolley eases, so the cables angle
        // between them while the piece moves.
        let carrying = game.phase == Phase::Playing && !game.paused;
        let (spreader_cx, spreader_y, half) = if carrying {
            let cells = game.active.kind.cells(game.active.rotation);
            let min_x = cells.iter().map(|p| p.0).min().unwrap_or(0) as f32;
            let max_x = cells.iter().map(|p| p.0).max().unwrap_or(0) as f32;
            let min_y = cells.iter().map(|p| p.1).min().unwrap_or(0) as f32;
            let vis = fx.piece_visual;
            let cx = l.board.x + (vis.x + (min_x + max_x + 1.0) / 2.0) * c;
            let top = l.board.y + (vis.y + min_y - HIDDEN_ROWS as f32) * c - c * 0.16;
            (cx, top, (max_x - min_x + 1.0) * c / 2.0 - c * 0.1)
        } else {
            let parked = l.board.y + (fx.crane.y - HIDDEN_ROWS as f32) * c - c * 0.16;
            (trolley_x, parked, c * 0.9)
        };
        self.draw_rig(trolley_x, spreader_cx, spreader_y, half, l);
    }

    /// Beam, trolley, cables and spreader. `spreader_y` is the spreader's top edge.
    fn draw_rig(&self, trolley_x: f32, spreader_cx: f32, spreader_y: f32, half: f32, l: &Layout) {
        let c = l.cell;
        let (x0, x1) = (l.beam_x0, l.beam_x1);

        // Beam: a box girder with a darker underside and lattice ticks.
        draw_rectangle(
            x0 + c * 0.15,
            l.beam_y + c * 0.2,
            x1 - x0,
            l.beam_h,
            Color::new(0.0, 0.0, 0.0, 0.12),
        );
        draw_rectangle(x0, l.beam_y, x1 - x0, l.beam_h, YELLOW);
        draw_rectangle(
            x0,
            l.beam_y + l.beam_h * 0.7,
            x1 - x0,
            l.beam_h * 0.3,
            mix(YELLOW, INK, 0.2),
        );
        let mut tx = x0 + c * 0.5;
        while tx < x1 - c * 0.3 {
            draw_line(
                tx,
                l.beam_y + l.beam_h * 0.15,
                tx + c * 0.25,
                l.beam_y + l.beam_h * 0.65,
                1.0,
                mix(YELLOW, INK, 0.35),
            );
            tx += c * 0.5;
        }

        // Trolley on the beam.
        let tw = c * 1.5;
        let ty = l.beam_y - c * 0.28;
        draw_rectangle(trolley_x - tw / 2.0, ty, tw, c * 0.3, INK);
        draw_rectangle(
            trolley_x - tw / 2.0 + c * 0.12,
            ty + c * 0.05,
            c * 0.4,
            c * 0.12,
            alpha(CHALK, 0.6),
        );
        for wx in [-0.45, 0.45] {
            draw_circle(trolley_x + wx * c, l.beam_y, c * 0.09, mix(INK, RIM, 0.5));
        }

        let spreader_y = spreader_y.max(l.beam_y + l.beam_h + c * 0.3);
        let cable = alpha(INK, 0.9);
        let cable_top = l.beam_y + l.beam_h;
        for side in [-1.0f32, 1.0] {
            draw_line(
                trolley_x + side * 0.3 * c,
                cable_top,
                spreader_cx + side * (half - c * 0.15),
                spreader_y,
                (c * 0.04).max(1.0),
                cable,
            );
        }
        let sx0 = spreader_cx - half;
        draw_rectangle(sx0, spreader_y, half * 2.0, c * 0.16, YELLOW);
        draw_rectangle_lines(sx0, spreader_y, half * 2.0, c * 0.16, 1.0, INK);
        for tx in [sx0, spreader_cx + half - c * 0.12] {
            draw_rectangle(tx, spreader_y + c * 0.16, c * 0.12, c * 0.08, INK); // twistlocks
        }
    }

    fn draw_dust(&self, fx: &Fx, l: &Layout) {
        for d in &fx.dust {
            let k = 1.0 - d.age / d.life;
            let p = l.board + d.pos * l.cell;
            draw_circle(
                p.x,
                p.y,
                d.size * l.cell * (2.0 - k),
                alpha(mix(CONCRETE, CHALK, 0.4), 0.7 * k),
            );
        }
    }

    // ---------- side columns ----------

    /// Painted yard-slot corner ticks.
    fn slot(&self, x: f32, y: f32, w: f32, h: f32, l: &Layout) {
        let len = l.cell * 0.45;
        let th = (l.cell * 0.09).max(2.0);
        // (corner x, corner y, direction the ticks run in x, in y)
        for (cx, cy, sx, sy) in [
            (x, y, 1.0, 1.0),
            (x + w, y, -1.0, 1.0),
            (x, y + h, 1.0, -1.0),
            (x + w, y + h, -1.0, -1.0),
        ] {
            let hx = if sx > 0.0 { cx } else { cx - len };
            let vy = if sy > 0.0 { cy } else { cy - len };
            let hy = if sy > 0.0 { cy } else { cy - th };
            let vx = if sx > 0.0 { cx } else { cx - th };
            draw_rectangle(hx, hy, len, th, YELLOW);
            draw_rectangle(vx, vy, th, len, YELLOW);
        }
    }

    fn draw_piece_in(&self, kind: Kind, center: Vec2, cell: f32, color: Color, opacity: f32) {
        let cells = kind.cells(0);
        let (min_x, max_x) = (
            cells.iter().map(|c| c.0).min().unwrap(),
            cells.iter().map(|c| c.0).max().unwrap(),
        );
        let (min_y, max_y) = (
            cells.iter().map(|c| c.1).min().unwrap(),
            cells.iter().map(|c| c.1).max().unwrap(),
        );
        let w = (max_x - min_x + 1) as f32 * cell;
        let h = (max_y - min_y + 1) as f32 * cell;
        for (x, y) in cells {
            let px = (center.x - w / 2.0 + (x - min_x) as f32 * cell).round();
            let py = (center.y - h / 2.0 + (y - min_y) as f32 * cell).round();
            container(px, py, cell, color, opacity);
        }
    }

    /// A key drawn as a keycap; returns its width.
    fn keycap(&self, key: &str, x: f32, baseline: f32, l: &Layout) -> f32 {
        let size = l.t12();
        let d = self.measure(key, size, Weight::Bold);
        let pad = l.cell * 0.16;
        let h = size * 1.3;
        let w = (d.width + pad * 2.0).max(h);
        let top = baseline - size * 0.98;
        draw_rectangle(x, top + l.cell * 0.05, w, h, alpha(INK, 0.18));
        draw_rectangle(x, top, w, h, mix(CONCRETE, CHALK, 0.55));
        draw_rectangle_lines(x, top, w, h, 1.0, alpha(INK, 0.55));
        self.text(
            key,
            x + (w - d.width) / 2.0,
            baseline,
            size,
            Weight::Bold,
            INK,
        );
        w
    }

    /// On the title screen the big logo is in the hold, so this column shows only the keys.
    fn draw_left_column(
        &self,
        game: &Game,
        muted: bool,
        music_on: bool,
        title_screen: bool,
        l: &Layout,
    ) {
        let x = l.left_x;
        let c = l.cell;

        // The title is the one big piece of type, sized to span the column.
        let mut size = l.t48();
        let w = self.measure("Stackfall", size, Weight::Bold).width;
        if w > l.col_w {
            size *= l.col_w / w;
        }
        let title_base = l.board.y + size * 0.78;
        let label_y = title_base + c * 1.5;
        let slot_y = label_y + c * 0.45;
        let slot_h = c * 3.0;
        if !title_screen {
            self.text("Stackfall", x, title_base, size, Weight::Bold, INK);
            self.draw_hold_slot(game, x, label_y, slot_y, l.col_w, slot_h, l);
        }

        let y = slot_y + slot_h + c * 1.35;
        self.draw_key_help(muted, music_on, x, y, x + c * 2.35, INK, l);
    }

    /// Key help, drawn as keycaps: keys at `x`, actions at `action_x`, from baseline `y`.
    #[allow(clippy::too_many_arguments)]
    fn draw_key_help(
        &self,
        muted: bool,
        music_on: bool,
        x: f32,
        mut y: f32,
        action_x: f32,
        ink: Color,
        l: &Layout,
    ) {
        let rows: [(&[&str], &str); 10] = [
            (&[self.glyph("←", "Left"), self.glyph("→", "Right")], "Move"),
            (&[self.glyph("↓", "Down")], "Soft drop"),
            (&["Space"], "Hard drop"),
            (&[self.glyph("↑", "Up"), "X"], "Rotate"),
            (&["Z"], "Rotate back"),
            (&["C"], "Hold"),
            (&["P"], "Pause"),
            (&["M"], if muted { "Sound off" } else { "Sound on" }),
            (&["N"], if music_on { "Music on" } else { "Music off" }),
            (&["Q"], "Quit"),
        ];
        for (keys, action) in rows {
            let mut kx = x;
            for k in keys {
                kx += self.keycap(k, kx, y, l) + l.cell * 0.12;
            }
            let off = (action == "Sound off" && muted) || (action == "Music off" && !music_on);
            let color = if off { alpha(ink, 0.45) } else { ink };
            self.text(action, action_x, y, l.t12(), Weight::Regular, color);
            y += l.cell * 0.72;
        }
    }

    /// The gestures, as the key help lists keys: gesture at `x`, action at `action_x`.
    fn draw_touch_help(&self, x: f32, mut y: f32, action_x: f32, ink: Color, l: &Layout) {
        let rows = [
            ("Drag sideways", "Move"),
            ("Tap right side", "Rotate"),
            ("Tap left side", "Rotate back"),
            ("Drag down", "Soft drop"),
            ("Flick down", "Hard drop"),
            ("Flick up", "Hold"),
            ("Back", "Pause"),
        ];
        for (gesture, action) in rows {
            self.text(gesture, x, y, l.t12(), Weight::Bold, ink);
            self.text(action, action_x, y, l.t12(), Weight::Regular, ink);
            y += l.cell * 0.8;
        }
    }

    /// The held piece in a painted slot `w` wide, under its label.
    #[allow(clippy::too_many_arguments)]
    fn draw_hold_slot(
        &self,
        game: &Game,
        x: f32,
        label_y: f32,
        slot_y: f32,
        w: f32,
        slot_h: f32,
        l: &Layout,
    ) {
        let c = l.cell;
        self.text(
            "Hold",
            x,
            label_y,
            l.t12(),
            Weight::Regular,
            alpha(INK, 0.75),
        );
        self.slot(x, slot_y, w, slot_h, l);
        let center = vec2(x + w / 2.0, slot_y + slot_h / 2.0);
        if let Some(k) = game.hold {
            let (color, opacity) = if game.hold_used {
                (faded(livery(k)), 0.55)
            } else {
                (livery(k), 1.0)
            };
            // The piece sits a little high, so a line under it can say how to swap it back,
            // or that a swap waits until the piece in play lands (one swap per piece).
            let piece_at = vec2(center.x, slot_y + slot_h * 0.42);
            self.draw_piece_in(k, piece_at, c * 0.7, color, opacity);
            let hint = if game.hold_used {
                "Swap after landing"
            } else if platform::is_touch_device() {
                "Flick up to swap"
            } else {
                "C to swap"
            };
            // Between the bottom corner ticks.
            let hint_at = vec2(center.x, slot_y + slot_h - c * 0.38);
            self.text_fitted(hint, hint_at, w - c * 1.2, l.t12(), alpha(INK, 0.6));
        } else {
            let hint = if platform::is_touch_device() {
                "Flick up to hold"
            } else if l.upright {
                "C to hold"
            } else {
                "Press C to hold a piece"
            };
            self.text_fitted(hint, center, w - c * 0.4, l.t12(), alpha(INK, 0.5));
        }
    }

    /// Regular text centred on `center`, shrunk if needed to fit `max_w`.
    fn text_fitted(&self, s: &str, center: Vec2, max_w: f32, size: f32, color: Color) {
        let w = self.measure(s, size, Weight::Regular).width;
        let size = if w > max_w { size * max_w / w } else { size };
        self.text_centered(s, center.x, center.y, size, 1.0, Weight::Regular, color);
    }

    /// The next piece in a painted slot `w` wide, under its label.
    fn draw_next_slot(&self, game: &Game, x: f32, label_y: f32, slot_y: f32, w: f32, l: &Layout) {
        let slot_h = if l.upright {
            l.cell * UPRIGHT_SLOT_H
        } else {
            l.cell * 3.0
        };
        self.text(
            "Next",
            x,
            label_y,
            l.t12(),
            Weight::Regular,
            alpha(INK, 0.75),
        );
        self.slot(x, slot_y, w, slot_h, l);
        if let Some(&k) = game.queue.front() {
            self.draw_piece_in(
                k,
                vec2(x + w / 2.0, slot_y + slot_h / 2.0),
                l.cell * 0.8,
                livery(k),
                1.0,
            );
        }
    }

    fn draw_right_column(&self, game: &Game, fx: &Fx, l: &Layout) {
        let x = l.right_x;
        let c = l.cell;

        // Next queue: the first piece in a painted slot, the rest following smaller.
        let label_y = l.board.y + c * 0.35;
        self.draw_next_slot(game, x, label_y, label_y + c * 0.45, l.col_w, l);
        let mut y = label_y + c * 0.45 + c * 3.0 + c * 0.4;
        for &k in game.queue.iter().skip(1).take(NEXT_PREVIEWS - 1) {
            self.draw_piece_in(
                k,
                vec2(x + l.col_w / 2.0, y + c * 0.75),
                c * 0.5,
                livery(k),
                1.0,
            );
            y += c * 1.5;
        }

        // Score.
        let mut y = l.board.y + l.h - c * 6.2;
        self.text("Score", x, y, l.t12(), Weight::Regular, alpha(INK, 0.75));
        y += l.t36() * 0.95;
        self.text(
            &group_digits(fx.shown_score.round() as u64),
            x,
            y,
            l.t36(),
            Weight::Bold,
            INK,
        );
        y += c * 0.8;
        let new_best = game.score > 0 && game.score >= game.high_score;
        let best = if new_best {
            "New best".to_string()
        } else {
            format!("Best {}", group_digits(game.high_score as u64))
        };
        let bw = self.text(&best, x, y, l.t12(), Weight::Regular, alpha(INK, 0.75));
        if new_best {
            draw_rectangle(x, y + c * 0.1, bw, (c * 0.08).max(2.0), YELLOW);
        }

        // Progress, in two columns.
        y += c * 1.2;
        let col2 = x + l.col_w * 0.5;
        self.text("Level", x, y, l.t12(), Weight::Regular, alpha(INK, 0.75));
        self.text("Lines", col2, y, l.t12(), Weight::Regular, alpha(INK, 0.75));
        y += l.t24() * 1.05;
        self.text(&game.level.to_string(), x, y, l.t24(), Weight::Bold, INK);
        self.text(&game.lines.to_string(), col2, y, l.t24(), Weight::Bold, INK);

        // Chains only appear while they're live, one per line ("Back-to-back" won't fit half a column).
        y += c * 0.95;
        let combo = game.combo.saturating_sub(1);
        if combo > 0 {
            self.text(&format!("Combo {combo}"), x, y, l.t18(), Weight::Bold, INK);
        }
        if game.back_to_back {
            let by = y + c * 0.75;
            let w = self.text("Back-to-back", x, by, l.t18(), Weight::Bold, INK);
            draw_rectangle(x, by + c * 0.1, w, (c * 0.08).max(2.0), YELLOW);
        }
    }

    /// The upright layout's strip above the hold: score, level and lines in a bar, then the
    /// hold slot, the next slot and the rest of the queue. The bar's right end is left for
    /// the touch pause button.
    fn draw_strip(&self, game: &Game, fx: &Fx, l: &Layout) {
        let c = l.cell;
        let x = l.strip_x0;
        let soft = alpha(INK, 0.75);

        // Score, with the best under it.
        let label_y = l.bar_y + l.t12();
        self.text("Score", x, label_y, l.t12(), Weight::Regular, soft);
        let score_y = label_y + l.t36() * 0.95;
        self.text(
            &group_digits(fx.shown_score.round() as u64),
            x,
            score_y,
            l.t36(),
            Weight::Bold,
            INK,
        );
        let best_y = score_y + c * 0.62;
        let new_best = game.score > 0 && game.score >= game.high_score;
        if new_best {
            let bw = self.text("New best", x, best_y, l.t12(), Weight::Regular, soft);
            draw_rectangle(x, best_y + c * 0.1, bw, (c * 0.08).max(2.0), YELLOW);
        } else {
            let best = format!("Best {}", group_digits(game.high_score as u64));
            self.text(&best, x, best_y, l.t12(), Weight::Regular, soft);
        }

        // Level and lines, then any live chain.
        let col = x + c * 4.9;
        let col2 = col + c * 1.7;
        self.text("Level", col, label_y, l.t12(), Weight::Regular, soft);
        self.text("Lines", col2, label_y, l.t12(), Weight::Regular, soft);
        let value_y = label_y + l.t24() * 1.05;
        self.text(
            &game.level.to_string(),
            col,
            value_y,
            l.t24(),
            Weight::Bold,
            INK,
        );
        self.text(
            &game.lines.to_string(),
            col2,
            value_y,
            l.t24(),
            Weight::Bold,
            INK,
        );
        let chain_x = col2 + c * 1.6;
        let combo = game.combo.saturating_sub(1);
        if combo > 0 {
            let s = format!("Combo {combo}");
            self.text(&s, chain_x, label_y, l.t12(), Weight::Bold, INK);
        }
        if game.back_to_back {
            let w = self.text("Back-to-back", chain_x, value_y, l.t12(), Weight::Bold, INK);
            draw_rectangle(chain_x, value_y + c * 0.1, w, (c * 0.06).max(2.0), YELLOW);
        }

        // Hold, next, then the rest of the queue in a two-by-two block.
        let slot_w = c * 3.2;
        let gap = c * 0.5;
        let label_y = l.slots_y + l.t12();
        let slot_y = l.slots_y + c * 0.5;
        let slot_h = c * UPRIGHT_SLOT_H;
        self.draw_hold_slot(game, x, label_y, slot_y, slot_w, slot_h, l);
        let next_x = x + slot_w + gap;
        self.draw_next_slot(game, next_x, label_y, slot_y, slot_w, l);
        let rest_x = next_x + slot_w + gap * 0.6;
        let (each_w, each_h) = ((l.strip_x1 - rest_x) / 2.0, slot_h / 2.0);
        for (i, &k) in game
            .queue
            .iter()
            .skip(1)
            .take(NEXT_PREVIEWS - 1)
            .enumerate()
        {
            let (col, row) = ((i % 2) as f32, (i / 2) as f32);
            let center = vec2(rest_x + each_w * (col + 0.5), slot_y + each_h * (row + 0.5));
            self.draw_piece_in(k, center, c * 0.42, livery(k), 1.0);
        }
    }

    /// A painted steel plate with an ink edge: two bars to pause, or an arrow to carry on.
    fn draw_pause_button(&self, r: Rect, paused: bool, l: &Layout) {
        let c = l.cell;
        draw_rectangle(r.x + c * 0.1, r.y + c * 0.12, r.w, r.h, alpha(INK, 0.18));
        draw_rectangle(r.x, r.y, r.w, r.h, YELLOW);
        draw_rectangle(
            r.x,
            r.y + r.h * 0.82,
            r.w,
            r.h * 0.18,
            mix(YELLOW, INK, 0.2),
        );
        draw_rectangle_lines(r.x, r.y, r.w, r.h, (c * 0.05).max(1.5), INK);
        let m = r.center();
        let s = r.w * 0.2;
        if paused {
            draw_triangle(
                m + vec2(-s * 0.8, -s),
                m + vec2(-s * 0.8, s),
                m + vec2(s, 0.0),
                INK,
            );
        } else {
            for dx in [-0.7, 0.25] {
                draw_rectangle(m.x + dx * s, m.y - s, s * 0.45, s * 2.0, INK);
            }
        }
    }

    fn draw_callouts(&self, fx: &Fx, l: &Layout) {
        for p in &fx.popups {
            let k = 1.0 - p.age / fx::POPUP_TIME;
            let pos = l.board + p.pos * l.cell;
            self.text_centered(
                &p.text,
                pos.x,
                pos.y,
                l.t18(),
                1.0,
                Weight::Bold,
                alpha(CHALK, k.min(1.0)),
            );
        }

        let cx = l.board.x + l.w / 2.0;
        let slots = [
            (&fx.callout, l.cell * 4.0, l.t24()),
            (&fx.level_callout, l.cell * 5.2, l.t18()),
        ];
        for (callout, offset, size) in slots {
            let Some(cal) = callout else { continue };
            let t = cal.age;
            let scale = if t < 0.12 {
                0.85 + (t / 0.12) * 0.15
            } else {
                1.0
            };
            let a = if t > fx::CALLOUT_TIME - 0.4 {
                ((fx::CALLOUT_TIME - t) / 0.4).max(0.0)
            } else {
                1.0
            };
            let y = l.board.y + offset;
            let color = if cal.strong { YELLOW } else { CHALK };
            if cal.strong {
                // A painted plate behind the big moments.
                let d = self.measure(&cal.text, size, Weight::Bold);
                let pw = d.width + l.cell * 0.8;
                let ph = size * 1.35;
                draw_rectangle(cx - pw / 2.0, y - ph / 2.0, pw, ph, alpha(INK, 0.85 * a));
            }
            self.text_centered(&cal.text, cx, y, size, scale, Weight::Bold, alpha(color, a));
        }
    }

    // ---------- overlays ----------

    fn cover_hold(&self, l: &Layout, a: f32) {
        draw_rectangle(l.board.x, l.board.y, l.w, l.h, alpha(HULL, a));
    }

    /// Keycap + action lines, centred inside the hold.
    fn centered_key_lines(&self, lines: &[(&str, &str)], top: f32, a: f32, l: &Layout) {
        let mut y = top;
        for &(key, action) in lines {
            let kw =
                (self.measure(key, l.t12(), Weight::Bold).width + l.cell * 0.32).max(l.t12() * 1.3);
            let aw = self.measure(action, l.t12(), Weight::Regular).width;
            let total = kw + l.cell * 0.25 + aw;
            let x = l.board.x + (l.w - total) / 2.0;
            let used = self.keycap(key, x, y, l);
            self.text(
                action,
                x + used + l.cell * 0.25,
                y,
                l.t12(),
                Weight::Regular,
                alpha(CHALK, a),
            );
            y += l.cell * 0.8;
        }
    }

    fn draw_pause(&self, muted: bool, music_on: bool, l: &Layout) {
        self.cover_hold(l, 0.96);
        let cx = l.board.x + l.w / 2.0;
        let cy = l.board.y + l.h * 0.42;
        self.text_centered("Paused", cx, cy, l.t36(), 1.0, Weight::Bold, CHALK);
        if platform::is_touch_device() {
            for b in PauseButton::ALL {
                let label = match b {
                    PauseButton::Resume => "Resume",
                    PauseButton::Restart => "Restart",
                    PauseButton::Sound if muted => "Sound off",
                    PauseButton::Sound => "Sound on",
                    PauseButton::Music if music_on => "Music on",
                    PauseButton::Music => "Music off",
                };
                let primary = b == PauseButton::Resume;
                self.button(l.pause_menu_button(b as usize), label, primary, 1.0, l);
            }
            return;
        }
        self.centered_key_lines(
            &[("P", "Resume"), ("R", "Restart"), ("Q", "Quit")],
            cy + l.cell * 1.6,
            1.0,
            l,
        );
    }

    /// A touch button inside the hold. The primary one is a yellow plate like the pause
    /// button; the others are chalk outlines on the steel.
    fn button(&self, r: Rect, label: &str, primary: bool, a: f32, l: &Layout) {
        let c = l.cell;
        let (text, weight) = if primary {
            draw_rectangle(r.x, r.y, r.w, r.h, alpha(YELLOW, a));
            draw_rectangle(
                r.x,
                r.y + r.h * 0.85,
                r.w,
                r.h * 0.15,
                alpha(mix(YELLOW, INK, 0.2), a),
            );
            (alpha(INK, a), Weight::Bold)
        } else {
            draw_rectangle_lines(
                r.x,
                r.y,
                r.w,
                r.h,
                (c * 0.05).max(1.5),
                alpha(CHALK, 0.7 * a),
            );
            (alpha(CHALK, a), Weight::Regular)
        };
        let m = r.center();
        self.text_centered(label, m.x, m.y, l.t18(), 1.0, weight, text);
    }

    /// The results slip: a manifest for the run, with dotted leaders like a printed form.
    fn draw_game_over(&self, game: &Game, t: f32, l: &Layout) {
        let a = ((t - 0.6) / 0.35).clamp(0.0, 1.0);
        if a <= 0.0 {
            return;
        }
        let c = l.cell;
        self.cover_hold(l, 0.88 * a);
        let cx = l.board.x + l.w / 2.0;
        self.text_centered(
            "Bay full",
            cx,
            l.board.y + c * 2.6,
            l.t36(),
            1.0,
            Weight::Bold,
            alpha(CHALK, a),
        );

        // The slip slides up into place as it fades in.
        let rise = (1.0 - a).powi(2) * c * 1.5;
        let (x, w) = (l.board.x + c * 1.0, l.w - c * 2.0);
        let top = l.board.y + c * SLIP_TOP + rise;
        let h = c * SLIP_H;
        let ink = alpha(INK, a);
        let soft = alpha(INK, 0.65 * a);
        draw_rectangle(x + c * 0.15, top + c * 0.2, w, h, alpha(BLACK, 0.3 * a));
        draw_rectangle(x, top, w, h, alpha(CHALK, a));
        // Punched holes along the top edge, like a form torn off a pad.
        let mut hx = x + c * 0.5;
        while hx < x + w - c * 0.3 {
            draw_circle(hx, top + c * 0.3, c * 0.07, alpha(HULL, a));
            hx += c * 0.6;
        }

        let pad = c * 0.5;
        let (lx, rx) = (x + pad, x + w - pad);
        let mut y = top + c * 1.25;
        self.text("Manifest", lx, y, l.t12(), Weight::Regular, soft);
        y += c * 0.35;
        dashed_line(vec2(lx, y), vec2(rx, y), 1.0, c * 0.12, soft);

        y += l.t36() * 1.05;
        self.text(
            &group_digits(game.score as u64),
            lx,
            y,
            l.t36(),
            Weight::Bold,
            ink,
        );
        y += c * 0.75;
        let new_best = game.score > 0 && game.score >= game.high_score;
        if new_best {
            let bw = self.text("New best score", lx, y, l.t12(), Weight::Bold, ink);
            draw_rectangle(lx, y + c * 0.1, bw, (c * 0.08).max(2.0), alpha(YELLOW, a));
        } else {
            let best = format!("Best {}", group_digits(game.high_score as u64));
            self.text(&best, lx, y, l.t12(), Weight::Regular, soft);
        }

        let st = game.stats;
        let rows = [
            ("Lines", game.lines.to_string()),
            ("Level", game.level.to_string()),
            ("Pieces", st.pieces.to_string()),
            ("Quads", st.quads.to_string()),
            ("Best combo", st.best_combo.to_string()),
            ("Time", format_time(st.time)),
        ];
        y += c * 1.15;
        for (label, value) in rows {
            let lw = self.text(label, lx, y, l.t12(), Weight::Regular, soft);
            let vw = self.measure(&value, l.t12(), Weight::Bold).width;
            self.text(&value, rx - vw, y, l.t12(), Weight::Bold, ink);
            // Dotted leader between label and value.
            let (d0, d1) = (lx + lw + c * 0.2, rx - vw - c * 0.2);
            let mut dx = d0;
            while dx < d1 {
                draw_circle(dx, y - c * 0.06, (c * 0.025).max(0.8), alpha(INK, 0.4 * a));
                dx += c * 0.18;
            }
            y += c * 0.68;
        }

        if platform::is_touch_device() {
            let r = l.results_button();
            self.button(Rect { y: r.y + rise, ..r }, "Play again", true, a, l);
        } else {
            self.centered_key_lines(
                &[("R", "Play again"), ("Q", "Quit")],
                top + h + c * 1.2,
                a,
                l,
            );
        }
    }

    // ---------- title screen ----------

    /// The crane lowers the name, painted on a container, into the empty hold.
    fn draw_title(&self, game: &Game, fx: &Fx, t: f32, muted: bool, music_on: bool, l: &Layout) {
        let c = l.cell;
        self.draw_quay(l);
        self.draw_gantry_legs(l);
        self.draw_hold_interior(l);
        self.draw_rim(game, fx, l);

        // Descent: ease out so it slows as it's set down.
        let p = (t / TITLE_LAND).clamp(0.0, 1.0);
        let ease = 1.0 - (1.0 - p).powi(3);
        let (w, h) = (c * TITLE_WIDTH, c * TITLE_HEIGHT);
        let start_top = l.beam_y + l.beam_h + c * 0.75;
        let rest_top = l.board.y + (VISIBLE_HEIGHT as f32 - TITLE_HEIGHT) * c;
        let top = start_top + (rest_top - start_top) * ease;
        let cx = l.board.x + l.w / 2.0;
        self.logo_container(cx - w / 2.0, top, w, h, l);
        self.draw_rig(cx, cx, top - c * 0.16, w / 2.0 - c * 0.3, l);
        self.draw_dust(fx, l);

        // Once it's down, say how to start.
        let a = ((t - TITLE_LAND - 0.15) / 0.4).clamp(0.0, 1.0);
        if a > 0.0 {
            let y = l.board.y + if l.upright { c * 6.6 } else { c * 9.0 };
            if platform::is_touch_device() {
                let ink = alpha(CHALK, a);
                self.text_centered(
                    "Tap to start",
                    cx,
                    y - l.t12() * 0.4,
                    l.t18(),
                    1.0,
                    Weight::Bold,
                    ink,
                );
            } else {
                self.centered_key_lines(&[("Enter", "Start")], y, a, l);
            }
            if game.high_score > 0 {
                let best = format!("Best {}", group_digits(game.high_score as u64));
                self.text_centered(
                    &best,
                    cx,
                    y + c * 1.1,
                    l.t12(),
                    1.0,
                    Weight::Regular,
                    alpha(CHALK, 0.75 * a),
                );
            }
        }

        if l.upright {
            // No side column: the help goes in the hold, under the start line.
            if a > 0.0 {
                let x = l.board.x + c * 1.6;
                let y = l.board.y + c * 9.4;
                let ink = alpha(CHALK, a);
                if platform::is_touch_device() {
                    self.draw_touch_help(x, y, x + c * 3.2, ink, l);
                } else {
                    self.draw_key_help(muted, music_on, x, y, x + c * 2.6, ink, l);
                }
            }
        } else {
            self.draw_left_column(game, muted, music_on, true, l);
        }
    }

    /// A 40 ft container seen from the side, with the game's name painted on it.
    fn logo_container(&self, x: f32, y: f32, w: f32, h: f32, l: &Layout) {
        let c = l.cell;
        let body = livery(Kind::I);
        draw_rectangle(x, y, w, h, body);
        // Corrugated side panels.
        let rib = c * 0.28;
        let mut rx = x + c * 0.3;
        while rx < x + w - c * 0.35 {
            draw_rectangle(rx, y + h * 0.1, rib * 0.45, h * 0.8, mix(body, WHITE, 0.12));
            draw_rectangle(
                rx + rib * 0.45,
                y + h * 0.1,
                rib * 0.12,
                h * 0.8,
                mix(body, BLACK, 0.25),
            );
            rx += rib;
        }
        // Rails, posts and corner castings.
        draw_rectangle(x, y, w, h * 0.1, mix(body, WHITE, 0.2));
        draw_rectangle(x, y + h * 0.9, w, h * 0.1, mix(body, BLACK, 0.35));
        for px in [x, x + w - c * 0.3] {
            draw_rectangle(px, y, c * 0.3, h, mix(body, BLACK, 0.25));
        }
        let cc = c * 0.3;
        for (ccx, ccy) in [
            (x, y),
            (x + w - cc, y),
            (x, y + h - cc),
            (x + w - cc, y + h - cc),
        ] {
            draw_rectangle(ccx, ccy, cc, cc, mix(body, BLACK, 0.55));
        }
        draw_rectangle_lines(x, y, w, h, 1.5, mix(body, BLACK, 0.65));

        // The name, painted large, plus the owner code real containers carry.
        let mut size = l.t48();
        let tw = self.measure("Stackfall", size, Weight::Bold).width;
        if tw > w * 0.78 {
            size *= w * 0.78 / tw;
        }
        self.text_centered(
            "Stackfall",
            x + w / 2.0,
            y + h * 0.6,
            size,
            1.0,
            Weight::Bold,
            CHALK,
        );
        let code = "SFLU 261129 0";
        let cw = self.measure(code, l.t12() * 0.85, Weight::Bold).width;
        self.text(
            code,
            x + w - c * 0.5 - cw,
            y + h * 0.1 + l.t12(),
            l.t12() * 0.85,
            Weight::Bold,
            alpha(CHALK, 0.8),
        );
    }
}

/// "75.4" seconds → "1:15"
fn format_time(seconds: f32) -> String {
    let s = seconds.max(0.0) as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

/// 0 when the stack is low, rising to 1 when it's within four rows of the top.
fn stack_danger(game: &Game) -> f32 {
    let top = (HIDDEN_ROWS..HEIGHT).find(|&y| game.board.row(y).iter().any(Option::is_some));
    match top {
        None => 0.0,
        Some(y) => {
            let free = (y - HIDDEN_ROWS) as f32; // empty visible rows above the stack
            (1.0 - (free - 4.0) / 6.0).clamp(0.0, 1.0)
        }
    }
}

// ---------- drawing helpers ----------

/// Clip drawing to a rectangle in logical pixels. macroquad's scissor takes physical pixels.
fn clip_to(x: f32, y: f32, w: f32, h: f32) {
    let d = screen_dpi_scale();
    let rect = (
        (x * d).floor() as i32,
        (y * d).floor() as i32,
        (w * d).ceil() as i32,
        (h * d).ceil() as i32,
    );
    // SAFETY: only called from the main loop, where macroquad's context is live.
    unsafe { get_internal_gl() }.quad_gl.scissor(Some(rect));
}

fn unclip() {
    // SAFETY: as above.
    unsafe { get_internal_gl() }.quad_gl.scissor(None);
}

/// The end face of a shipping container: corner posts, two doors, locking bars and corner castings.
pub fn container(x: f32, y: f32, s: f32, color: Color, opacity: f32) {
    if s <= 1.0 || opacity <= 0.0 {
        return;
    }
    let o = |c: Color| alpha(c, opacity);
    let gap = (s * 0.04).max(1.0);
    let (x0, y0, w, h) = (x + gap / 2.0, y + gap / 2.0, s - gap, s - gap);

    draw_rectangle(x0, y0, w, h, o(color));
    // Frame: lighter top rail (sun from above), darker posts and bottom rail.
    let rail = h * 0.09;
    let post = w * 0.1;
    draw_rectangle(x0, y0, w, rail, o(mix(color, WHITE, 0.22)));
    draw_rectangle(x0, y0 + h - rail, w, rail, o(mix(color, BLACK, 0.35)));
    draw_rectangle(x0, y0, post, h, o(mix(color, BLACK, 0.22)));
    draw_rectangle(x0 + w - post, y0, post, h, o(mix(color, BLACK, 0.22)));

    // Door seam and locking bars.
    let line = (s * 0.035).max(1.0);
    draw_rectangle(
        x0 + w / 2.0 - line / 2.0,
        y0 + rail,
        line,
        h - 2.0 * rail,
        o(mix(color, BLACK, 0.45)),
    );
    let bar = o(mix(color, WHITE, 0.3));
    for fx in [0.3, 0.4, 0.6, 0.7] {
        draw_rectangle(
            x0 + w * fx - line / 2.0,
            y0 + rail,
            line,
            h - 2.0 * rail,
            bar,
        );
    }
    // Handles on the inner bars.
    for fx in [0.4, 0.6] {
        draw_rectangle(
            x0 + w * fx - line * 1.2,
            y0 + h * 0.56,
            line * 2.4,
            h * 0.05,
            o(mix(color, BLACK, 0.5)),
        );
    }

    // Corner castings.
    let cc = s * 0.12;
    let cast = o(mix(color, BLACK, 0.55));
    for (cx, cy) in [
        (x0, y0),
        (x0 + w - cc, y0),
        (x0, y0 + h - cc),
        (x0 + w - cc, y0 + h - cc),
    ] {
        draw_rectangle(cx, cy, cc, cc, cast);
    }

    // A dark edge keeps every livery distinct against the light concrete too.
    draw_rectangle_lines(x0, y0, w, h, 1.0, o(mix(color, BLACK, 0.65)));
}

fn quad(a: Vec2, b: Vec2, c: Vec2, d: Vec2, color: Color) {
    draw_triangle(a, b, c, color);
    draw_triangle(a, c, d, color);
}

/// Diagonal yellow/black hazard stripes filling a rectangle.
fn hazard_band(x: f32, y: f32, w: f32, h: f32, light: Color, dark: Color) {
    draw_rectangle(x, y, w, h, light);
    let period = h * 1.6;
    let mut sx = x - h;
    let clamp = |v: f32| v.clamp(x, x + w);
    while sx < x + w {
        let (b0, b1) = (sx, sx + period / 2.0);
        let (t0, t1) = (sx + h, sx + h + period / 2.0);
        quad(
            vec2(clamp(t0), y),
            vec2(clamp(t1), y),
            vec2(clamp(b1), y + h),
            vec2(clamp(b0), y + h),
            dark,
        );
        sx += period;
    }
}

fn dashed_line(from: Vec2, to: Vec2, th: f32, dash: f32, color: Color) {
    let d = to - from;
    let len = d.length();
    if len <= 0.0 {
        return;
    }
    let dir = d / len;
    let mut t = 0.0;
    while t < len {
        let a = from + dir * t;
        let b = from + dir * (t + dash).min(len);
        draw_line(a.x, a.y, b.x, b.y, th, color);
        t += dash * 2.0;
    }
}

#[allow(clippy::too_many_arguments)]
fn dashed_rect(x: f32, y: f32, w: f32, h: f32, th: f32, dash: f32, color: Color) {
    let (a, b, c, d) = (
        vec2(x, y),
        vec2(x + w, y),
        vec2(x + w, y + h),
        vec2(x, y + h),
    );
    dashed_line(a, b, th, dash, color);
    dashed_line(b, c, th, dash, color);
    dashed_line(c, d, th, dash, color);
    dashed_line(d, a, th, dash, color);
}

#[cfg(test)]
mod tests {
    use super::{format_time, group_digits};

    #[test]
    fn formats_play_time() {
        assert_eq!(format_time(0.0), "0:00");
        assert_eq!(format_time(9.9), "0:09");
        assert_eq!(format_time(75.4), "1:15");
        assert_eq!(format_time(3600.0), "60:00");
    }

    #[test]
    fn groups_thousands_with_spaces() {
        assert_eq!(group_digits(0), "0");
        assert_eq!(group_digits(999), "999");
        assert_eq!(group_digits(48210), "48 210");
        assert_eq!(group_digits(1234567), "1 234 567");
    }
}
