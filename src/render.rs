use std::str;
use std::time::Duration;

use anyhow::Result;

use sdl3::EventPump;
use sdl3::VideoSubsystem;
use sdl3::event::Event;
use sdl3::keyboard::Keycode;
use sdl3::video::{Window,WindowContext};
use sdl3::render::{Canvas,SurfaceCanvas,Texture,TextureCreator,FRect};
use sdl3::surface::Surface;
use sdl3::pixels::{Color,PixelFormat};
use sdl3::ttf;

use crate::grid::{Point, PointIter, DIRECTIONS};
use crate::game::Game;

// Create a canvas, allow the given CanvasDrawer function to fill it, and convert to a texture.
pub fn create_texture<CanvasDrawer>(
    creator: &TextureCreator<WindowContext>,
    width: u32,
    height: u32,
    draw: CanvasDrawer
) -> Result<Texture<'_>>
where CanvasDrawer: FnOnce(&mut SurfaceCanvas<'static>) -> Result<()>
{
    let mut canvas = Surface::new(width, height, PixelFormat::RGBA8888)?
        .into_canvas()?;
    draw(&mut canvas)?;
    Ok(creator
        .create_texture_from_surface(canvas.into_surface())
        ?)
}

pub fn lighten(color: Color, amount: f32) -> Color {
    let amount = amount.clamp(0.0, 1.0);

    Color::RGB(
        (color.r as f32 + (255.0 - color.r as f32) * amount) as u8,
        (color.g as f32 + (255.0 - color.g as f32) * amount) as u8,
        (color.b as f32 + (255.0 - color.b as f32) * amount) as u8,
    )
}

pub fn darken(color: Color, amount: f32) -> Color {
    let factor = 1.0 - amount.clamp(0.0, 1.0);

    Color::RGB(
        (color.r as f32 * factor) as u8,
        (color.g as f32 * factor) as u8,
        (color.b as f32 * factor) as u8,
    )
}

pub fn gradient_circle(
    canvas: &Canvas<Surface>,
    radius: f32,
    cx: f32,
    cy: f32,
    top: Color,
    bottom: Color,
) -> Result<()> {
    let size = (radius * 2.0).ceil() as i32 + 1;

    for y in 0..size {
        let dy = y as f32 - radius;

        let half_length = (radius * radius - dy * dy)
            .max(0.0)
            .sqrt();

        let t = y as f32 / (size - 1).max(1) as f32;

        let color = Color::RGB(
            (top.r as f32 * (1.0 - t) + bottom.r as f32 * t) as u8,
            (top.g as f32 * (1.0 - t) + bottom.g as f32 * t) as u8,
            (top.b as f32 * (1.0 - t) + bottom.b as f32 * t) as u8,
        );

        canvas.set_draw_color(color);

        canvas.draw_line(
            (cx - half_length, cy - radius + y as f32),
            (cx + half_length, cy - radius + y as f32),
        )?;
    }

    Ok(())
}

// Rendering helper. This pre-renders all required textures and copies them to the board
// accordingly.
pub struct Renderer<'a> {
    dim: Point,
    background: Texture<'a>,
    marbles: Vec<Texture<'a>>,
    active_marker: Texture<'a>,
    dead_marker: Texture<'a>,
    selected: Texture<'a>,
}
impl<'a> Renderer<'a> {

    fn add_coords(background: &mut Canvas<Surface>, dim: Point, cellsize: f32) -> Result<()> {
        let fontcontext = ttf::init()?;
        let font = fontcontext.load_font("/usr/share/fonts/liberation/LiberationMono-Regular.ttf", 18.)?;
        let creator = background.texture_creator();
        let mut render = |character: u8, posx: f32, posy: f32| -> Result<()> {
            let bytes: [u8; 1] = [character];
            let s = str::from_utf8(&bytes)?;
            let rendered = font.render(&s).blended(Color::RGB(0,0,0))?;
            let texture = rendered.as_texture(&creator)?;
            background.copy(
                &texture,
                None,
                Some(
                    FRect::new(
                        posx - rendered.width() as f32/2.,
                        posy - rendered.height() as f32/2.,
                        rendered.width() as f32,
                        rendered.height() as f32,
                    )
                )
            )?;
            Ok(())
        };
        for i in 0..dim.re {
            render(65+i as u8, cellsize * i as f32 + cellsize/2., 10.)?;
        };
        for i in 0..dim.im{
            render(49+i as u8, 10., cellsize * i as f32 + cellsize/2.)?;
        }
        Ok(())
    }

