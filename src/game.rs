use std::ops::Not;
use array_macro::array;

type Owner = usize;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(usize)]
pub enum Direction {
    Right = 0,
    Up = 1,
    Left = 2,
    Down = 3,
}
impl Direction {
    pub const ALL: [Self; 4] = [
        Self::Right,
        Self::Up,
        Self::Left,
        Self::Down,
    ];
    pub fn index(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Parity {
    Even,
    Odd,
}
impl Parity {
    fn of(x: usize, y: usize) -> Self {
        match (x^y) & 1 {
            0 => Self::Even,
            _ => Self::Odd,
        }
    }
}
impl Not for Parity {
    type Output = Self;
    fn not(self) -> Self {
        match self {
            Self::Even => Self::Odd,
            Self::Odd => Self::Even,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Point {
    x: usize,
    y: usize,
}

/* Helper struct to convert between a flat index and parity to two dimensional coordinates and vice
 * versa.
 * If the width of the grid is even, at a row change the same parity occurs twice.
 * */
#[derive(Clone, Copy)]
struct ParityIndexer {
    width: usize,
}
impl ParityIndexer {
    fn new(dim: Point) -> Self {
        Self{ width: dim.x }
    }
    // Point -> Index
    fn index_of(&self, p: Point) -> (Parity, usize) {
        // This one is easy, it makes no difference if the width is even.
        // At the row change, it only switches if the odd or even points are the ones that need
        // rounding down by the division by two.
        (Parity::of(p.x, p.y), (p.y * self.width + p.x) / 2)
    }
    // Index -> Point
    fn point_at(&self, parity: Parity, index: usize) -> Point {
        // Double the index and compute its coordinates, which will yield the start of a group of
        // two entries, one of which is the required one. Add one if the parity does not match.
        let (mut x, mut y) = (2 * index % self.width, 2 * index / self.width);
        if parity != Parity::of(x, y) {
            // Advance to next coordinate
            x += 1;
            if x == self.width {
                x = 0;
                y += 1;
            }
        }
        Point{x, y}
    }
}

struct Cell {
    owner: Option<Owner>,
    count: usize,
    size: usize,
    neighbors: [Option<usize>; 4],
}
impl Cell {
    fn iter_neighbors(&self) -> impl Iterator<Item = (Direction, usize)> + '_ {
        Direction::ALL
            .into_iter()
            .filter_map(|dir| {
                self.neighbors[dir.index()]
                    .map(|index| (dir, index))
            })
    }
}

pub struct Lattice {
    dim: Point,
    idx: ParityIndexer,
    even: Vec<Cell>,
    odd: Vec<Cell>,
    may_contain_full: Parity,
}
impl Lattice {
    pub fn new(dim: Point) -> Self {
        let idx = ParityIndexer::new(dim);
        let shift = |pos: Point, dir: Direction| {
            let (x, y) = (pos.x, pos.y);
            let (x, y) = match dir {
                Direction::Right if x+1 < dim.x => (x+1, y),
                Direction::Up if y > 0 => (x, y-1),
                Direction::Left if x > 0 => (x-1, y),
                Direction::Down if y+1 < dim.y => (x, y+1),
                _ => {return None},
            };
            Some(Point{x, y})
        };
        let create_lat = |parity| {
            // If there is an odd number of points, the even sublattice has one more element than
            // the odd one
            let size = dim.x*dim.y/2
                + if dim.x*dim.y%2 == 1 && parity == Parity::Even { 1 } else { 0 };
            let mut lat = Vec::new();
            lat.reserve(size);
            for index in 0..size {
                let me = idx.point_at(parity, index);
                let nb = array![dir => {
                    if let Some(pos) = shift(me, Direction::ALL[dir]) {
                        Some(idx.index_of(pos).1)
                    } else { None }
                }; 4];
                lat.push(Cell {
                    owner: None,
                    count: 0,
                    size: nb.iter().map(|_| 1).sum(),
                    neighbors: nb,
                });
            }
            lat
        };
        Lattice {
            dim: dim,
            idx: idx,
            even: create_lat(Parity::Even),
            odd: create_lat(Parity::Odd),
            may_contain_full: Parity::Even,
        }
    }

    /* Add a marble to one cell.
     * Returns if it became full.
     */
    pub fn add(&mut self, pos: Point, owner: Owner) -> bool {
        let parity = Parity::of(pos.x, pos.y);
        let (src, dst) = match parity {
            Parity::Even => (&mut self.even, &mut self.odd),
            Parity::Odd =>  (&mut self.odd, &mut self.even),
        };
        let cell = &mut src[self.idx.index_of(pos).1];
        if let Some(orig_owner) = cell.owner {
            if orig_owner != owner {
                // TODO: Return something different
                return false;
            }
        }
        cell.owner = Some(owner);
        cell.count += 1;
        if cell.count >= cell.size {
            self.may_contain_full = parity;
            true
        } else {
            false
        }
    }

    /* Scan any possibly full cells and spread them to neighboring cells */
    pub fn scan(&mut self) -> bool {
        let mut changed = false;
        let (src, dst) = match self.may_contain_full {
            Parity::Even => (&mut self.even, &mut self.odd),
            Parity::Odd => (&mut self.odd, &mut self.even),
        };
        for cell in src.iter_mut() {
            if cell.count >= cell.size {
                changed = true;
                cell.count -= cell.size;
                for (_, nb) in cell.iter_neighbors() {
                    dst[nb].count += 1;
                }
            }
        }
        self.may_contain_full = !self.may_contain_full;
        changed
    }
}


#[test]
fn construction_3x3() {
    let lattice = Lattice::new(Point { x: 3, y: 3 });

    assert_eq!(lattice.even.len(), 5);
    assert_eq!(lattice.odd.len(), 4);
}

#[test]
fn indexer_roundtrip() {
    for width in 1..10 {
        for height in 1..10 {
            let idx = ParityIndexer::new(Point { x: width, y: height });

            for y in 0..height {
                for x in 0..width {
                    let p = Point { x, y };
                    let (parity, index) = idx.index_of(p);

                    assert_eq!(
                        idx.point_at(parity, index),
                        p,
                        "Failed for {width}x{height}, ({x},{y})"
                    );
                }
            }
        }
    }
}
#[test]
fn neighbors_have_correct_directions() {
    for width in 1..10 {
        for height in 1..10 {
            let dim = Point { x: width, y: height };
            let lattice = Lattice::new(dim);

            for parity in [Parity::Even, Parity::Odd] {
                let cells = match parity {
                    Parity::Even => &lattice.even,
                    Parity::Odd => &lattice.odd,
                };

                for (i, cell) in cells.iter().enumerate() {
                    let pos = lattice.idx.point_at(parity, i);

                    for dir in Direction::ALL {
                        let expected = match dir {
                            Direction::Right if pos.x + 1 < width =>
                                Some(Point { x: pos.x + 1, y: pos.y }),
                            Direction::Up if pos.y > 0 =>
                                Some(Point { x: pos.x, y: pos.y - 1 }),
                            Direction::Left if pos.x > 0 =>
                                Some(Point { x: pos.x - 1, y: pos.y }),
                            Direction::Down if pos.y + 1 < height =>
                                Some(Point { x: pos.x, y: pos.y + 1 }),
                            _ => None,
                        };

                        let actual = cell.neighbors[dir.index()]
                            .map(|nb| lattice.idx.point_at(!parity, nb));

                        assert_eq!(
                            actual,
                            expected,
                            "{width}x{height}, cell ({}, {}), direction {:?}",
                            pos.x,
                            pos.y,
                            dir,
                        );
                    }
                }
            }
        }
    }
}
