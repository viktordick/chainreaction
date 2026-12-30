/* Common types for stuff that is placed on a lattice.
 * This always involves vectors for even and odd sublattices, as these can be grabbed as separate
 * mutable references for next-neighbor interactions.
 */

use std::ops::{Not, Index, Neg};
use array_macro::array;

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

impl Neg for Direction {
    type Output = Self;
    fn neg(self) -> Self::Output {
        Direction::ALL[(self.index()+2)%4]
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Parity {
    Even,
    Odd,
}
impl Parity {
    pub fn of(x: usize, y: usize) -> Self {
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

/* Lattice with functions for converting parity+index to coordinates and back */
#[derive(Clone, Copy, Debug)]
pub struct Lattice {
    width: usize,
    height: usize,
}
impl Lattice {
    pub fn new(width: usize, height: usize) -> Lattice {
        Lattice{ width, height }
    }
    // point -> index
    pub fn index_of(&self, x: usize, y: usize) -> (Parity, usize) {
        // This one is easy, it makes no difference if the width is even.
        // At the row change, it only switches if the odd or even points are the ones that need
        // rounding down by the division by two.
        (Parity::of(x, y), (y * self.width + x) / 2)
    }
    // index -> point
    pub fn point_at(&self, parity: Parity, index: usize) -> (usize, usize) {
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
        (x, y)
    }
    pub fn width(&self) -> usize { self.width }
    pub fn height(&self) -> usize { self.height }
}

pub struct LatticeOf<'a, T> {
    lat: &'a Lattice,
    even: Vec<T>,
    odd: Vec<T>,
}
impl<'a, T> LatticeOf<'a, T> {
    pub fn new<F>(lat: &'a Lattice, populate: F) -> Self 
        where F: Fn(Parity, usize) -> T
    {
        let create_lat = |parity| {
            // If there is an odd number of points, the even sublattice has one more element than
            // the odd one
            let size = lat.width*lat.height/2
                + if lat.width*lat.height%2 == 1 && parity == Parity::Even { 1 } else { 0 };
            let mut elems = Vec::with_capacity(size);
            for index in 0..size {
                elems.push(populate(parity, index));
            }
            elems
        };
        LatticeOf::<'a, T> {
            lat: lat,
            even: create_lat(Parity::Even),
            odd: create_lat(Parity::Odd),
        }
    }
    pub fn split_mut(&mut self, parity: Parity) -> (&mut Vec<T>, &mut Vec<T>) {
        match parity {
            Parity::Even => (&mut self.even, &mut self.odd),
            Parity::Odd =>  (&mut self.odd, &mut self.even),
        }
    }
}
impl<'a, T> Index<Parity> for LatticeOf<'a, T> {
    type Output = Vec<T>;
    fn index(&self, parity: Parity) -> &Self::Output {
        match parity {
            Parity::Even => &self.even,
            Parity::Odd => &self.odd,
        }
    }
}

/* Lattice of neighborhood indices */
pub struct Neighborhood<'a> {
    grid: LatticeOf<'a, [Option<usize>; 4]>,
}
impl<'a> Neighborhood<'a> {
    pub fn new(lat: &'a Lattice) -> Self {
        let grid = LatticeOf::new(lat, |parity, index| {
            let (x, y) = lat.point_at(parity, index);
            let neighbor = |dir| {
                let (x, y) = match Direction::ALL[dir] {
                    Direction::Right if x+1 < lat.width => (x+1, y),
                    Direction::Up if y > 0 => (x, y-1),
                    Direction::Left if x > 0 => (x-1, y),
                    Direction::Down if y+1 < lat.height => (x, y+1),
                    _ => {return None},
                };
                Some(lat.index_of(x, y).1)
            };
            array![dir => neighbor(dir); 4]
        });
        Neighborhood{ grid: grid }
    }
    /* Get index of neighbor */
    pub fn index(&self, parity: Parity, index: usize, dir: Direction) -> Option<usize> {
        self.grid[parity][index][dir as usize]
    }
    /* For a given lattice point, iterate over its neighbors */
    pub fn iter(&self, parity: Parity, index: usize) -> impl Iterator<Item = (Direction, usize)> + '_ {
        Direction::ALL
            .into_iter()
            .filter_map(move |dir| {
                self.grid[parity][index][dir.index()].map(|index| (dir, index))
            })
    }
}


// ------ TESTS -----

#[test]
fn construction_3x3() {
    // Check that a 3x3 lattice has 5 even and 4 odd points
    let lattice = LatticeOf::<()>::new(&Lattice{width: 3, height: 3}, |_, _| ());

    assert_eq!(lattice.even.len(), 5);
    assert_eq!(lattice.odd.len(), 4);
}

#[test]
fn indexer_roundtrip() {
    for width in 1..10 {
        for height in 1..10 {
            let idx = Lattice{ width, height };

            for y in 0..height {
                for x in 0..width {
                    let p = (x, y);
                    let (parity, index) = idx.index_of(x, y);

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
            let lat = Lattice{width, height};
            let nb = Neighborhood::new(&lat);
            let mut indices = Vec::new();
            for x in 0..height {
                let mut cols = Vec::new();
                for y in 0..width {
                    cols.push(lat.index_of(x, y).1);
                    assert_eq!(lat.index_of(x, y).0, Parity::of(x, y));
                }
                indices.push(cols);
            }
            for x in 0..width {
                for y in 0..height {
                    for dir in Direction::ALL {
                        let expected = match dir {
                            Direction::Right if x + 1 < width =>
                                Some(lat.index_of(x + 1, y).1),
                            Direction::Up if y > 0 =>
                                Some(lat.index_of(x, y - 1).1),
                            Direction::Left if x > 0 =>
                                Some(lat.index_of(x - 1, y).1),
                            Direction::Down if y + 1 < height =>
                                Some(lat.index_of(x, y + 1).1),
                            _ => None,
                        };
                        let (parity, index) = lat.index_of(x, y);
                        let actual = nb.index(parity, index, dir);
                        assert_eq!(
                            actual,
                            expected,
                            "{width}x{height}, cell ({}, {}), direction {:?}",
                            x,
                            y,
                            dir,
                        );
                    }
                }
            }
        }
    }
}
