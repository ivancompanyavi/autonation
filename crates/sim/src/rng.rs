//! mulberry32: a tiny seeded PRNG. Its whole state is one u32 kept in the game state, so saving
//! and loading preserve the random sequence exactly (bit for bit the same as the TypeScript sim).

use crate::types::GameState;

pub fn next_random(state: &mut GameState) -> f64 {
    state.rng = state.rng.wrapping_add(0x6d2b_79f5);
    let mut t = state.rng;
    t = (t ^ (t >> 15)).wrapping_mul(t | 1);
    t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
    ((t ^ (t >> 14)) as f64) / 4_294_967_296.0
}
