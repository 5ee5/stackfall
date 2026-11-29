//! 7-bag randomizer: every run of 7 pieces contains each piece exactly once.

use super::piece::Kind;

/// xorshift64* — tiny, seedable, good enough for shuffling.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        // Avoid the all-zero state, and mix the seed a little.
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// Uniform-ish integer in `0..n`.
    pub fn below(&mut self, n: usize) -> usize {
        (self.next_u64() % n as u64) as usize
    }
}

#[derive(Clone, Debug)]
pub struct Bag {
    rng: Rng,
    pending: Vec<Kind>,
}

impl Bag {
    pub fn new(seed: u64) -> Self {
        Self {
            rng: Rng::new(seed),
            pending: Vec::with_capacity(7),
        }
    }

    pub fn next(&mut self) -> Kind {
        if self.pending.is_empty() {
            self.pending.extend_from_slice(&Kind::ALL);
            // Fisher–Yates
            for i in (1..self.pending.len()).rev() {
                let j = self.rng.below(i + 1);
                self.pending.swap(i, j);
            }
        }
        self.pending.pop().expect("bag refilled above")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_seven_contains_each_piece_once() {
        let mut bag = Bag::new(12345);
        for _ in 0..50 {
            let set: HashSet<Kind> = (0..7).map(|_| bag.next()).collect();
            assert_eq!(set.len(), 7);
        }
    }

    #[test]
    fn same_seed_same_sequence() {
        let mut a = Bag::new(7);
        let mut b = Bag::new(7);
        let sa: Vec<Kind> = (0..28).map(|_| a.next()).collect();
        let sb: Vec<Kind> = (0..28).map(|_| b.next()).collect();
        assert_eq!(sa, sb);
        let mut c = Bag::new(8);
        let sc: Vec<Kind> = (0..28).map(|_| c.next()).collect();
        assert_ne!(sa, sc);
    }
}
