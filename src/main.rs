use std::time::Duration;

mod lattice;
mod game;
mod presentation;
mod render_sdl2;

use crate::lattice::Lattice;
use crate::game::{Game, GameState};
use crate::presentation::VisualGrid;
use crate::render_sdl2::{Renderer, WindowEvent};


struct Application {
    game: Game,
    grid: VisualGrid,
    renderer: Renderer,
}

impl Application {
    fn new(width: usize, height: usize) -> Result<Self, String> {
        let lat = Lattice::new(width, height);
        let game = Game::new(lat, 2);
        let grid = VisualGrid::new(lat, &game.nb());
        let renderer = Renderer::new(lat, &game.nb(), &grid)?;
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
 
    let mut app = Application::new(5, 5)?;
    app.run()?;

    Ok(())
}
