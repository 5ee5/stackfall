//! The playfield. Port of tetris-cpp `Board.cpp`, plus two hidden rows above the visible area.

use super::piece::Kind;

pub const WIDTH: usize = 10;
pub const VISIBLE_HEIGHT: usize = 20;
/// Rows above the visible field where pieces spawn.
pub const HIDDEN_ROWS: usize = 2;
pub const HEIGHT: usize = VISIBLE_HEIGHT + HIDDEN_ROWS;

pub type Cell = Option<Kind>;

#[derive(Clone, Debug)]
pub struct Board {
    cells: [[Cell; WIDTH]; HEIGHT],
}

impl Default for Board {
    fn default() -> Self {
        Self::new()
    }
}

impl Board {
    pub fn new() -> Self {
        Self {
            cells: [[None; WIDTH]; HEIGHT],
        }
    }

    pub fn reset(&mut self) {
        *self = Self::new();
    }

    pub fn is_inside(x: i32, y: i32) -> bool {
        x >= 0 && (x as usize) < WIDTH && y >= 0 && (y as usize) < HEIGHT
    }

    pub fn get(&self, x: i32, y: i32) -> Cell {
        if Self::is_inside(x, y) {
            self.cells[y as usize][x as usize]
        } else {
            None
        }
    }

    pub fn set(&mut self, x: i32, y: i32, cell: Cell) {
        if Self::is_inside(x, y) {
            self.cells[y as usize][x as usize] = cell;
        }
    }

    pub fn is_filled(&self, x: i32, y: i32) -> bool {
        self.get(x, y).is_some()
    }

    pub fn can_place(&self, kind: Kind, rotation: u8, ox: i32, oy: i32) -> bool {
        kind.cells(rotation).iter().all(|&(cx, cy)| {
            let (x, y) = (ox + cx, oy + cy);
            Self::is_inside(x, y) && !self.is_filled(x, y)
        })
    }

    pub fn lock_piece(&mut self, kind: Kind, rotation: u8, ox: i32, oy: i32) {
        for (cx, cy) in kind.cells(rotation) {
            self.set(ox + cx, oy + cy, Some(kind));
        }
    }

    /// Full rows, bottom to top (same order as the C++ version).
    pub fn full_rows(&self) -> Vec<usize> {
        (0..HEIGHT)
            .rev()
            .filter(|&y| self.cells[y].iter().all(Option::is_some))
            .collect()
    }

    pub fn clear_rows(&mut self, rows: &[usize]) {
        if rows.is_empty() {
            return;
        }
        let mut cleared = [false; HEIGHT];
        for &r in rows {
            if r < HEIGHT {
                cleared[r] = true;
            }
        }
        let mut write = HEIGHT as i32 - 1;
        for read in (0..HEIGHT).rev() {
            if !cleared[read] {
                self.cells[write as usize] = self.cells[read];
                write -= 1;
            }
        }
        while write >= 0 {
            self.cells[write as usize] = [None; WIDTH];
            write -= 1;
        }
    }

    pub fn row(&self, y: usize) -> &[Cell; WIDTH] {
        &self.cells[y]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fill_row(b: &mut Board, y: usize, kind: Kind) {
        for x in 0..WIDTH {
            b.set(x as i32, y as i32, Some(kind));
        }
    }

    #[test]
    fn clears_non_adjacent_rows_and_compacts() {
        let mut b = Board::new();
        let bottom = HEIGHT - 1;
        fill_row(&mut b, bottom, Kind::I);
        b.set(0, (bottom - 1) as i32, Some(Kind::T)); // partial row, survives
        fill_row(&mut b, bottom - 2, Kind::O);
        b.set(5, (bottom - 3) as i32, Some(Kind::S)); // partial row, survives

        let rows = b.full_rows();
        assert_eq!(rows, vec![bottom, bottom - 2]);
        b.clear_rows(&rows);

        assert_eq!(b.get(0, bottom as i32), Some(Kind::T));
        assert_eq!(b.get(1, bottom as i32), None);
        assert_eq!(b.get(5, (bottom - 1) as i32), Some(Kind::S));
        assert!(b.full_rows().is_empty());
        for y in 0..bottom - 1 {
            assert!(
                b.row(y).iter().all(Option::is_none),
                "row {y} should be empty"
            );
        }
    }

    #[test]
    fn can_place_respects_walls_and_blocks() {
        let mut b = Board::new();
        assert!(b.can_place(Kind::I, 0, 0, 0));
        assert!(!b.can_place(Kind::I, 0, -1, 0));
        assert!(!b.can_place(Kind::I, 0, 7, 0));
        b.set(1, 1, Some(Kind::Z));
        assert!(!b.can_place(Kind::I, 0, 0, 0));
    }
}
