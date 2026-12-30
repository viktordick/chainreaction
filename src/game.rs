/* This module provides the basic game state and movement rules. */

use crate::lattice::{Direction, Parity, Lattice, Neighborhood, LatticeOf};

pub type PlayerIdx = usize;  // Index in player vector

#[derive(Default)]
pub struct Player {
    started: bool,
    lost: bool,
}

pub struct Cell {
    owner: Option<PlayerIdx>,
    count: usize,
    size: usize,
}

#[derive(Debug, PartialEq)]
pub enum GameState {
    Idle,
    Full(Parity),
}

#[derive(Clone, Copy, Debug)]
pub enum GameEvent {
    PieceAdded {
        parity: Parity,
        cell: usize,
        owner: PlayerIdx,
    },
    PieceMoved {
        parity: Parity,  // source
        src: usize,
        dst: usize,
        dir: Direction,
    },
}

pub struct Game {
    lat: Lattice,
    nb: Neighborhood,
    cells: LatticeOf<Cell>,
    players: Vec<Player>,
    cur_player: PlayerIdx,
}
impl Game {
    pub fn new(lat: Lattice, num_players: usize) -> Self {
        let nb = Neighborhood::new(lat);
        let cells = LatticeOf::new(lat, |parity, index| {
            Cell {
                owner: None,
                count: 0,
                size: nb.iter(parity, index).map(|_| 1).sum(),
            }
        });
        let mut players = Vec::with_capacity(num_players);
        players.resize_with(num_players, Player::default);
        Self { lat, nb, cells, players, cur_player: 0}
    }

    pub fn nb(&self) -> &Neighborhood { &self.nb }
    fn set_next_player(&mut self) {
        loop {
            self.cur_player = (self.cur_player + 1) % self.players.len();
            if !self.players[self.cur_player].lost { break };
        }
    }

    /* Add a piece to one cell. */
    pub fn add<F>(&mut self, x: usize, y: usize, mut trigger: F) -> Result<GameState, ()>
        where F: FnMut(GameEvent)
    {
        let (parity, idx) = self.lat.index_of(x, y);
        let (src, _dst) = self.cells.split_mut(parity);
        let cell = &mut src[idx];
        if let Some(orig_owner) = cell.owner {
            if orig_owner != self.cur_player {
                return Err(());
            }
        }
        trigger(GameEvent::PieceAdded{parity, cell: idx, owner: self.cur_player});
        self.players[self.cur_player].started = true;
        cell.owner = Some(self.cur_player);
        cell.count += 1;
        if cell.count >= cell.size {
            Ok(GameState::Full(parity))
        } else {
            self.set_next_player();
            Ok(GameState::Idle)
        }
    }
    pub fn add_silent(&mut self, x: usize, y: usize) -> Result<GameState, ()> {
        self.add(x, y, |_| {})
    }

    /* Scan any possibly full cells and spread them to neighboring cells. */
    pub fn sweep<F>(&mut self, parity: Parity, mut trigger: F) -> GameState
        where F: FnMut(GameEvent)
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
                    trigger(GameEvent::PieceMoved{parity, src: index, dst: nb, dir});
                }
            }
        }
        // Check every player: Assume they lost if they started, but if you find at least one cell
        // belonging to the player, they are still kicking
        for player in self.players.iter_mut() {
            player.lost = player.started;
        }
        for lat in [src, dst] {
            for cell in lat {
                if let Some(owner) = cell.owner {
                    self.players[owner].lost = false;
                }
            }
        }
        if full {
            GameState::Full(!parity)
        } else {
            self.set_next_player();
            GameState::Idle
        }
    }
    pub fn sweep_silent(&mut self, parity: Parity) -> GameState {
        self.sweep(parity, |_| {})
    }
}


// ------ TESTS -----

#[test]
fn test_game() {
    use GameState::*;
    use Parity::*;
    let lat = Lattice::new(3, 3);
    let mut game = Game::new(lat, 2);
    fn collect<T>(game: &Game, observer: impl Fn(&Cell) -> T) -> Vec<Vec<T>> {
        [Even, Odd].iter().map(|p| {
            game.cells[*p].iter().map(&observer).collect()
        }).collect()
    }
    let count = |game: &Game| collect(&game, |c: &Cell| c.count);
    let size = |game: &Game| collect(&game, |c: &Cell| c.size);

    assert_eq!(game.cells[Even].len(), 5);
    assert_eq!(game.cells[Odd].len(), 4);
    assert_eq!(size(&game), [vec![2, 2, 4, 2, 2], vec![3, 3, 3, 3]]);

    // Add two pieces from player 1 to top-left corner and one from player 2 to top right
    assert_eq!(game.add_silent(0, 0), Ok(Idle));  // x - -
    assert_eq!(count(&game), [vec![1, 0, 0, 0, 0], vec![0, 0, 0, 0]]);
    assert_eq!(game.add_silent(0, 0), Err(()));  // belongs to the other player!
    assert_eq!(count(&game), [vec![1, 0, 0, 0, 0], vec![0, 0, 0, 0]]);
    assert_eq!(game.add_silent(2, 0), Ok(Idle)); // x - o
    assert_eq!(count(&game), [vec![1, 1, 0, 0, 0], vec![0, 0, 0, 0]]);
    assert_eq!(game.add_silent(0, 0), Ok(Full(Even))); // 2x - o
    assert_eq!(count(&game), [vec![2, 1, 0, 0, 0], vec![0, 0, 0, 0]]);
    assert_eq!(game.sweep_silent(Even), Idle); // - x o | x - -
    assert_eq!(game.cells[Even][0].count, 0);
    assert_eq!(game.cells[Odd][0].count, 1);
    assert_eq!(count(&game), [vec![0, 1, 0, 0, 0], vec![1, 1, 0, 0]]);
    // Continue placing pieces to these two fields
    assert_eq!(game.add_silent(2, 0), Ok(Full(Even))); // - x 2o | x - -
    assert_eq!(game.sweep_silent(Even), Idle); // - 2o - | x - o
    assert_eq!(game.add_silent(0, 0), Ok(Idle)); // x 2o - | x - o
    assert_eq!(game.add_silent(2, 0), Ok(Idle)); // x 2o o | x - o
    assert_eq!(count(&game), [vec![1, 1, 0, 0, 0], vec![2, 1, 1, 0]]);
    assert_eq!(game.add_silent(0, 0), Ok(Full(Even))); // 2x 2o o | x - o
    assert_eq!(game.sweep_silent(Even), Full(Odd)); // - 3x o | 2x - o
    assert_eq!(count(&game), [vec![0, 1, 0, 0, 0], vec![3, 2, 1, 0]]);
    assert_eq!(game.sweep_silent(Odd), Full(Even)); // x - 2x | 2x x o
    assert_eq!(count(&game), [vec![1, 2, 1, 0, 0], vec![0, 2, 1, 0]]);
    assert_eq!(game.sweep_silent(Even), Idle); // x x - | 2x x 2x
    assert_eq!(count(&game), [vec![1, 0, 1, 0, 0], vec![1, 2, 2, 0]]);
    assert_eq!(
        collect(&game, |c: &Cell| c.owner),
        [vec![Some(0), None, Some(0), None, None], vec![Some(0), Some(0), Some(0), None]]
    );
    assert_eq!(game.players[1].lost, true);
}
