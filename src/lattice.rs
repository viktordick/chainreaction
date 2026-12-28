use std::ops::Not;
use array_macro::array;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Direction {
    Right,
    Up,
    Left,
    Down,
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

#[derive(Clone, Copy)]
struct Point {
    x: usize,
    y: usize,
}

impl Point {
    /* Give neighbor point if it is within bounds 
     * dir is a neighboring direction: right, top, left, down
     */
    fn shift(&self, dim: Point, dir: usize) -> Option<Point> {
        let mut x = self.x;
        let mut y = self.y;
        match dir {
            0 => { if x == dim.x { return None }; x += 1 },
            1 => { if y == 0 {return None}; y -= 1},
            2 => { if x == 0 {return None}; x -= 1 },
            3 => { if y == dim.y {return None}; y += 1 },
            _ => return None,
        };
        Some(Point{x, y})
    }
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

/* Depending on the visualization, a cell might have different fields.
 * What is needed is a marble type, a method for determining if a cell is full and a method that
 * moves marbles from one cell to its neighbors.
 */
trait Cell {
    type Marble;
    /* Create a cell at position pos in lattice dim*/
    fn new(dim: Point, pos: Point) -> Self;
    /* Add a marble to this cell */
    fn add(&mut self, marble: Self::Marble);
    /* Check if cell has at least as many marbles as neighbors */
    fn is_full(&self) -> bool;
    /* Take a marble from a neighbor */
    fn recv(&mut self, other: &mut Self, dir: usize);
}

// Render-specific cell plus neighborhood info
struct FullCell<C: Cell> {
    c: C,
    neighbors: [Option<usize>; 4],
}
impl<C: Cell> FullCell<C> {
    fn spread(&mut self, dst: &mut Vec<FullCell<C>>) {
        for i in 0..4 {
            if let Some(idx) = self.neighbors[i] {
                dst[idx].recv(self, (i+2)%4);
            }
        }
    }
    fn add(&mut self, marble: C::Marble) { self.c.add(marble) }
    fn is_full(&self) -> bool { self.c.is_full() }
    fn recv(&mut self, other: &mut Self, dir: usize) { self.c.recv(&mut other.c, dir) }
}

struct Lattice<C: Cell> {
    dim: Point,
    idx: Indexer,
    lat: [Vec<FullCell<C>>;2],
    // Only this parity might be full on the next scan
    scan_parity: usize,
}
impl<C: Cell> Lattice<C> {
    fn new(dim: Point) -> Self {
        let idx = Indexer::new(dim);
        let mut lat = [Vec::new(), Vec::new()];
        for odd in 0..2 {
            // If there is an odd number of points, the even sublattice has one more element than
            // the odd one
            let size = dim.x*dim.y 
                + if dim.x*dim.y%2 == 1 && odd == 0 { 1 } else { 0 };
            lat[odd].reserve(size);
            for i in 0..size {
                let me = idx.at(odd+2*i);
                let nb = array![dir => {
                    if let Some(pos) = me.shift(dim, dir) {
                        Some(idx.idx(pos)/2)
                    } else { None }
                }; 4];
                lat[odd].push(FullCell::<C> {
                    c: Cell::new(dim, me),
                    me: i,
                    neighbors: nb,
                });
            }
        }
        Lattice {
            dim: dim,
            idx: idx,
            lat: lat,
            scan_parity: 0,
        }
    }

    /* Add a marble to one cell.
     * If it is becomes full, it directly spreads.
     * Returns if that is the case.
     */
    fn add(&mut self, pos: Point, marble: C::Marble) -> bool {
        let odd = (pos.x+pos.y)%2;
        let [a, b] = &mut self.lat;
        let (src, dst) = if odd == 0 { (a, b) } else { (b, a) };
        let cell = &mut src[self.idx.idx(pos)/2];
        cell.add(marble);
        if cell.is_full() {
            cell.spread(dst);
            self.scan_parity = 1 - odd;
            true
        } else {
            false
        }
    }

    /* After finishing the animation, call this to scan if any more cells are now full, exploding
     * them if it is the case. Returns if that is the case.
     */
    fn scan_spread(&mut self) -> bool {
        let mut changed = false;
        let odd = self.scan_parity;
        let [a, b] = &mut self.lat;
        let (src, dst) = if self.scan_parity == 0 { (a, b) } else { (b, a) };
        for cell in src.iter_mut() {
            if cell.is_full() {
                cell.spread(dst);
                changed = true;
            }
        }
        self.scan_parity = 1 - self.scan_parity;
        changed
    }
}

struct SimpleCell {
    size: usize,
    count: usize,
}

impl Cell for SimpleCell {
    type Marble = ();
    /* Create a cell at position pos in lattice dim*/
    fn new(dim: Point, pos: Point) -> Self {
        Self {
            size: 0,
            count: 0,
        }
    }
    /* Add a marble to this cell */
    fn add(&mut self, marble: Self::Marble) {
        self.count += 1;
    }
    /* Check if cell has at least as many marbles as neighbors */
    fn is_full(&self) -> bool {
        self.count >= self.size
    }
    /* For a full cell, move one marble each to each of its neighbors. */
    fn recv(&mut self, other: &mut Self, dir: usize) {
        other.count -= 1;
        self.count += 1;
    }
}
