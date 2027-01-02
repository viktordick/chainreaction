/* This module contains visualization state.
 * While the game logic itself does not depend on it, some common logic holds for almost every
 * visualization: Every cell contains slots for pieces facing towards its neighbors.
 * Every slot can hold one piece, but temporarily also a second one.
 * A piece has a position, stored as floating point coordinate within the lattice (distance between
 * two cells is 1.0).
 */
use std::iter::zip;

use array_macro::array;
use euclid::Vector2D;

use crate::game::{GameEvent, PlayerIdx};
use crate::lattice::{Direction, Lattice, LatticeOf, Neighborhood, Parity};

pub struct GridUnit;
type Pos = Vector2D<f32, GridUnit>;

// Same order as lattice::Direction
const DISPLACEMENT: [Pos; 4] = [
    Vector2D::new(1.0, 0.0),
    Vector2D::new(0.0, -1.0),
    Vector2D::new(-1.0, 0.0),
    Vector2D::new(0.0, 1.0),
];

#[derive(Debug, Copy, Clone, Default)]
pub struct Piece {
    // Determines the color that the piece should be drawn in. Can temporarily be different from
    // the color of the cell - a cell changes owner at the start of a movement, but the existing
    // pieces in it change it at the end.
    owner: PlayerIdx,
    pos: Pos,
}
impl Piece {
    fn step(&mut self, target: Pos, remaining_steps: u32) {
        let rem = remaining_steps as f32;
        self.pos = target + ((self.pos - target) * rem) / (rem + 1.0);
    }
    pub fn owner(&self) -> PlayerIdx {
        self.owner
    }
    pub fn pos(&self) -> Pos {
        self.pos
    }
}

// One direction in a cell - can hold up to two Pieces
#[derive(Default, Debug)]
struct Slot {
    // preferred slot
    preferred: Option<Piece>,
    // temporary slot. When receiving pieces from neighbors, they are first put here and then sorted
    // into the preferred slot, possibly changing direction
    pending: Option<Piece>,
}

pub struct VisualCell {
    num_slots: usize,
    center: Pos,
    slots: [Option<Slot>; 4],
    owner: Option<PlayerIdx>,
}
impl VisualCell {
    fn new(lat: Lattice, nb: &Neighborhood, parity: Parity, index: usize) -> Self {
        let mut slots = array![_dir => None; 4];
        let mut num_slots = 0;
        let (x, y) = lat.point_at(parity, index);
        let center = Pos::new(x as f32 + 0.5, y as f32 + 0.5);
        for (dir, _) in nb.iter(parity, index) {
            slots[dir.index()] = Some(Slot::default());
            num_slots += 1;
        }
        Self {
            num_slots,
            center,
            slots,
            owner: None,
        }
    }
    fn num_pieces(&self) -> usize {
        self.slots
            .iter()
            .flatten()
            .map(|slot| usize::from(slot.preferred.is_some()) + usize::from(slot.pending.is_some()))
            .sum()
    }

    fn is_full(&self) -> bool {
        self.num_pieces() >= self.num_slots
    }
    /* After a full sweep with movements, call this to balance slots.
     */
    fn balance(&mut self) {
        let priority = [0, 1, 3, 2];

        if !self.is_full() {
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

    fn disp(center: Pos, dir: Direction) -> Pos {
        center + DISPLACEMENT[dir as usize] * 0.25
    }
    fn pos(&self, dir: Direction) -> Pos {
        Self::disp(self.center, dir)
    }

    fn step(&mut self, remaining_steps: u32) {
        let center = self.center;
        for (direction, slot) in self.slots.iter_mut().enumerate() {
            let target = Self::disp(center, Direction::ALL[direction]);
            if let Some(slot) = slot {
                slot.preferred
                    .iter_mut()
                    .chain(slot.pending.iter_mut())
                    .for_each(|piece| piece.step(target, remaining_steps));
            }
        }
    }
    fn pieces(&self) -> impl Iterator<Item = &Piece> + '_ {
        self.slots
            .iter()
            .filter_map(Option::as_ref)
            .flat_map(|slot| slot.preferred.iter().chain(slot.pending.iter()))
    }
    fn pieces_mut(&mut self) -> impl Iterator<Item = &mut Piece> + '_ {
        self.slots
            .iter_mut()
            .filter_map(Option::as_mut)
            .flat_map(|slot| slot.preferred.iter_mut().chain(slot.pending.iter_mut()))
    }
}

