use std::str;

use anyhow::Result;
use self_cell::self_cell;

use sdl3::{
    EventPump,
    event::Event,
    keyboard::Keycode,
    video::{Window,WindowContext},
    render::{Canvas,Texture,TextureCreator,FRect},
    surface::Surface,
    pixels::{Color,PixelFormat},
    ttf,
};
use sdl3_sys::render::SDL_RendererLogicalPresentation;

use crate::lattice::{Lattice, Neighborhood};
use crate::game::Game;
use crate::presentation::VisualGrid;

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

fn gradient_circle(
    canvas: &mut Canvas<Surface>,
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
pub fn gradient(canvas: &mut Canvas<Surface>, radius: f32, cx: f32, cy: f32, color: Color) -> Result<()> {
    gradient_circle(canvas, radius, cx, cy, lighten(color, 0.8), color)
}

// Create a canvas, allow the given CanvasDrawer function to fill it, and convert to a texture.
pub fn create_texture<CanvasDrawer>(
    creator: &TextureCreator<WindowContext>,
    width: u32,
    height: u32,
    draw: CanvasDrawer
) -> Result<Texture<'_>>
where CanvasDrawer: Fn(&mut Canvas<Surface>) -> Result<()>
{
    let mut canvas = Surface::new(width, height, PixelFormat::RGBA8888)?
        .into_canvas()?;
    draw(&mut canvas)?;
    Ok(creator
        .create_texture_from_surface(canvas.into_surface())?)
}

struct TextureSet<'a> {
    background: Texture<'a>,
    pieces: Vec<Texture<'a>>,
    active_marker: Texture<'a>,
    dead_marker: Texture<'a>,
    // selected: Texture<'a>,
}

