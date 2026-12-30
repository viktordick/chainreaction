/* This module provides the basic game state and movement rules. */

use crate::lattice::{Direction, Parity, Lattice, Neighborhood, LatticeOf};

pub type Owner = usize;  // Index in player vector

#[derive(Default)]
pub struct Player {
    started: bool,
    lost: bool,
}

pub struct Cell {
    owner: Option<Owner>,
    count: usize,
    size: usize,
}
impl Cell {
    pub fn count(&self) -> usize { self.count }
    pub fn size(&self) -> usize { self.size }
}

#[derive(Debug, PartialEq)]
pub enum BoardState {
    Idle,
    Full(Parity),
}

#[derive(Clone, Copy, Debug)]
pub struct MovementEvent {
    pub src: usize,
    pub dst: usize,
    pub dir: Direction,
}

pub struct Game<'a> {
    lat: &'a Lattice,
    nb: &'a Neighborhood<'a>,
    cells: LatticeOf<'a, Cell>,
}
impl<'a> Game<'a> {
    pub fn new(lat: &'a Lattice, nb: &'a Neighborhood) -> Self {
        let cells = LatticeOf::new(lat, |parity, index| {
            Cell {
                owner: None,
                count: 0,
                size: nb.iter(parity, index).map(|_| 1).sum(),
            }
        });
        Self { lat, nb, cells }
    }

    /* Add a marble to one cell. */
    pub fn add(&mut self, x: usize, y: usize, owner: Owner) -> Result<BoardState, ()> {
        let (parity, idx) = self.lat.index_of(x, y);
        let (src, dst) = self.cells.split_mut(parity);
        let cell = &mut src[idx];
        if let Some(orig_owner) = cell.owner {
            if orig_owner != owner {
                return Err(());
            }
        }
        cell.owner = Some(owner);
        cell.count += 1;
        if cell.count >= cell.size {
            Ok(BoardState::Full(parity))
        } else {
            Ok(BoardState::Idle)
        }
    }

    /* Scan any possibly full cells and spread them to neighboring cells.
     * For every movement event, the callback is called.
     * */
    pub fn sweep<F>(&mut self, parity: Parity, mut on_move: F) -> BoardState
        where F: FnMut(MovementEvent)
    {
        let mut full = false; // If any neighbor became full
        let (src, dst) = self.cells.split_mut(parity);
        for (index, cell) in src.iter_mut().enumerate() {
            if cell.count >= cell.size {
                let owner = cell.owner.expect("cell with count but without owner");
                cell.count -= cell.size;
                if cell.count == 0 {
                    cell.owner = None;
                }
                for (dir, nb) in self.nb.iter(parity, index) {
                    dst[nb].owner = Some(owner);
                    dst[nb].count += 1;
                    if dst[nb].count >= dst[nb].size {
                        full = true;
                    }
                    on_move(MovementEvent{src: index, dst: nb, dir});
                }
            }
        }
        if full {
            BoardState::Full(!parity)
        } else {
            BoardState::Idle
        }
    }
    pub fn sweep_silent(&mut self, parity: Parity) -> BoardState {
        self.sweep(parity, |_| {})
    }
}


// ------ TESTS -----

#[test]
fn test_game() {
    let lat = Lattice::new(3, 3);
    let nb = Neighborhood::new(&lat);
    let mut game = Game::new(&lat, &nb);
    fn collect<T>(game: &Game, observer: impl Fn(&Cell) -> T) -> Vec<Vec<T>> {
        [Parity::Even, Parity::Odd].iter().map(|p| {
            game.cells[*p].iter().map(&observer).collect()
        }).collect()
    }
    let count = |game: &Game| collect(&game, |c: &Cell| c.count);
    let size = |game: &Game| collect(&game, |c: &Cell| c.size);

    assert_eq!(game.cells[Parity::Even].len(), 5);
    assert_eq!(game.cells[Parity::Odd].len(), 4);
    assert_eq!(size(&game), [vec![2, 2, 4, 2, 2], vec![3, 3, 3, 3]]);
    // Add two marbles from player 1 to top-left corner
    assert_eq!(game.add(0, 0, 1), Ok(BoardState::Idle));
    assert_eq!(game.add(0, 0, 2), Err(()));
    assert_eq!(game.add(0, 0, 1), Ok(BoardState::Full(Parity::Even)));
    assert_eq!(game.sweep_silent(Parity::Even), BoardState::Idle);
    assert_eq!(game.cells[Parity::Even][0].count, 0);
    assert_eq!(game.cells[Parity::Odd][0].count, 1);
    // Now add 4 marbles from player 2 there.
    for i in 0..3 {
        if let Ok(BoardState::Full(parity)) = game.add(0, 0, 2) {
            assert_eq!(game.sweep_silent(parity), BoardState::Idle);
        }
    }
    assert_eq!(game.add(0, 0, 2), Ok(BoardState::Full(Parity::Even)));
    assert_eq!(count(&game), [vec![2, 0, 0, 0, 0], vec![2, 2, 0, 0]]);
    game.sweep_silent(Parity::Even);
    assert_eq!(count(&game), [vec![0, 0, 0, 0, 0], vec![3, 3, 0, 0]]);
    game.sweep_silent(Parity::Odd);
    assert_eq!(count(&game), [vec![2, 1, 2, 1, 0], vec![0, 0, 0, 0]]);
}
