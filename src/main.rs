use std::time::Duration;

use anyhow::{anyhow, Result};

mod game;
mod lattice;
mod menu;
mod presentation;
mod render_sdl3;

use crate::game::{Game, GameState};
use crate::lattice::Lattice;
use crate::menu::{show_menu, Config};
use crate::presentation::VisualGrid;
use crate::render_sdl3::{Renderer, WindowEvent};

struct Application {
    game: Game,
    grid: VisualGrid,
    renderer: Renderer,
}

impl Application {
    fn new(config: Config) -> Result<Self> {
        let lat = Lattice::new(config.width, config.height);
        let game = Game::new(lat, config.players.len());
        let grid = VisualGrid::new(lat, &game.nb());
        let renderer = Renderer::new(lat, &game.nb(), &grid, config.players)?;
        Ok(Self {
            game,
            grid,
            renderer,
        })
    }
    fn run(&mut self) -> Result<()> {
        let mut animating = false;
        loop {
            for event in self.renderer.poll_events() {
                match event {
                    WindowEvent::Quit => return Ok(()),
                    WindowEvent::Click(x, y) => {
                        if !animating {
                            let _ = self.game.add(x, y, |event| self.grid.handle_event(event));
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

pub fn main() -> Result<()> {
    let config = show_menu()?;
    if config.players.len() < 1 {
        return Err(anyhow!("no players selected"));
    }
    let mut app = Application::new(config)?;
    app.run()?;

    Ok(())
}