impl<'a> TextureSet<'a> {
    fn create(
        creator: &'a TextureCreator<WindowContext>,
        lat: Lattice,
        nb: &Neighborhood,
        grid: &VisualGrid,
        player_colors: Vec<Color>,
    ) -> Result<Self> {
        let black = Color::RGB(0, 0, 0);
        let width = lat.width();
        let height = lat.height();
        let mut pieces = Vec::with_capacity(player_colors.len());
        for &color in &player_colors {
            pieces.push(
                create_texture(&creator, 31, 31, |canvas| {
                    gradient(canvas, 15., 15., 15., color)?;
                    Ok(())
                })?
            );
        }
        Ok(Self{
            pieces,
            background: create_texture(
                &creator, 100*(width+1) as u32, 100*height as u32,
                |canvas| {
                    canvas.set_draw_color(Color::RGB(200, 200, 200));
                    canvas.clear();
                    Renderer::add_coords(&mut *canvas, width, height)?;
                    canvas.set_draw_color(black);
                    for x in 0..=width {
                        let x = x as f32;
                        canvas.draw_line((100. * x, 0.), (100. * x, 100. * height as f32))?;
                    }
                    for y in 0..height {
                        let y = y as f32;
                        canvas.draw_line((0., 100. * y), (100. * width as f32, 100. * y))?;
                    }
                    for x in 0..width {
                        for y in 0..height {
                            let (parity, index) = lat.index_of(x, y);
                            for (dir, _) in nb.iter(parity, index) {
                                let pos = grid.pos(parity, index, dir);
                                let white = Color::RGB(255, 255, 255);
                                gradient_circle(
                                    &mut *canvas,
                                    15.,
                                    pos.x as f32 * 100.0,
                                    pos.y as f32 * 100.0,
                                    darken(white, 0.1),
                                    white,
                                )?;
                            }
                        }
                    }

                    for (idx, &color) in player_colors.iter().enumerate() {
                        let x = width as f32 * 100. + 50.;
                        let y = 30. + idx as f32 * 40.;
                        gradient(&mut *canvas, 15., x, y, color)?;
                    }
                    Ok(())
                }
            )?,
            active_marker: create_texture(
                &creator, 31, 31, |canvas| {
                    canvas.set_draw_color(black);
                    canvas.draw_line((5., 5.), (20., 15.))?;
                    canvas.draw_line((5., 25.), (20., 15.))?;
                    Ok(())
                },
            )?,
            dead_marker: create_texture(
                &creator, 31, 31, |canvas| {
                    canvas.set_draw_color(black);
                    canvas.draw_line((0., 0.), (30., 30.))?;
                    canvas.draw_line((0., 30.), (30., 0.))?;
                    Ok(())
                }
            )?,
            /*
            selected: create_texture(
                &creator, 100, 100, |canvas| {
                    canvas.thick_line(1, 1, 100, 1, 2, black)?;
                    canvas.thick_line(1, 1, 1, 100, 2, black)?;
                    canvas.thick_line(100, 1, 100, 100, 2, black)?;
                    canvas.thick_line(1, 100, 100, 100, 2, black)?;
                    Ok(())
                }
            )?,
            */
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

pub enum WindowEvent {
    Quit,
    Click(usize, usize),
}

// SDL systems and pre-rendered textures. This pre-renders all required textures and copies them to
// the board accordingly.
pub struct Renderer {
    width: usize,
    height: usize,
    event_pump: EventPump,
    canvas: Canvas<Window>,
    textures: Textures,
}
impl Renderer {

    fn add_coords(background: &mut Canvas<Surface>, width: usize, height: usize) -> Result<()> {
        let fontcontext = ttf::init()?;
        let font = fontcontext.load_font("/usr/share/fonts/liberation/LiberationMono-Regular.ttf", 18.)?;
        let creator = background.texture_creator();
        let mut render = |character: u8, posx: i32, posy: i32| -> Result<()> {
            let bytes: [u8; 1] = [character];
            let s = str::from_utf8(&bytes)?;
            let rendered = font.render(&s).blended(Color::RGB(0,0,0))?;
            let texture = rendered.as_texture(&creator)?;
            let w = rendered.width() as f32;
            let h = rendered.height() as f32;
            background.copy(
                &texture,
                None,
                Some(
                    FRect::new(
                        posx as f32 - w/2.,
                        posy as f32 - h/2.,
                        w,
                        h,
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

    pub fn new(lat: Lattice, nb: &Neighborhood, grid: &VisualGrid, players: Vec<Color>)
        -> Result<Renderer>
    {
        let width = lat.width();
        let height = lat.height();
        let sdl_context = sdl3::init()?;
        let video_subsystem = sdl_context.video()?;
        let event_pump = sdl_context.event_pump()?;
        let mut canvas = video_subsystem
            .window("Chain reaction", 100 * (width + 1) as u32, 100 * height as u32)
            .position_centered()
            .build()?
            .into_canvas();
        canvas.set_logical_size(
            100*width as u32 + 100,
            100*height as u32,
            SDL_RendererLogicalPresentation::STRETCH,
        )?;

        let textures = Textures::try_new(
            canvas.texture_creator(),
            |creator| { Ok::<TextureSet<'_>, anyhow::Error>(TextureSet::create(creator, lat, nb, grid, players)?) },
        )?;

        Ok(Renderer{
            width,
            height,
            event_pump,
            canvas,
            textures,
        })
    }

    pub fn poll_events(&mut self) -> impl Iterator<Item = WindowEvent> + '_ {
        self.event_pump.poll_iter().map(|event| {
            match event {
                Event::Quit{..} | Event::KeyDown {keycode: Some(Keycode::Escape), ..} => {
                    Some(WindowEvent::Quit)
                },
                Event::MouseButtonDown{x, y, ..} => {
                    let x = x as usize / 100;
                    let y = y as usize / 100;
                    if x < self.width && y < self.height {
                        Some(WindowEvent::Click(x, y))
                    } else {
                        None
                    }
                },
                _ => None
            }
        }).flatten()
    }

    pub fn update(&mut self, game: &Game, grid: &VisualGrid) -> Result<()> {
        self.canvas.set_draw_color(Color::RGB(90, 90, 90));
        self.canvas.clear();

        let textures = self.textures.borrow_dependent();
        let cellsize = 100.;
        let canvas = &mut self.canvas;
        canvas.copy(&textures.background, None, None)?;
        for piece in grid.pieces() {
            let rect = FRect::new(
                (100.0 * piece.pos().x) - 15.,
                (100.0 * piece.pos().y) - 15.,
                31.,
                31.,
            );
            canvas.copy(
                &textures.pieces[piece.owner()],
                None,
                Some(rect),
            )?
        }
        let rect = FRect::new(
            self.width as f32*cellsize + 5.,
            game.cur_player() as f32*40. + 15.,
            30.,
            31.
        );
        canvas.copy(
            &textures.active_marker,
            None,
            Some(rect),
        )?;
        for (idx, player) in game.players().into_iter().enumerate() {
            if !player.lost() {
                continue
            }
            let rect = FRect::new(
                self.width as f32*cellsize+35.,
                15.+idx as f32*40.,
                31.,
                31.,
            );
            canvas.copy(
                &textures.dead_marker,
                None,
                Some(rect),
            )?;
        }

        self.canvas.present();
        Ok(())
    }
}
