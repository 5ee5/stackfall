//! All drawing. Layout is recomputed every frame from the window size, so resizing just works.

use macroquad::color::hsl_to_rgb;
use macroquad::prelude::*;

use crate::core::game::{CLEAR_DURATION, NEXT_PREVIEWS};
use crate::core::{Game, Kind, Phase, HEIGHT, HIDDEN_ROWS, VISIBLE_HEIGHT, WIDTH};
use crate::fx::Fx;

/// Stackfall's own neon palette.
pub fn palette(kind: Kind) -> Color {
    match kind {
        Kind::I => Color::from_hex(0x2EE6D6), // teal
        Kind::O => Color::from_hex(0xFFC23D), // amber
        Kind::T => Color::from_hex(0xB26BFF), // violet
        Kind::S => Color::from_hex(0x7CF25A), // lime
        Kind::Z => Color::from_hex(0xFF5C7A), // coral
        Kind::J => Color::from_hex(0x4C8DFF), // azure
        Kind::L => Color::from_hex(0xFF8A3D), // tangerine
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

fn grey(c: Color) -> Color {
    let l = c.r * 0.3 + c.g * 0.59 + c.b * 0.11;
    Color::new(l * 0.55, l * 0.58, l * 0.65, c.a)
}

fn alpha(c: Color, a: f32) -> Color {
    Color::new(c.r, c.g, c.b, c.a * a)
}

/// Hue of the current level, used for the background and well glow.
fn level_hue(level: u32) -> f32 {
    (0.62 + (level as f32 - 1.0) * 0.083).fract()
}

pub struct Layout {
    pub cell: f32,
    pub board: Vec2,
    pub left: Vec2,
    pub right: Vec2,
    pub panel_w: f32,
}

impl Layout {
    fn compute(shake: Vec2) -> Self {
        let (sw, sh) = (screen_width(), screen_height());
        // Board 10 wide + two 5.5-cell side panels + gaps ≈ 24 cells wide; 20 rows + margins tall.
        let cell = (sh * 0.86 / VISIBLE_HEIGHT as f32)
            .min(sw / 24.5)
            .floor()
            .max(8.0);
        let board_w = WIDTH as f32 * cell;
        let board_h = VISIBLE_HEIGHT as f32 * cell;
        let panel_w = cell * 5.5;
        let gap = cell * 0.9;
        let s = shake * cell * 0.7;
        let board = vec2(
            ((sw - board_w) / 2.0).floor(),
            ((sh - board_h) / 2.0).floor(),
        ) + s;
        Self {
            cell,
            board,
            left: vec2(board.x - gap - panel_w, board.y),
            right: vec2(board.x + board_w + gap, board.y),
            panel_w,
        }
    }

    /// Screen position of a board cell (board y includes the hidden rows).
    fn cell_pos(&self, x: f32, y: f32) -> Vec2 {
        vec2(
            self.board.x + x * self.cell,
            self.board.y + (y - HIDDEN_ROWS as f32) * self.cell,
        )
    }
}

pub struct Renderer {
    font: Option<Font>,
}

impl Renderer {
    pub fn new(font: Option<Font>) -> Self {
        Self { font }
    }

    /// Arrow and dot glyphs only exist in the TTF; macroquad's built-in font is ASCII.
    fn glyph<'a>(&self, fancy: &'a str, plain: &'a str) -> &'a str {
        if self.font.is_some() {
            fancy
        } else {
            plain
        }
    }

    // ---------- primitives ----------

    fn text_size(&self, s: &str, size: f32) -> Vec2 {
        let d = measure_text(s, self.font.as_ref(), size.round().max(1.0) as u16, 1.0);
        vec2(d.width, d.offset_y)
    }

    fn text(&self, s: &str, x: f32, y: f32, size: f32, color: Color) {
        draw_text_ex(
            s,
            x,
            y,
            TextParams {
                font: self.font.as_ref(),
                font_size: size.round().max(1.0) as u16,
                color,
                ..Default::default()
            },
        );
    }

    /// Text centred on `cx`, with its vertical middle at `cy`. `scale` enlarges without re-rasterizing.
    fn text_centered(&self, s: &str, cx: f32, cy: f32, size: f32, scale: f32, color: Color) {
        let base = size.round().max(1.0) as u16;
        let d = measure_text(s, self.font.as_ref(), base, scale);
        let params = TextParams {
            font: self.font.as_ref(),
            font_size: base,
            font_scale: scale,
            color,
            ..Default::default()
        };
        // Soft shadow for legibility over busy backgrounds.
        let sh = (size * 0.06).max(1.0);
        let shadow = TextParams {
            color: Color::new(0.0, 0.0, 0.0, color.a * 0.55),
            ..params.clone()
        };
        draw_text_ex(
            s,
            cx - d.width / 2.0 + sh,
            cy + d.offset_y / 2.0 + sh,
            shadow,
        );
        draw_text_ex(s, cx - d.width / 2.0, cy + d.offset_y / 2.0, params);
    }

    // ---------- frame ----------

    pub fn draw(&self, game: &Game, fx: &Fx, muted: bool, music_on: bool) {
        let l = Layout::compute(fx.shake);
        let hue = level_hue(game.level);

        self.draw_background(fx, hue, &l);
        self.draw_well(fx, hue, &l);
        self.draw_trails(fx, &l);
        self.draw_stack(game, &l);
        if matches!(game.phase, Phase::Playing) {
            self.draw_ghost_and_active(game, fx, &l);
        }
        self.draw_lock_flashes(fx, &l);
        self.draw_particles(fx, &l);
        self.draw_hold(game, &l);
        self.draw_next(game, &l);
        self.draw_stats(game, fx, &l);
        self.draw_controls(&l, muted, music_on);
        self.draw_popups_and_banners(fx, &l);

        if game.paused {
            self.draw_pause(&l);
        } else if let Phase::GameOver(t) = game.phase {
            self.draw_game_over(game, t, &l);
        }
    }

    fn draw_background(&self, fx: &Fx, hue: f32, l: &Layout) {
        let (sw, sh) = (screen_width(), screen_height());
        let top = hsl_to_rgb(hue, 0.55, 0.12);
        let bottom = hsl_to_rgb((hue + 0.08).fract(), 0.6, 0.04);
        let v = |x: f32, y: f32, c: Color| Vertex::new(x, y, 0.0, 0.0, 0.0, c);
        draw_mesh(&Mesh {
            vertices: vec![
                v(0.0, 0.0, top),
                v(sw, 0.0, top),
                v(sw, sh, bottom),
                v(0.0, sh, bottom),
            ],
            indices: vec![0, 1, 2, 0, 2, 3],
            texture: None,
        });

        // Twinkling stars.
        for s in &fx.stars {
            let tw = 0.35 + 0.65 * (fx.time * 1.3 + s.phase).sin().abs();
            draw_circle(
                s.pos.x * sw,
                s.pos.y * sh,
                s.size,
                Color::new(0.8, 0.9, 1.0, 0.25 * tw),
            );
        }

        // Large, faint drifting piece silhouettes.
        let tint = hsl_to_rgb((hue + 0.5).fract(), 0.6, 0.7);
        for p in &fx.bg_pieces {
            let c = l.cell * 1.6 * p.scale;
            let origin = vec2(p.pos.x * sw, p.pos.y * sh);
            for (x, y) in p.kind.cells(p.rotation) {
                let pos = origin + vec2(x as f32, y as f32) * c;
                draw_rectangle_lines(
                    pos.x,
                    pos.y,
                    c - 2.0,
                    c - 2.0,
                    2.0,
                    alpha(tint, p.alpha * 2.0),
                );
                draw_rectangle(pos.x, pos.y, c - 2.0, c - 2.0, alpha(tint, p.alpha * 0.5));
            }
        }
    }

    fn draw_panel(&self, pos: Vec2, w: f32, h: f32, title: &str, l: &Layout) {
        let r = l.cell * 0.35;
        rounded_rect(pos.x, pos.y, w, h, r, Color::new(0.03, 0.04, 0.09, 0.72));
        rounded_rect_outline(pos.x, pos.y, w, h, r, 1.5, Color::new(1.0, 1.0, 1.0, 0.10));
        if !title.is_empty() {
            self.text(
                title,
                pos.x + l.cell * 0.45,
                pos.y + l.cell * 0.85,
                l.cell * 0.5,
                Color::new(0.75, 0.82, 1.0, 0.75),
            );
        }
    }

    fn draw_well(&self, fx: &Fx, hue: f32, l: &Layout) {
        let w = WIDTH as f32 * l.cell;
        let h = VISIBLE_HEIGHT as f32 * l.cell;
        let (x, y) = (l.board.x, l.board.y);

        // Outer glow, stronger right after a level-up.
        let glow = hsl_to_rgb(hue, 0.9, 0.6);
        let pulse = fx.level_pulse;
        let breathe = 0.5 + 0.5 * (fx.time * 2.0).sin();
        for i in 1..=6 {
            let g = i as f32 * l.cell * 0.09 * (1.0 + pulse);
            let a = (0.05 + pulse * 0.08 + breathe * 0.01) * (1.0 - i as f32 / 7.0);
            draw_rectangle_lines(
                x - g,
                y - g,
                w + 2.0 * g,
                h + 2.0 * g,
                l.cell * 0.1,
                alpha(glow, a),
            );
        }

        draw_rectangle(x, y, w, h, Color::new(0.02, 0.025, 0.06, 0.88));
        // Subtle vertical sheen.
        draw_rectangle(x, y, w * 0.5, h, Color::new(1.0, 1.0, 1.0, 0.012));

        let grid = Color::new(0.6, 0.7, 1.0, 0.05);
        for cx in 1..WIDTH {
            let gx = x + cx as f32 * l.cell;
            draw_line(gx, y, gx, y + h, 1.0, grid);
        }
        for cy in 1..VISIBLE_HEIGHT {
            let gy = y + cy as f32 * l.cell;
            draw_line(x, gy, x + w, gy, 1.0, grid);
        }

        draw_rectangle_lines(
            x - 2.0,
            y - 2.0,
            w + 4.0,
            h + 4.0,
            2.0,
            alpha(mix(glow, WHITE, 0.4), 0.55 + pulse * 0.4),
        );
    }

    fn draw_stack(&self, game: &Game, l: &Layout) {
        let clearing = match game.phase {
            Phase::Clearing(t) => Some((t / CLEAR_DURATION).clamp(0.0, 1.0)),
            _ => None,
        };
        let over_t = match game.phase {
            Phase::GameOver(t) => Some(t),
            _ => None,
        };

        for y in HIDDEN_ROWS..HEIGHT {
            let is_clearing = clearing.is_some() && game.pending_rows.contains(&y);
            // Game over: rows turn grey from the bottom up.
            let greyed = over_t.is_some_and(|t| (HEIGHT - 1 - y) as f32 <= t * 28.0);
            for (x, cell) in game.board.row(y).iter().enumerate() {
                let Some(kind) = cell else { continue };
                let mut color = palette(*kind);
                if greyed {
                    color = grey(color);
                }
                let p = l.cell_pos(x as f32, y as f32);
                if let (true, Some(t)) = (is_clearing, clearing) {
                    // Swell slightly, go white, then collapse.
                    let scale = if t < 0.35 {
                        1.0 + t * 0.25
                    } else {
                        (1.0 - (t - 0.35) / 0.65).max(0.0) * 1.09
                    };
                    let s = l.cell * scale;
                    let off = (l.cell - s) / 2.0;
                    draw_block(
                        p.x + off,
                        p.y + off,
                        s,
                        mix(color, WHITE, (t * 2.0).min(1.0)),
                        1.0,
                    );
                } else {
                    draw_block(p.x, p.y, l.cell, color, 1.0);
                }
            }
            if let (true, Some(t)) = (is_clearing, clearing) {
                let p = l.cell_pos(0.0, y as f32);
                let a = (1.0 - t) * 0.6;
                let w = WIDTH as f32 * l.cell;
                draw_rectangle(
                    p.x - l.cell * 0.3,
                    p.y - l.cell * 0.1,
                    w + l.cell * 0.6,
                    l.cell * 1.2,
                    Color::new(1.0, 1.0, 1.0, a * 0.35),
                );
                draw_rectangle(
                    p.x,
                    p.y + l.cell * 0.35,
                    w,
                    l.cell * 0.3,
                    Color::new(1.0, 1.0, 1.0, a),
                );
            }
        }
    }

    fn draw_ghost_and_active(&self, game: &Game, fx: &Fx, l: &Layout) {
        let a = game.active;
        let color = palette(a.kind);

        // Ghost
        let gy = game.ghost_y();
        if gy != a.y {
            for (cx, cy) in a.kind.cells(a.rotation) {
                let (x, y) = (a.x + cx, gy + cy);
                if y < HIDDEN_ROWS as i32 {
                    continue;
                }
                let p = l.cell_pos(x as f32, y as f32);
                let inset = l.cell * 0.08;
                draw_rectangle(
                    p.x + inset,
                    p.y + inset,
                    l.cell - 2.0 * inset,
                    l.cell - 2.0 * inset,
                    alpha(color, 0.10),
                );
                draw_rectangle_lines(
                    p.x + inset,
                    p.y + inset,
                    l.cell - 2.0 * inset,
                    l.cell - 2.0 * inset,
                    (l.cell * 0.07).max(1.5),
                    alpha(color, 0.55),
                );
            }
        }

        // Active piece at its smoothed position, with a soft glow.
        let vis = fx.piece_visual;
        let lock = game.lock_progress();
        let hidden = HIDDEN_ROWS as f32;
        for (cx, cy) in a.kind.cells(a.rotation) {
            let (x, y) = (vis.x + cx as f32, vis.y + cy as f32);
            if y < hidden - 0.5 {
                continue;
            }
            let p = l.cell_pos(x, y);
            for i in 1..=3 {
                let g = i as f32 * l.cell * 0.12;
                draw_rectangle(
                    p.x - g,
                    p.y - g,
                    l.cell + 2.0 * g,
                    l.cell + 2.0 * g,
                    alpha(color, 0.045),
                );
            }
        }
        for (cx, cy) in a.kind.cells(a.rotation) {
            let (x, y) = (vis.x + cx as f32, vis.y + cy as f32);
            if y < hidden - 0.5 {
                continue;
            }
            let p = l.cell_pos(x, y);
            // Brighten as the lock delay runs out, so you can feel it about to stick.
            let c = mix(
                color,
                WHITE,
                lock * 0.35 * (0.6 + 0.4 * (fx.time * 20.0).sin().abs()),
            );
            draw_block(p.x, p.y, l.cell, c, 1.0);
        }
    }

    fn draw_trails(&self, fx: &Fx, l: &Layout) {
        for t in &fx.trails {
            let k = 1.0 - t.age / 0.28;
            let top = l.board.y + t.y_top.max(0.0) * l.cell;
            let bottom = l.board.y + t.y_bottom * l.cell;
            if bottom <= top {
                continue;
            }
            let x = l.board.x + t.x * l.cell;
            let clear = alpha(t.color, 0.0);
            let strong = alpha(t.color, 0.45 * k);
            let v = |x: f32, y: f32, c: Color| Vertex::new(x, y, 0.0, 0.0, 0.0, c);
            draw_mesh(&Mesh {
                vertices: vec![
                    v(x + l.cell * 0.1, top, clear),
                    v(x + l.cell * 0.9, top, clear),
                    v(x + l.cell * 0.9, bottom, strong),
                    v(x + l.cell * 0.1, bottom, strong),
                ],
                indices: vec![0, 1, 2, 0, 2, 3],
                texture: None,
            });
        }
    }

    fn draw_lock_flashes(&self, fx: &Fx, l: &Layout) {
        for f in &fx.lock_flashes {
            let a = (1.0 - f.age / 0.18) * 0.55;
            for &(x, y) in &f.cells {
                if y < HIDDEN_ROWS as i32 {
                    continue;
                }
                let p = l.cell_pos(x as f32, y as f32);
                draw_rectangle(p.x, p.y, l.cell, l.cell, Color::new(1.0, 1.0, 1.0, a));
            }
        }
    }

    fn draw_particles(&self, fx: &Fx, l: &Layout) {
        for p in &fx.particles {
            let k = 1.0 - p.age / p.life;
            let pos = l.board + p.pos * l.cell;
            let s = p.size * l.cell * (0.4 + 0.6 * k);
            draw_poly(pos.x, pos.y, 4, s, p.rot.to_degrees(), alpha(p.color, k));
            draw_poly(
                pos.x,
                pos.y,
                4,
                s * 2.2,
                p.rot.to_degrees(),
                alpha(p.color, k * 0.12),
            );
        }
    }

    fn draw_mini_piece(&self, kind: Kind, center: Vec2, cell: f32, dim: bool) {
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
        let color = if dim {
            grey(palette(kind))
        } else {
            palette(kind)
        };
        for (x, y) in cells {
            let px = center.x - w / 2.0 + (x - min_x) as f32 * cell;
            let py = center.y - h / 2.0 + (y - min_y) as f32 * cell;
            draw_block(px, py, cell, color, if dim { 0.6 } else { 1.0 });
        }
    }

    fn draw_hold(&self, game: &Game, l: &Layout) {
        let h = l.cell * 4.2;
        self.draw_panel(l.left, l.panel_w, h, "HOLD", l);
        if let Some(k) = game.hold {
            let center = l.left + vec2(l.panel_w / 2.0, h / 2.0 + l.cell * 0.35);
            self.draw_mini_piece(k, center, l.cell * 0.8, game.hold_used);
        }
    }

    fn draw_next(&self, game: &Game, l: &Layout) {
        let first_slot = l.cell * 3.0;
        let slot = l.cell * 2.0;
        let h = l.cell * 1.3 + first_slot + slot * (NEXT_PREVIEWS - 1) as f32 + l.cell * 0.3;
        self.draw_panel(l.right, l.panel_w, h, "NEXT", l);
        let cx = l.right.x + l.panel_w / 2.0;
        let mut y = l.right.y + l.cell * 1.3;
        for (i, &k) in game.queue.iter().enumerate() {
            let (slot_h, cell) = if i == 0 {
                (first_slot, l.cell * 0.85)
            } else {
                (slot, l.cell * 0.55)
            };
            self.draw_mini_piece(k, vec2(cx, y + slot_h / 2.0), cell, false);
            y += slot_h;
        }
    }

    fn draw_stats(&self, game: &Game, fx: &Fx, l: &Layout) {
        let top = l.right.y + l.cell * 13.6;
        let h = VISIBLE_HEIGHT as f32 * l.cell - l.cell * 13.6;
        let pos = vec2(l.right.x, top);
        self.draw_panel(pos, l.panel_w, h, "", l);

        let x = pos.x + l.cell * 0.45;
        let label = Color::new(0.65, 0.72, 0.95, 0.7);
        let value = Color::new(0.97, 0.98, 1.0, 1.0);
        let small = l.cell * 0.42;
        let big = l.cell * 0.78;

        let mut y = top + l.cell * 0.9;
        self.text("SCORE", x, y, small, label);
        y += l.cell * 0.95;
        self.text(
            &format!("{}", fx.shown_score.round() as u64),
            x,
            y,
            big,
            value,
        );
        y += l.cell * 0.8;
        self.text("HIGH", x, y, small, label);
        y += l.cell * 0.7;
        let high_color = if game.score > 0 && game.score >= game.high_score {
            Color::from_hex(0xFFC23D)
        } else {
            value
        };
        self.text(
            &format!("{}", game.high_score),
            x,
            y,
            l.cell * 0.55,
            high_color,
        );

        y += l.cell * 0.85;
        let col2 = x + l.panel_w * 0.5;
        self.text("LEVEL", x, y, small, label);
        self.text("LINES", col2, y, small, label);
        y += l.cell * 0.7;
        self.text(&format!("{}", game.level), x, y, l.cell * 0.55, value);
        self.text(&format!("{}", game.lines), col2, y, l.cell * 0.55, value);

        y += l.cell * 0.55;
        let combo = game.combo.saturating_sub(1);
        let chip_h = l.cell * 0.55;
        let chip_w = l.panel_w * 0.4;
        let on = Color::from_hex(0x2EE6D6);
        self.chip(
            x,
            y,
            chip_w,
            chip_h,
            &format!("COMBO {combo}"),
            combo > 0,
            on,
            l,
        );
        self.chip(
            col2,
            y,
            chip_w,
            chip_h,
            "B2B",
            game.back_to_back,
            Color::from_hex(0xFFC23D),
            l,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn chip(&self, x: f32, y: f32, w: f32, h: f32, s: &str, lit: bool, color: Color, l: &Layout) {
        let r = h / 2.0;
        if lit {
            rounded_rect(x, y, w, h, r, alpha(color, 0.25));
            rounded_rect_outline(x, y, w, h, r, 1.5, alpha(color, 0.9));
        } else {
            rounded_rect_outline(x, y, w, h, r, 1.0, Color::new(1.0, 1.0, 1.0, 0.15));
        }
        let c = if lit {
            WHITE
        } else {
            Color::new(1.0, 1.0, 1.0, 0.3)
        };
        let size = l.cell * 0.34;
        let d = self.text_size(s, size);
        self.text(s, x + (w - d.x) / 2.0, y + h / 2.0 + d.y / 2.0, size, c);
    }

    fn draw_controls(&self, l: &Layout, muted: bool, music_on: bool) {
        let top = l.left.y + l.cell * 4.8;
        let h = l.cell * 8.4;
        let pos = vec2(l.left.x, top);
        self.draw_panel(pos, l.panel_w, h, "KEYS", l);
        let rows = [
            (self.glyph("← →", "LT RT"), "move"),
            (self.glyph("↓", "DOWN"), "soft drop"),
            ("SPACE", "hard drop"),
            (self.glyph("↑ / X", "UP / X"), "rotate"),
            ("Z", "rotate ccw"),
            ("C", "hold"),
            ("P", "pause"),
            ("M", if muted { "unmute" } else { "mute" }),
            ("N", if music_on { "music off" } else { "music on" }),
            ("Q", "quit"),
        ];
        let size = l.cell * 0.34;
        let mut y = top + l.cell * 1.55;
        for (k, v) in rows {
            self.text(
                k,
                pos.x + l.cell * 0.45,
                y,
                size,
                Color::new(0.95, 0.97, 1.0, 0.9),
            );
            self.text(
                v,
                pos.x + l.cell * 2.25,
                y,
                size,
                Color::new(0.65, 0.72, 0.95, 0.65),
            );
            y += l.cell * 0.68;
        }

        // Title under the panels.
        let ty = top + h + l.cell * 1.3;
        let hue_shift = Color::from_hex(0x2EE6D6);
        self.text("STACK", pos.x + l.cell * 0.2, ty, l.cell * 0.95, hue_shift);
        let d = self.text_size("STACK", l.cell * 0.95);
        self.text(
            "FALL",
            pos.x + l.cell * 0.2 + d.x,
            ty,
            l.cell * 0.95,
            Color::from_hex(0xFF5C7A),
        );
    }

    fn draw_popups_and_banners(&self, fx: &Fx, l: &Layout) {
        for p in &fx.popups {
            let k = 1.0 - p.age / 1.1;
            let pos = l.board + p.pos * l.cell;
            let pop = 1.0 + (1.0 - (p.age * 6.0).min(1.0)) * 0.6;
            self.text_centered(
                &p.text,
                pos.x,
                pos.y,
                l.cell * 0.8,
                pop,
                alpha(p.color, k.min(1.0)),
            );
        }

        let cx = l.board.x + WIDTH as f32 * l.cell / 2.0;
        let banners = [
            (&fx.banner, l.cell * 4.0, l.cell * 0.85),
            (&fx.level_banner, l.cell * 5.3, l.cell * 0.65),
        ];
        for (b, offset, size) in banners {
            let Some(b) = b else { continue };
            // Pop in with overshoot, hold, fade out.
            let t = b.age;
            let scale = if t < 0.18 {
                0.4 + (t / 0.18) * 0.85
            } else {
                1.0 + 0.25 * (-(t - 0.18) * 12.0).exp()
            };
            let a = if t > 1.2 {
                (1.0 - (t - 1.2) / 0.4).max(0.0)
            } else {
                1.0
            };
            self.text_centered(
                &b.text,
                cx,
                l.board.y + offset,
                size,
                scale,
                alpha(b.color, a),
            );
        }
    }

    fn overlay(&self, l: &Layout, a: f32) {
        draw_rectangle(
            0.0,
            0.0,
            screen_width(),
            screen_height(),
            Color::new(0.0, 0.0, 0.03, a * 0.45),
        );
        let w = WIDTH as f32 * l.cell;
        let h = VISIBLE_HEIGHT as f32 * l.cell;
        draw_rectangle(
            l.board.x,
            l.board.y,
            w,
            h,
            Color::new(0.01, 0.01, 0.04, a * 0.6),
        );
    }

    fn draw_pause(&self, l: &Layout) {
        self.overlay(l, 1.0);
        // Hide the stack while paused.
        let w = WIDTH as f32 * l.cell;
        let h = VISIBLE_HEIGHT as f32 * l.cell;
        draw_rectangle(
            l.board.x,
            l.board.y,
            w,
            h,
            Color::new(0.02, 0.025, 0.06, 0.92),
        );
        let cx = l.board.x + w / 2.0;
        let cy = l.board.y + h / 2.0;
        self.text_centered("PAUSED", cx, cy - l.cell, l.cell * 1.3, 1.0, WHITE);
        let hint = self.glyph(
            "P resume  ·  R restart  ·  Q quit",
            "P resume - R restart - Q quit",
        );
        self.text_centered(
            hint,
            cx,
            cy + l.cell * 0.6,
            l.cell * 0.4,
            1.0,
            Color::new(0.75, 0.8, 1.0, 0.8),
        );
    }

    fn draw_game_over(&self, game: &Game, t: f32, l: &Layout) {
        let a = ((t - 0.5) / 0.4).clamp(0.0, 1.0);
        if a <= 0.0 {
            return;
        }
        self.overlay(l, a);
        let w = WIDTH as f32 * l.cell;
        let h = VISIBLE_HEIGHT as f32 * l.cell;
        let cx = l.board.x + w / 2.0;
        let cy = l.board.y + h / 2.0;
        let pulse = 1.0 + 0.04 * (t * 4.0).sin();
        self.text_centered(
            "GAME OVER",
            cx,
            cy - l.cell * 2.0,
            l.cell * 1.15,
            pulse,
            alpha(Color::from_hex(0xFF5C7A), a),
        );
        self.text_centered(
            &format!("SCORE  {}", game.score),
            cx,
            cy - l.cell * 0.3,
            l.cell * 0.6,
            1.0,
            alpha(WHITE, a),
        );
        let best = if game.score > 0 && game.score >= game.high_score {
            "NEW HIGH SCORE!".to_string()
        } else {
            format!("HIGH  {}", game.high_score)
        };
        self.text_centered(
            &best,
            cx,
            cy + l.cell * 0.6,
            l.cell * 0.5,
            1.0,
            alpha(Color::from_hex(0xFFC23D), a),
        );
        let hint = self.glyph("R restart  ·  Q quit", "R restart - Q quit");
        self.text_centered(
            hint,
            cx,
            cy + l.cell * 2.0,
            l.cell * 0.45,
            1.0,
            alpha(Color::new(0.75, 0.8, 1.0, 0.85), a),
        );
    }
}

// ---------- shape helpers ----------

fn quad(a: Vec2, b: Vec2, c: Vec2, d: Vec2, color: Color) {
    draw_triangle(a, b, c, color);
    draw_triangle(a, c, d, color);
}

/// A beveled, glossy block.
pub fn draw_block(x: f32, y: f32, s: f32, color: Color, opacity: f32) {
    if s <= 0.5 {
        return;
    }
    let light = alpha(mix(color, WHITE, 0.45), opacity);
    let side_light = alpha(mix(color, WHITE, 0.2), opacity);
    let dark = alpha(mix(color, BLACK, 0.45), opacity);
    let side_dark = alpha(mix(color, BLACK, 0.3), opacity);
    let b = (s * 0.15).max(1.0);
    let pad = (s * 0.04).max(0.5);
    let (x0, y0, x1, y1) = (x + pad, y + pad, x + s - pad, y + s - pad);
    let (ix0, iy0, ix1, iy1) = (x0 + b, y0 + b, x1 - b, y1 - b);

    quad(
        vec2(x0, y0),
        vec2(x1, y0),
        vec2(ix1, iy0),
        vec2(ix0, iy0),
        light,
    ); // top
    quad(
        vec2(x0, y0),
        vec2(ix0, iy0),
        vec2(ix0, iy1),
        vec2(x0, y1),
        side_light,
    ); // left
    quad(
        vec2(x0, y1),
        vec2(ix0, iy1),
        vec2(ix1, iy1),
        vec2(x1, y1),
        dark,
    ); // bottom
    quad(
        vec2(x1, y0),
        vec2(x1, y1),
        vec2(ix1, iy1),
        vec2(ix1, iy0),
        side_dark,
    ); // right

    // Face with a vertical gradient.
    let top_c = alpha(mix(color, WHITE, 0.12), opacity);
    let bot_c = alpha(mix(color, BLACK, 0.12), opacity);
    let v = |x: f32, y: f32, c: Color| Vertex::new(x, y, 0.0, 0.0, 0.0, c);
    draw_mesh(&Mesh {
        vertices: vec![
            v(ix0, iy0, top_c),
            v(ix1, iy0, top_c),
            v(ix1, iy1, bot_c),
            v(ix0, iy1, bot_c),
        ],
        indices: vec![0, 1, 2, 0, 2, 3],
        texture: None,
    });

    // Gloss strip and a specular glint.
    let fw = ix1 - ix0;
    let fh = iy1 - iy0;
    draw_rectangle(
        ix0,
        iy0,
        fw,
        fh * 0.38,
        Color::new(1.0, 1.0, 1.0, 0.13 * opacity),
    );
    draw_rectangle(
        ix0 + fw * 0.1,
        iy0 + fh * 0.1,
        fw * 0.22,
        fh * 0.12,
        Color::new(1.0, 1.0, 1.0, 0.45 * opacity),
    );
}

fn rounded_points(x: f32, y: f32, w: f32, h: f32, r: f32) -> Vec<Vec2> {
    let r = r.min(w / 2.0).min(h / 2.0);
    let corners = [
        (vec2(x + w - r, y + r), -90.0f32),
        (vec2(x + w - r, y + h - r), 0.0),
        (vec2(x + r, y + h - r), 90.0),
        (vec2(x + r, y + r), 180.0),
    ];
    let seg = 6;
    let mut pts = Vec::with_capacity(4 * (seg + 1));
    for (c, start) in corners {
        for i in 0..=seg {
            let a = (start + 90.0 * i as f32 / seg as f32).to_radians();
            pts.push(c + vec2(a.cos(), a.sin()) * r);
        }
    }
    pts
}

/// Filled rounded rectangle as a single triangle fan (no overdraw, so alpha stays even).
pub fn rounded_rect(x: f32, y: f32, w: f32, h: f32, r: f32, color: Color) {
    let pts = rounded_points(x, y, w, h, r);
    let mut vertices = vec![Vertex::new(x + w / 2.0, y + h / 2.0, 0.0, 0.0, 0.0, color)];
    vertices.extend(
        pts.iter()
            .map(|p| Vertex::new(p.x, p.y, 0.0, 0.0, 0.0, color)),
    );
    let n = pts.len() as u16;
    let mut indices = Vec::with_capacity(n as usize * 3);
    for i in 0..n {
        indices.extend_from_slice(&[0, 1 + i, 1 + (i + 1) % n]);
    }
    draw_mesh(&Mesh {
        vertices,
        indices,
        texture: None,
    });
}

pub fn rounded_rect_outline(x: f32, y: f32, w: f32, h: f32, r: f32, thickness: f32, color: Color) {
    let pts = rounded_points(x, y, w, h, r);
    for i in 0..pts.len() {
        let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
        draw_line(a.x, a.y, b.x, b.y, thickness, color);
    }
}
