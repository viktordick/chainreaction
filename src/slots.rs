/* This module contains visualization state.
 * While the game logic itself does not depend on it, some common logic holds for almost every
 * visualization: Every cell contains slots for marbles facing towards its neighbors.
 * Every slot can hold one marble, but temporarily also a second one.
 * A marble has a position, both stored as floating point coordinates relative to the center of the
 * cell, with (1.0, 0.0) being the displacement towards the neighbor cell's center.
 */

use crate::game::{Direction, Point, Owner};

#[derive(Debug, Copy, Clone, Default)]
struct Pos {
    x: f32,
    y: f32,
}

#[derive(Debug, Copy, Clone, Default)]
struct Marble {
    owner: Owner,
    pos: Pos,
}

struct VisualCell {
    slots: [[Option<Marble>; 4]; 2],
}