    pub fn new(creator: &'a TextureCreator<WindowContext>, game: &Game)
        -> Result<Renderer<'a>>
    {
        let black = Color::RGB(0, 0, 0);

        // Marbles
        let mut marbles = Vec::with_capacity(game.num_players());
        for player in game.players() {
            marbles.push(
                create_texture(creator, 31, 31, |canvas| {
                    gradient_circle(&canvas, 15., 15., 15., player.color(), player.color())?;
                    Ok(())
                })?
            );
        }

        let dim = game.dim();
        let cellsize = game.cellsize() as f32;
        let ucellsize = cellsize as u32;

        Ok(Renderer{
            dim: dim,
            background: create_texture(
                creator, ucellsize*(dim.re+1) as u32, ucellsize*dim.im as u32,
                |mut canvas| {
                    let dimx = dim.re as f32;
                    let dimy = dim.im as f32;
                    canvas.set_draw_color(Color::RGB(200, 200, 200));
                    canvas.clear();
                    Renderer::add_coords(&mut canvas, dim, cellsize)?;
                    canvas.set_draw_color(black);
                    for x in 0..=dim.re {
                        let x = x as f32;
                        canvas.draw_line((x * cellsize, 0.), (x * cellsize, cellsize * dimx))?;
                    }
                    for y in 0..dim.im {
                        let y = y as f32;
                        canvas.draw_line((0., y * cellsize), (cellsize * dimx, y*cellsize))?;
                    }
                    for coord in PointIter::new(dim) {
                        let cell = game.grid().cell(coord);
                        let center = coord*cellsize + Point::new(cellsize/2, cellsize/2);
                        for direction in 0..4 {
                            if !cell.has_neighbor(direction) {
                                continue
                            }
                            let pos = center + cellsize/4*DIRECTIONS[direction];
                            let cx = pos.re as i16;
                            let cy = pos.im as i16;
                            gradient_circle(&canvas, 15., cx, cy, Color::RGB(70, 70, 70), Color::RGB(180, 180, 180))?
                        }
                    }

                    for (idx, player) in game.players().enumerate() {
                        let x = (dim.re * cellsize + cellsize/2) as i16;
                        let y = (30 + idx * 40) as i16;
                        gradient(&canvas, 15, x, y, player.color())?;
                    }
                    Ok(())
                },
            )?,
            marbles: marbles,
            active_marker: create_texture(
                creator, 31, 31, |canvas| {
                    canvas.filled_pie(25, 15, 20, 160, 200, black)?;
                    Ok(())
                },
            )?,
            dead_marker: create_texture(
                creator, 31, 31, |canvas| {
                    canvas.thick_line(0, 0, 30, 30, 3, black)?;
                    canvas.thick_line(0, 30, 30, 0, 3, black)?;
                    Ok(())
                },
            )?,
            selected: create_texture(
                creator, ucellsize, ucellsize, |canvas| {
                    let cellsize = cellsize as i16;
                    canvas.thick_line(1, 1, cellsize, 1, 2, black)?;
                    canvas.thick_line(1, 1, 1, cellsize, 2, black)?;
                    canvas.thick_line(cellsize, 1, cellsize, cellsize, 2, black)?;
                    canvas.thick_line(1, cellsize, cellsize, cellsize, 2, black)?;
                    Ok(())
                },
            )?,
        })
    }

    pub fn update(&self, canvas: &mut Canvas<Window>, game: &Game) -> Result<(), String>{
        let grid = game.grid();
        let cellsize = game.cellsize();
        canvas.copy(&self.background, None, None)?;
        for marble in grid.marbles() {
            let rect = Rect::new(marble.get_pos().re-15, marble.get_pos().im-15, 31, 31);
            canvas.copy(
                &self.marbles[marble.get_owner()],
                None,
                Some(rect),
            )?
        }
        let rect = Rect::new(self.dim.re as i32*cellsize as i32 + 5, game.cur_player() as i32*40 + 15, 30, 31);
        canvas.copy(
            &self.active_marker,
            None,
            Some(rect),
        )?;
        for (idx, player) in game.players().enumerate() {
            if player.alive {
                continue
            }
            let rect = Rect::new(self.dim.re as i32*cellsize+35, 15+idx as i32*40, 31, 31);
            canvas.copy(
                &self.dead_marker,
                None,
                Some(rect),
            )?;
        }
        let x = game.selected().re as i32;
        let y = game.selected().im as i32;
        canvas.copy(
            &self.selected,
            None,
            Some(Rect::new(x*cellsize, y*cellsize, cellsize as u32, cellsize as u32)),
        )?;

        Ok(())
    }
}

pub fn run_game(video: &VideoSubsystem, event_pump: &mut EventPump, game: &mut Game) -> Result<(), String> {
    let dim = game.dim();
    let cellsize = game.cellsize() as u32;
    let mut canvas = video
        .window("Chain reaction", cellsize*(dim.re+1) as u32, cellsize*dim.im as u32)
        .position_centered()
        .build()
        .map_err(|e| e.to_string())?
        .into_canvas()
        .present_vsync()
        .accelerated()
        .build()
        .map_err(|e| e.to_string())?;
    canvas.set_logical_size(100*dim.re as u32 + 100, 100*dim.im as u32).map_err(|e| e.to_string())?;

    let texture_creator = canvas.texture_creator();
    let renderer = Renderer::new(&texture_creator, &game)?;

    'running: loop {
        canvas.set_draw_color(Color::RGB(90, 90, 90));
        canvas.clear();
        for event in event_pump.poll_iter() {
            match event {
                Event::Quit {..} |
                Event::KeyDown { keycode: Some(Keycode::Escape), .. } => {
                    break 'running
                },
                Event::KeyDown { keycode, .. } => game.keydown(keycode.unwrap()),
                Event::MouseButtonDown {x, y, .. } => {
                    let x = x/cellsize as i32;
                    let y = y/cellsize as i32;
                    if x < dim.re && y < dim.im {
                        game.click(Point::new(x, y));
                    }
                },
                _ => {}
            }
        }
        game.step();
        renderer.update(&mut canvas, &game)?;
        canvas.present();
        std::thread::sleep(Duration::new(0, 1_000_000_000u32 / 60));
    };
    Ok(())
}
