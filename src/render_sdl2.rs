use std::str;
use std::time::Duration;

use self_cell::self_cell;

use sdl2::{
    Sdl,
    EventPump,
    VideoSubsystem,
    event::Event,
    keyboard::Keycode,
    video::{Window,WindowContext},
    render::{Canvas,Texture,TextureCreator},
    surface::Surface,
    rect::Rect,
    pixels::{Color,PixelFormatEnum},
    gfx::primitives::DrawRenderer,
    ttf,
};

use crate::lattice::{Lattice, Neighborhood};
use crate::game::Game;
use crate::presentation::VisualGrid;

fn gradient(canvas: &Canvas<Surface>, radius: i16, cx: i16, cy: i16, color: Color) -> Result<(), String> {
    let size = 2*radius+1;
    for i in 0..size {
        let mut color = color;
        color.a = (256 - (((size-i) as u32 * 180)/(size as u32+1)) as u16) as u8;
        let halflength = ((radius*radius-(i-radius)*(i-radius)) as f64).sqrt() as i16;
        canvas.hline(cx-halflength, cx+halflength, cy-radius+i, Color::RGB(200, 200, 200))?;
        canvas.hline(cx-halflength, cx+halflength, cy-radius+i, color)?;
    }
    Ok(())
}

// Create a canvas, allow the given CanvasDrawer function to fill it, and convert to a texture.
fn create_texture<CanvasDrawer>(
    creator: &TextureCreator<WindowContext>,
    width: u32,
    height: u32,
    draw: CanvasDrawer
) -> Result<Texture<'_>, String>
where CanvasDrawer: Fn(&mut Canvas<Surface>) -> Result<(), String>
{
    let mut canvas = Surface::new(width, height, PixelFormatEnum::RGBA8888)
        ?.into_canvas()?;
    draw(&mut canvas)?;
    Ok(creator
        .create_texture_from_surface(canvas.into_surface())
        .map_err(|e| e.to_string())?)
}

struct TextureSet<'a> {
    background: Texture<'a>,
    pieces: Vec<Texture<'a>>,
    active_marker: Texture<'a>,
    dead_marker: Texture<'a>,
    selected: Texture<'a>,
}

impl<'a> TextureSet<'a> {
    fn create(
        creator: &'a TextureCreator<WindowContext>,
        lat: Lattice,
        nb: &Neighborhood,
        grid: &VisualGrid,
        player_colors: Vec<Color>,
    ) -> Result<Self, String> {
        let black = Color::RGB(0, 0, 0);
        let width = lat.width();
        let height = lat.height();
        let mut pieces = Vec::with_capacity(player_colors.len());
        for &color in &player_colors {
            pieces.push(
                create_texture(&creator, 31, 31, |canvas| {
                    gradient(&canvas, 15, 15, 15, color)?;
                    Ok(())
                })?
            );
        }
        Ok(Self{
            pieces,
            background: create_texture(
                &creator, 100*(width+1) as u32, 100*height as u32,
                |mut canvas| {
                    canvas.set_draw_color(Color::RGB(200, 200, 200));
                    canvas.clear();
                    Renderer::add_coords(&mut canvas, width, height)?;
                    let dimx = width as i16;
                    let dimy = height as i16;
                    for x in 0..=dimx {
                        canvas.vline(x * 100, 0, 100 * dimy, black)?;
                    }
                    for y in 0..dimy as i16 {
                        canvas.hline(0, 100 * dimx, y*100, black)?;
                    }
                    for x in 0..width {
                        for y in 0..height {
                            let (parity, index) = lat.index_of(x, y);
                            for (dir, _) in nb.iter(parity, index) {
                                let pos = grid.pos(parity, index, dir);

                                let cx = (pos.x * 100.0) as i16;
                                let cy = (pos.y * 100.0) as i16;
                                gradient(&canvas, 15, cx, cy, Color::RGB(255, 255, 255))?;
                            }
                        }
                    }

                    for (idx, &color) in player_colors.iter().enumerate() {
                        let x = (dimx * 100 + 50) as i16;
                        let y = (30 + idx * 40) as i16;
                        gradient(&canvas, 15, x, y, color)?;
                    }
                    Ok(())
                }
            )?,
            active_marker: create_texture(
                &creator, 31, 31, |canvas| {
                    canvas.filled_pie(25, 15, 20, 160, 200, black)?;
                    Ok(())
                },
            )?,
            dead_marker: create_texture(
                &creator, 31, 31, |canvas| {
                    canvas.thick_line(0, 0, 30, 30, 3, black)?;
                    canvas.thick_line(0, 30, 30, 0, 3, black)?;
                    Ok(())
                }
            )?,
            selected: create_texture(
                &creator, 100, 100, |canvas| {
                    canvas.thick_line(1, 1, 100, 1, 2, black)?;
                    canvas.thick_line(1, 1, 1, 100, 2, black)?;
                    canvas.thick_line(100, 1, 100, 100, 2, black)?;
                    canvas.thick_line(1, 100, 100, 100, 2, black)?;
                    Ok(())
                }
            )?,
        })
    }
}

