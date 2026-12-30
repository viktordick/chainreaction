mod lattice;
mod game;
mod presentation;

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
    let mut app = Application::new(5, 5);
    app.run();
    /*
    let sdl_context = sdl2::init()?;
    let video_subsystem = sdl_context.video()?;
    let mut event_pump = sdl_context.event_pump()?;
 
    let config = show_menu(&video_subsystem, &mut event_pump)?;
    if config.players.len() == 0 {
        return Ok(());
    }

    let mut game = Game::new(config);
    run_game(&video_subsystem, &mut event_pump, &mut game)?;

    */
    Ok(())
}
