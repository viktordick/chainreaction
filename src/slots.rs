/* This module contains visualization state.
 * While the game logic itself does not depend on it, some common logic holds for almost every
 * visualization: Every cell contains slots for pieces facing towards its neighbors.
 * Every slot can hold one piece, but temporarily also a second one.
 * A piece has a position, stored as floating point coordinate within the lattice (distance between
 * two cells is 1.0).
 */
use array_macro::array;

use crate::lattice::{Direction, Parity, Lattice, LatticeOf, Neighborhood};
use crate::game::{Cell, Owner};

#[derive(Debug, Copy, Clone, Default)]
struct Pos {
    x: f32,
    y: f32,
}

#[derive(Debug, Copy, Clone, Default)]
struct Piece {
    // Determines the color that the piece should be drawn in. Can temporarily be different from
    // the color of the cell - a cell changes owner at the start of a movement, but the existing
    // pieces in it change it at the end.
    owner: Owner,
    pos: Pos,
}

// One direction in a cell - can hold up to two Pieces
struct Slot {
    pieces: [Option<Piece>; 2],
}

struct VisualCell {
    slots: [Option<Slot>; 4],
}
impl VisualCell {
    fn new(lat: &Lattice, nb: &Neighborhood, parity: Parity, index: usize) -> Self {
        let mut slots = array![dir => None; 4];
        for (dir, _) in nb.iter(parity, index) {
            slots[dir.index()].insert(Slot{ pieces: [None; 2] });
        }
        Self {slots}
    }
}