#[derive(Debug)]
enum VisualGridState {
    Idle,
    Animating(u32 /* remaining steps */, Parity, PlayerIdx),
}

pub struct VisualGrid {
    cells: LatticeOf<VisualCell>,
    state: VisualGridState,
}

impl VisualGrid {
    pub fn new(lat: Lattice, nb: &Neighborhood) -> Self {
        let cells = LatticeOf::new(lat, |parity, index| {
            VisualCell::new(lat, &nb, parity, index)
        });
        Self {
            cells,
            state: VisualGridState::Idle,
        }
    }

    pub fn handle_event(&mut self, event: GameEvent) {
        match event {
            GameEvent::PieceAdded {
                parity,
                cell,
                owner,
                full,
            } => {
                let cell = &mut self.cells[parity][cell];
                cell.owner = Some(owner);
                let center = cell.center;
                for (dir, slot) in zip(Direction::ALL.into_iter(), cell.slots.iter_mut()) {
                    if let Some(slot) = slot {
                        if slot.preferred.is_none() {
                            slot.preferred = Some(Piece {
                                owner,
                                pos: VisualCell::disp(center, dir),
                            });
                            break;
                        }
                    }
                }
                self.state = if full {
                    VisualGridState::Animating(20, parity, owner)
                } else {
                    VisualGridState::Idle
                };
            }
            GameEvent::PieceMoved {
                parity,
                src: srcidx,
                dst: dstidx,
                dir,
            } => {
                /* As reaction to a movement operation, move a piece from the source (from the given
                 * direction, preferably from the pending slot and falling back to the preferred) to
                 * the destination (always into the pending slot, which is expected to be free). The
                 * sorting into the preferred slot happens in `balance`.
                 */
                let (src, dst) = self.cells.split_mut(parity);
                let owner = src[srcidx].owner;

                let srcslot = src[srcidx].slots[dir.index()]
                    .as_mut()
                    .expect("invalid srcdir");

                let piece = srcslot
                    .pending
                    .take()
                    .or_else(|| srcslot.preferred.take())
                    .expect("no piece to move");

                dst[dstidx].owner = owner;
                let dstslot = dst[dstidx].slots[(-dir).index()]
                    .as_mut()
                    .expect("invalid dstdir");

                assert!(
                    dstslot.pending.is_none(),
                    "expected pending slot to be empty"
                );
                dstslot.pending = Some(piece);
            }
            GameEvent::SweepDone { parity, player } => {
                self.balance(!parity);
                self.state = VisualGridState::Animating(20, !parity, player);
            }
        }
    }

    /* Balance all cells of the given parity */
    fn balance(&mut self, parity: Parity) {
        for cell in self.cells[parity].iter_mut() {
            cell.balance();
        }
    }
    pub fn pos(&self, parity: Parity, index: usize, dir: Direction) -> Pos {
        self.cells[parity][index].pos(dir)
    }

    pub fn step(&mut self) {
        let (steps, parity, owner) = match self.state {
            VisualGridState::Idle => return,
            VisualGridState::Animating(steps, parity, owner) => (steps, parity, owner),
        };
        for cell in self.cells[parity].iter_mut() {
            cell.step(steps);
        }
        if steps == 0 {
            for cell in self.cells[parity].iter_mut() {
                if let Some(owner) = cell.owner {
                    for piece in cell.pieces_mut() {
                        piece.owner = owner;
                    }
                }
            }
        }
        self.state = if steps == 0 {
            VisualGridState::Idle
        } else {
            VisualGridState::Animating(steps - 1, parity, owner)
        };
    }

    pub fn is_animating(&self) -> bool {
        match self.state {
            VisualGridState::Idle => false,
            _ => true,
        }
    }

    pub fn pieces(&self) -> impl Iterator<Item = &Piece> + '_ {
        [Parity::Even, Parity::Odd]
            .iter()
            .flat_map(|&parity| self.cells[parity].iter())
            .flat_map(|cell| cell.pieces())
    }
}
