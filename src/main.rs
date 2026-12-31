mod lattice;
mod game;
mod presentation;
// mod render_sdl2;

use crate::lattice::Lattice;
use crate::game::Game;
use crate::presentation::VisualGrid;


struct Application {
    game: Game,
    grid: VisualGrid,
}

impl Application {
    fn new(width: usize, height: usize) -> Self {
        let lat = Lattice::new(width, height);
        let game = Game::new(lat, 2);
        let grid = VisualGrid::new(lat, &game.nb());
        Self { game, grid }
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
