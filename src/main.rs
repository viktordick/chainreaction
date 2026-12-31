use std::time::Duration;

mod lattice;
mod game;
mod presentation;
mod menu;
mod render_sdl2;

use crate::lattice::Lattice;
use crate::game::{Game, GameState};
use crate::presentation::VisualGrid;
use crate::render_sdl2::{Renderer, WindowEvent};
use crate::menu::{show_menu, Config};


struct Application {
    game: Game,
    grid: VisualGrid,
    renderer: Renderer,
}

impl Application {
    fn new(config: Config) -> Result<Self, String> {
        let lat = Lattice::new(config.width, config.height);
        let game = Game::new(lat, config.players.len());
        let grid = VisualGrid::new(lat, &game.nb());
        let renderer = Renderer::new(lat, &game.nb(), &grid, config.players)?;
        Ok(Self { game, grid, renderer })
    }
    fn run(&mut self) -> Result<(), String> {
        let mut animating = false;
        loop {
            for event in self.renderer.poll_events() {
                match event {
                    WindowEvent::Quit => return Ok(()),
                    WindowEvent::Click(x, y) => {
                        if !animating {
                            let _ = self.game.add(
                                x, y,
                                |event| self.grid.handle_event(event),
                            );
                        }
                    }
                };
            }
            if animating {
                self.grid.step();
                animating = self.grid.is_animating();
            } else {
                if let GameState::Full(..) = self.game.state() {
                    animating = true;
                    self.game.sweep(|event| self.grid.handle_event(event));
                }
            }
            self.renderer.update(&self.game, &self.grid)?;
            std::thread::sleep(Duration::new(0, 1_000_000_000u32 / 60));
        }
    }
}

pub fn main() -> Result<(), String> {
 
    let config = show_menu()?;
    let mut app = Application::new(config)?;
    app.run()?;

    Ok(())
}