// workaround for rust not allowing one struct to hold both a field and something holding a
// reference to that field
self_cell!(
    struct Textures {
        owner: TextureCreator<WindowContext>,
        #[covariant]
        dependent: TextureSet,
    }
);

// SDL systems and pre-rendered textures. This pre-renders all required textures and copies them to
// the board accordingly.
pub struct Renderer {
    width: usize,
    height: usize,
    sdl_context: Sdl,
    video_subsystem: VideoSubsystem,
    event_pump: EventPump,
    canvas: Canvas<Window>,
    textures: Textures,
}
impl Renderer {

    fn add_coords(background: &mut Canvas<Surface>, width: usize, height: usize) -> Result<(), String> {
        let fontcontext = ttf::init().map_err(|e| e.to_string())?;
        let font = fontcontext.load_font("/usr/share/fonts/liberation/LiberationMono-Regular.ttf", 18)?;
        let creator = background.texture_creator();
        let mut render = |character: u8, posx: i32, posy: i32| -> Result<(), String> {
            let bytes: [u8; 1] = [character];
            let s = str::from_utf8(&bytes).map_err(|e| e.to_string())?;
            let rendered = font.render(&s).blended(Color::RGB(0,0,0))
                .map_err(|e| e.to_string())?;
            let texture = rendered.as_texture(&creator)
                .map_err(|e| e.to_string())?;
            background.copy(
                &texture,
                None,
                Some(
                    Rect::new(
                        posx - rendered.width() as i32/2,
                        posy - rendered.height() as i32/2,
                        rendered.width(),
                        rendered.height()
                    )
                )
            )?;
            Ok(())
        };
        for i in 0..width {
            render(65+i as u8, 100 * i as i32 + 50, 10)?;
        };
        for i in 0..height {
            render(49+i as u8, 10, 100 * i as i32 + 50)?;
        }
        Ok(())
    }

    pub fn new(lat: Lattice, nb: &Neighborhood, grid: &VisualGrid)
        -> Result<Renderer, String>
    {
        let width = lat.width();
        let height = lat.height();
        let sdl_context = sdl2::init()?;
        let video_subsystem = sdl_context.video()?;
        let event_pump = sdl_context.event_pump()?;
        let mut canvas = video_subsystem
            .window("Chain reaction", 100 * (width + 1) as u32, 100 * height as u32)
            .position_centered()
            .build()
            .map_err(|e| e.to_string())?
            .into_canvas()
            .present_vsync()
            .accelerated()
            .build()
            .map_err(|e| e.to_string())?;
        canvas.set_logical_size(100*width as u32 + 100, 100*height as u32)
            .map_err(|e| e.to_string())?;

        let player_colors = vec![Color::RGB(255, 0, 0), Color::RGB(0, 255, 0)];

        let textures = Textures::try_new(
            canvas.texture_creator(),
            |creator| { Ok::<TextureSet<'_>, String>(TextureSet::create(creator, lat, nb, grid, player_colors)?) },
        )?;

        Ok(Renderer{
            width,
            height,
            sdl_context,
            video_subsystem,
            event_pump,
            canvas,
            textures,
        })
    }

    fn update(&mut self, game: &Game, grid: &VisualGrid) -> Result<(), String>{
        let textures = self.textures.borrow_dependent();
        let cellsize = 100;
        let canvas = &mut self.canvas;
        canvas.copy(&textures.background, None, None)?;
        for piece in grid.pieces() {
            let rect = Rect::new(
                (100.0 * piece.pos().x) as i32 - 15,
                (100.0 * piece.pos().y) as i32 - 15,
                31,
                31,
            );
            canvas.copy(
                &textures.pieces[piece.owner()],
                None,
                Some(rect),
            )?
        }
        let rect = Rect::new(self.width as i32*cellsize as i32 + 5, game.cur_player() as i32*40 + 15, 30, 31);
        canvas.copy(
            &textures.active_marker,
            None,
            Some(rect),
        )?;
        for (idx, player) in game.players().into_iter().enumerate() {
            if !player.lost() {
                continue
            }
            let rect = Rect::new(self.width as i32*cellsize+35, 15+idx as i32*40, 31, 31);
            canvas.copy(
                &textures.dead_marker,
                None,
                Some(rect),
            )?;
        }

        Ok(())
    }

    pub fn step(&mut self, game: &Game, grid: &VisualGrid) -> Result<(), String> {
        self.canvas.set_draw_color(Color::RGB(90, 90, 90));
        self.canvas.clear();
        for event in self.event_pump.poll_iter() {
            match event {
                Event::Quit {..} |
                    Event::KeyDown { keycode: Some(Keycode::Escape), .. } => {
                        return Err("exit".to_string());
                    },
                    Event::MouseButtonDown {x, y, .. } => {
                        let x = x as usize/100;
                        let y = y as usize/100;
                        if x < self.width && y < self.height {
                            // game.click(Point::new(x, y));
                        }
                    },
                    _ => {}
            }
        }
        self.update(game, grid)?;
        self.canvas.present();
        std::thread::sleep(Duration::new(0, 1_000_000_000u32 / 60));
        Ok(())
    }
}
