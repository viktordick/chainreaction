mod lattice;
mod game;
mod presentation;
mod render_sdl2;

use crate::lattice::Lattice;
use crate::game::Game;
use crate::presentation::VisualGrid;
use crate::render_sdl2::Renderer;


struct Application<'a> {
    game: Game,
    grid: VisualGrid,
    renderer: Renderer<'a>,
}

impl<'a> Application<'a> {
    fn new(width: usize, height: usize) -> Result<Self, String> {
        let lat = Lattice::new(width, height);
        let game = Game::new(lat, 2);
        let grid = VisualGrid::new(lat, &game.nb());
        let renderer = Renderer::new(lat, &game.nb(), &grid)?;
        Ok(Self { game, grid, renderer })
    }
    fn run(&mut self) {
        let handle = |event| self.grid.handle_event(event);
        self.game.add(0, 0, handle);
    }
}

pub fn main() -> Result<(), String> {
 
    // run_game(&video_subsystem, &mut event_pump, &mut game)?;

    Ok(())
}
