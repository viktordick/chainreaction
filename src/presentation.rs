/* This module contains visualization state.
 * While the game logic itself does not depend on it, some common logic holds for almost every
 * visualization: Every cell contains slots for pieces facing towards its neighbors.
 * Every slot can hold one piece, but temporarily also a second one.
 * A piece has a position, stored as floating point coordinate within the lattice (distance between
 * two cells is 1.0).
 */
use array_macro::array;

use crate::lattice::{Direction, Parity, Lattice, LatticeOf, Neighborhood};
use crate::game::{Cell, PlayerIdx, MovementEvent, Game};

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
    owner: PlayerIdx,
    pos: Pos,
}

// One direction in a cell - can hold up to two Pieces
#[derive(Default)]
struct Slot {
    // preferred slot
    preferred: Option<Piece>,
    // temporary slot. When receiving pieces from neighbors, they are first put here and then sorted
    // into the preferred slot, possibly changing direction
    pending: Option<Piece>,
}

struct VisualCell {
    num_slots: usize,
    slots: [Option<Slot>; 4],
}
impl VisualCell {
    fn new(nb: &Neighborhood, parity: Parity, index: usize) -> Self {
        let mut slots = array![dir => None; 4];
        let mut num_slots = 0;
        for (dir, _) in nb.iter(parity, index) {
            slots[dir.index()] = Some(Slot::default());
            num_slots += 1;
        }
        Self {num_slots, slots}
    }
    fn num_pieces(&self) -> usize {
        self.slots.iter()
            .flatten()
            .map(|slot| {
                usize::from(slot.preferred.is_some())
                    + usize::from(slot.pending.is_some())
            })
        .sum()
    }
    /* After a full sweep with movements, call this to balance slots.
    */
    fn balance(&mut self) {
        let priority = [0, 1, 3, 2];

        if self.num_pieces() < self.num_slots {
            // Move pieces from pending to preferred.
            for rotation in priority {
                for dstdir in 0..4 {
                    let srcdir = (dstdir + rotation) % 4;

                    if dstdir == srcdir {
                        if let Some(slot) = self.slots[dstdir].as_mut() {
                            if slot.preferred.is_none() {
                                slot.preferred = slot.pending.take();
                            }
                        }
                        continue;
                    }

                    let (dst, src) = if dstdir < srcdir {
                        let (l, r) = self.slots.split_at_mut(srcdir);
                        (&mut l[dstdir], &mut r[0])
                    } else {
                        let (l, r) = self.slots.split_at_mut(dstdir);
                        (&mut r[0], &mut l[srcdir])
                    };

                    if let (Some(dst), Some(src)) = (dst.as_mut(), src.as_mut()) {
                        if dst.preferred.is_none() {
                            dst.preferred = src.pending.take();
                        }
                    }
                }
            }
        } else {
            // Move pieces from preferred to pending.
            for rotation in priority {
                for dstdir in 0..4 {
                    let srcdir = (dstdir + rotation) % 4;

                    if dstdir == srcdir {
                        if let Some(slot) = self.slots[dstdir].as_mut() {
                            if slot.pending.is_none() {
                                slot.pending = slot.preferred.take();
                            }
                        }
                        continue;
                    }

                    let (dst, src) = if dstdir < srcdir {
                        let (l, r) = self.slots.split_at_mut(srcdir);
                        (&mut l[dstdir], &mut r[0])
                    } else {
                        let (l, r) = self.slots.split_at_mut(dstdir);
                        (&mut r[0], &mut l[srcdir])
                    };

                    if let (Some(dst), Some(src)) = (dst.as_mut(), src.as_mut()) {
                        if dst.pending.is_none() {
                            dst.pending = src.preferred.take();
                        }
                    }
                }
            }
        }
    }
}

struct VisualGrid {
    slots: LatticeOf<VisualCell>,
}

impl VisualGrid {
    fn new(lat: Lattice, nb: &Neighborhood) -> Self {
        let slots = LatticeOf::new(lat, |parity, index| {
            VisualCell::new(&nb, parity, index)
        });
        Self { slots }
    }

    /* As reaction to a movement operation, move a piece from the source (from the given direction,
     * preferably from the pending slot and falling back to the preferred) to the destination (always into
     * the pending slot, which is expected to be free).
     * The sorting into the preferred slot happens in `balance`.
     */
    fn on_move(&mut self, parity: Parity, event: MovementEvent) {
        let dir = event.dir;
        let (src, dst) = self.slots.split_mut(parity);

        let srcslot = src[event.src].slots[dir.index()]
            .as_mut()
            .expect("invalid srcdir");

        let piece = srcslot.pending.take()
            .or_else(|| srcslot.preferred.take())
            .expect("no piece to move");

        let dstslot = dst[event.dst].slots[(-dir).index()]
            .as_mut()
            .expect("invalid dstdir");

        assert!(dstslot.pending.is_none(), "expected pending slot to be empty");
        dstslot.pending = Some(piece);
    }
}
