//! Piece definitions: shapes (ported from tetris-cpp `Piece.cpp`) and SRS wall-kick tables.

/// The seven pieces. Order matches the original C++ `TetrominoType` enum.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    I,
    O,
    T,
    S,
    Z,
    J,
    L,
}

impl Kind {
    pub const ALL: [Kind; 7] = [
        Kind::I,
        Kind::O,
        Kind::T,
        Kind::S,
        Kind::Z,
        Kind::J,
        Kind::L,
    ];

    pub fn index(self) -> usize {
        self as usize
    }

    /// Cell offsets for a rotation state (0 = spawn, 1 = R, 2 = 180, 3 = L), y pointing down.
    pub fn cells(self, rotation: u8) -> [(i32, i32); 4] {
        SHAPES[self.index()][(rotation % 4) as usize]
    }
}

type RotationSet = [[(i32, i32); 4]; 4];

/// Same tables as tetris-cpp `kShapes`: 4x4 boxes, y down, SRS orientation.
const SHAPES: [RotationSet; 7] = [
    // I
    [
        [(0, 1), (1, 1), (2, 1), (3, 1)],
        [(2, 0), (2, 1), (2, 2), (2, 3)],
        [(0, 2), (1, 2), (2, 2), (3, 2)],
        [(1, 0), (1, 1), (1, 2), (1, 3)],
    ],
    // O
    [
        [(1, 0), (2, 0), (1, 1), (2, 1)],
        [(1, 0), (2, 0), (1, 1), (2, 1)],
        [(1, 0), (2, 0), (1, 1), (2, 1)],
        [(1, 0), (2, 0), (1, 1), (2, 1)],
    ],
    // T
    [
        [(1, 0), (0, 1), (1, 1), (2, 1)],
        [(1, 0), (1, 1), (2, 1), (1, 2)],
        [(0, 1), (1, 1), (2, 1), (1, 2)],
        [(1, 0), (0, 1), (1, 1), (1, 2)],
    ],
    // S
    [
        [(1, 0), (2, 0), (0, 1), (1, 1)],
        [(1, 0), (1, 1), (2, 1), (2, 2)],
        [(1, 1), (2, 1), (0, 2), (1, 2)],
        [(0, 0), (0, 1), (1, 1), (1, 2)],
    ],
    // Z
    [
        [(0, 0), (1, 0), (1, 1), (2, 1)],
        [(2, 0), (1, 1), (2, 1), (1, 2)],
        [(0, 1), (1, 1), (1, 2), (2, 2)],
        [(1, 0), (0, 1), (1, 1), (0, 2)],
    ],
    // J
    [
        [(0, 0), (0, 1), (1, 1), (2, 1)],
        [(1, 0), (2, 0), (1, 1), (1, 2)],
        [(0, 1), (1, 1), (2, 1), (2, 2)],
        [(1, 0), (1, 1), (0, 2), (1, 2)],
    ],
    // L
    [
        [(2, 0), (0, 1), (1, 1), (2, 1)],
        [(1, 0), (1, 1), (1, 2), (2, 2)],
        [(0, 1), (1, 1), (2, 1), (0, 2)],
        [(0, 0), (1, 0), (1, 1), (1, 2)],
    ],
];

/// SRS kick offsets exactly as published (x right, **y up**), indexed by
/// [from_rotation][clockwise ? 0 : 1]. Use [`kicks`] to get y-down values for the board.
const JLSTZ_KICKS_YUP: [[[(i32, i32); 5]; 2]; 4] = [
    // from 0: 0->R, 0->L
    [
        [(0, 0), (-1, 0), (-1, 1), (0, -2), (-1, -2)],
        [(0, 0), (1, 0), (1, 1), (0, -2), (1, -2)],
    ],
    // from R: R->2, R->0
    [
        [(0, 0), (1, 0), (1, -1), (0, 2), (1, 2)],
        [(0, 0), (1, 0), (1, -1), (0, 2), (1, 2)],
    ],
    // from 2: 2->L, 2->R
    [
        [(0, 0), (1, 0), (1, 1), (0, -2), (1, -2)],
        [(0, 0), (-1, 0), (-1, 1), (0, -2), (-1, -2)],
    ],
    // from L: L->0, L->2
    [
        [(0, 0), (-1, 0), (-1, -1), (0, 2), (-1, 2)],
        [(0, 0), (-1, 0), (-1, -1), (0, 2), (-1, 2)],
    ],
];

const I_KICKS_YUP: [[[(i32, i32); 5]; 2]; 4] = [
    // from 0: 0->R, 0->L
    [
        [(0, 0), (-2, 0), (1, 0), (-2, -1), (1, 2)],
        [(0, 0), (-1, 0), (2, 0), (-1, 2), (2, -1)],
    ],
    // from R: R->2, R->0
    [
        [(0, 0), (-1, 0), (2, 0), (-1, 2), (2, -1)],
        [(0, 0), (2, 0), (-1, 0), (2, 1), (-1, -2)],
    ],
    // from 2: 2->L, 2->R
    [
        [(0, 0), (2, 0), (-1, 0), (2, 1), (-1, -2)],
        [(0, 0), (1, 0), (-2, 0), (1, -2), (-2, 1)],
    ],
    // from L: L->0, L->2
    [
        [(0, 0), (1, 0), (-2, 0), (1, -2), (-2, 1)],
        [(0, 0), (-2, 0), (1, 0), (-2, -1), (1, 2)],
    ],
];

/// Kick offsets to try, in order, converted to the board's y-down coordinates.
pub fn kicks(kind: Kind, from: u8, clockwise: bool) -> [(i32, i32); 5] {
    let dir = if clockwise { 0 } else { 1 };
    let table = match kind {
        Kind::O => return [(0, 0); 5],
        Kind::I => &I_KICKS_YUP,
        _ => &JLSTZ_KICKS_YUP,
    };
    table[(from % 4) as usize][dir].map(|(x, y)| (x, -y))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ccw_tables_invert_cw_tables() {
        // SRS property: kicks for A->B are the negation of B->A.
        for kind in [Kind::I, Kind::T] {
            for from in 0..4u8 {
                let to = (from + 1) % 4;
                let cw = kicks(kind, from, true);
                let back = kicks(kind, to, false);
                for i in 0..5 {
                    assert_eq!(
                        (cw[i].0, cw[i].1),
                        (-back[i].0, -back[i].1),
                        "{kind:?} {from}"
                    );
                }
            }
        }
    }

    #[test]
    fn y_is_flipped_for_board() {
        // Published 0->R JLSTZ test #3 is (-1, +1) meaning "left and UP"; on a y-down board that is (-1, -1).
        assert_eq!(kicks(Kind::T, 0, true)[2], (-1, -1));
    }
}
