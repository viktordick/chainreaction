/* Depending on the visualization, a cell might have different fields.
 * What is needed is a marble type, a method for determining if a cell is full and a method that
 * moves marbles from one cell to its neighbors.
 */
#[derive(Clone, Copy)]
struct Point {
    x: usize,
    y: usize,
}

impl Point {
    fn new(x: usize, y: usize) -> Point {
        Point{x:x, y:y}
    }
    fn shift(&self, dim: Point, dir: u8) -> Option<Point> {
        let mut x = self.x;
        let mut y = self.y;
        match dir {
            0 => { if x == dim.x { return None }; x += 1 },
            1 => { if y == 0 {return None}; y -= 1},
            2 => { if x == 0 {return None}; x -= 1 },
            3 => { if y == dim.y {return None}; y += 1 },
            _ => return None,
        };
        Some(Point::new(x, y))
    }
}

/* Helper struct to convert between a flat index and a two dimensional one */
#[derive(Clone, Copy)]
struct Indexer {
    width: usize,
}
impl Indexer {
    fn new(dim: Point) -> Self {
        Self{ width: dim.x }
    }
    // Point -> Index
    fn idx(&self, p: Point) -> usize {
        p.y*self.width + p.x
    }
    // Index -> Point
    fn at(&self, i: usize) -> Point {
        Point::new(i%self.width, i/self.width)
    }
}

trait Cell {
    type Marble;
    /* Create a cell at position pos in lattice dim*/
    fn new(dim: Point, pos: Point) -> Self;
    /* Add a marble to this cell */
    fn add(&mut self, marble: Self::Marble);
    /* Check if cell has at least as many marbles as neighbors */
    fn is_full(&self) -> bool;
    /* For a full cell, move one marble each to each of its neighbors.
     */
    fn explode(&mut self, other: &mut HalfLattice<Self>) -> bool where Self: Sized;
}

#[derive(Clone, Copy, Debug)]
pub enum State {
    Idle,
}

/* Either even or odd sublattice */
struct HalfLattice<C: Cell> {
    // 0 or 1. The vector below contains in its ith entry the entry at index 2i+offset of the full
    //   lattice
    offset: usize,
    cells: Vec<C>,
}

struct Lattice<C: Cell> {
    dim: Point,
    idx: Indexer,
    lat: [HalfLattice<C>;2],
    // Only this parity might be full on the next scan
    scan_parity: usize,
}
impl<C: Cell> Lattice<C> {
    fn new(dim: Point) -> Self {
        let idx = Indexer::new(dim);
        let mut lat = [
            HalfLattice::<C>{offset: 0, cells: Vec::new()},
            HalfLattice::<C>{offset: 1, cells: Vec::new()},
        ];
        for odd in 0..2 {
            // If there is an odd number of points, the even sublattice has one more element than
            // the odd one
            let size = dim.x*dim.y 
                + if dim.x*dim.y%2 == 1 && odd == 0 { 1 } else { 0 };
            lat[odd].cells.reserve(size);
            for i in 0..size {
                lat[odd].cells.push(C::new(dim, idx.at(odd+2*i)));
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
     * If it is becomes full, it directly explodes.
     * Returns if that is the case.
     */
    fn add(&mut self, pos: Point, marble: C::Marble) -> bool {
        let odd = (pos.x+pos.y)%2;
        let [a, b] = &mut self.lat;
        let (src, dst) = if odd == 0 { (a, b) } else { (b, a) };
        let cell = &mut src.cells[self.idx.idx(pos)/2];
        cell.add(marble);
        if cell.is_full() {
            cell.explode(dst);
            self.scan_parity = 1 - odd;
            true
        } else {
            false
        }
    }

    /* After finishing the animation, call this to scan if any more cells are now full, exploding
     * them if it is the case. Returns if that is the case.
     */
    fn scan_explode(&mut self) -> bool {
        let mut changed = false;
        let [a, b] = &mut self.lat;
        let (src, dst) = if self.scan_parity == 0 { (a, b) } else { (b, a) };
        for cell in src.cells.iter_mut() {
            if cell.is_full() {
                cell.explode(dst);
                changed = true;
            }
        }
        self.scan_parity = 1 - self.scan_parity;
        changed
    }
}
