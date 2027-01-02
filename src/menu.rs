use std::time::Duration;
use std::vec::Vec;

use anyhow::Result;

use sdl3::{
    event::{Event, WindowEvent},
    keyboard::Keycode,
    pixels::Color,
    render::{Canvas, FRect},
    video::Window,
};

use crate::render_sdl3::{create_texture, gradient};

fn color(x: u8, y: u8) -> Color {
    // Map a 256x256 square onto a color, separating into six segments with the primary and
    // secondary colors at the edges and black in the center:
    // r - rg - g
    // |        |
    // rb - b - gb
    if x < 128 {
        if y <= x {
            Color::RGB(255 - 2 * y, 2 * (x - y), 0)
        } else if y >= 255 - x {
            Color::RGB(255 - 2 * x, 0, 2 * (y - 128))
        } else {
            Color::RGB(255 - 2 * x, 0, y - x)
        }
    } else {
        if y <= 255 - x {
            Color::RGB(2 * (255 - x - y), 255 - 2 * y, 0)
        } else if y >= x {
            Color::RGB(0, 2 * (x - 128), 2 * (y - 128))
        } else {
            Color::RGB(0, 2 * (x - 128), y - (255 - x))
        }
    }
}

fn filled_circle(
    canvas: &mut Canvas<Window>,
    cx: i32,
    cy: i32,
    radius: i32,
    color: Color,
) -> Result<()> {
    canvas.set_draw_color(color);
    for dy in -radius..=radius {
        let dx = ((radius * radius - dy * dy) as f64).sqrt() as i32;
        canvas.draw_line((cx - dx, cy + dy), (cx + dx, cy + dy))?;
    }
    Ok(())
}

pub struct Config {
    pub players: Vec<Color>,
    pub width: usize,
    pub height: usize,
}

pub fn show_menu() -> Result<Config> {
    let sdl_context = sdl3::init()?;
    let video = sdl_context.video()?;
    let mut event_pump = sdl_context.event_pump()?;
    let mut canvas = video
        .window("Chain reaction", 800, 600)
        .resizable()
        .build()?
        .into_canvas();

    let creator = canvas.texture_creator();
    let texture_bg = create_texture(&creator, 256, 256, |canvas| {
        for x in 0..256 {
            for y in 0..256 {
                canvas.set_draw_color(color(x as u8, y as u8));
                canvas.draw_point((x as f32, y as f32))?;
            }
        }
        Ok(())
    })?;

    // In case of fractional scaling, this describes the "virtual" size in pixels, i.e. mouse events
    // are relative to this.
    let mut window_size = (0, 0);
    let mut players = Vec::new();
    let mut width = 8;
    let mut height = 6;
    let mut marbles = Vec::new();
    let mut mousepos = (0u32, 0u32);
    let mut next_color: Option<Color> = None;
    let mut running = true;
    while running {
        // Actual number of pixels
        let output_size = canvas.output_size()?;
        for event in event_pump.poll_iter() {
            match event {
                Event::KeyDown {
                    keycode: Some(Keycode::Escape | Keycode::Return),
                    ..
                }
                | Event::Quit { .. } => {
                    running = false;
                }
                Event::Window {
                    win_event: WindowEvent::Resized(w, h),
                    ..
                } => {
                    window_size = (w, h);
                }
                Event::MouseMotion { x, y, .. } => {
                    if window_size.0 > 0 {
                        mousepos = (
                            (x as f32 / window_size.0 as f32 * output_size.0 as f32) as u32,
                            (y as f32 / window_size.1 as f32 * output_size.1 as f32) as u32,
                        );
                        let offset = (output_size.1 as u32 - 512) / 2;
                        if mousepos.0 >= 50
                            && mousepos.0 < 562
                            && mousepos.1 >= offset
                            && mousepos.1 < offset + 512
                        {
                            next_color = Some(color(
                                ((mousepos.0 - 50) / 2) as u8,
                                ((mousepos.1 - offset) / 2) as u8,
                            ));
                        } else {
                            next_color = None;
                        }
                    }
                }
                Event::MouseButtonDown { .. } => {
                    if let Some(col) = next_color {
                        players.push(col);
                        marbles.push(create_texture(&creator, 61, 61, |canvas| {
                            gradient(&mut *canvas, 30., 30., 30., col)?;
                            Ok(())
                        })?);
                    }
                }
                Event::KeyDown {
                    keycode: Some(Keycode::Backspace),
                    ..
                } => {
                    players.pop();
                    marbles.pop();
                }
                Event::KeyDown {
                    keycode: Some(keycode),
                    ..
                } => {
                    match keycode {
                        Keycode::Left => width -= 1,
                        Keycode::Right => width += 1,
                        Keycode::Up => height -= 1,
                        Keycode::Down => height += 1,
                        _ => {}
                    };
                    width = width.clamp(2, 9);
                    height = height.clamp(2, 9);
                }
                _ => continue,
            }
        }
        canvas.set_draw_color(Color::RGB(200, 200, 200));
        canvas.clear();
        if output_size.0 > 600 && output_size.1 > 600 {
            canvas.copy(
                &texture_bg,
                None,
                Some(FRect::new(
                    50.,
                    (output_size.1 as f32 - 512.) / 2.,
                    512.,
                    512.,
                )),
            )?;
        }
        if let Some(col) = next_color {
            filled_circle(&mut canvas, mousepos.0 as i32, mousepos.1 as i32, 20, col)?;
        };
        for (i, marble) in marbles.iter().enumerate() {
            canvas.copy(
                &marble,
                None,
                Some(FRect::new(600. + i as f32 * 70., 50., 61., 61.)),
            )?;
        }
        let black = Color::RGB(0, 0, 0);
        for x in 0..=width as i16 {
            canvas.set_draw_color(black);
            canvas.draw_line(
                (600. + 50. * x as f32, 220.),
                (600. + 50. * x as f32, 220. + 50. * height as f32),
            )?;
        }
        for y in 0..=height as i16 {
            canvas.set_draw_color(black);
            canvas.draw_line(
                (600., 220. + 50. * y as f32),
                (600. + 50. * width as f32, 220. + 50. * y as f32),
            )?;
        }
        canvas.present();
        std::thread::sleep(Duration::new(0, 1_000_000_000u32 / 60));
    }
    Ok(Config {
        players,
        width,
        height,
    })
}
