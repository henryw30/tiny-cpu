use sdl2::event::Event;
use sdl2::keyboard::Keycode;
use sdl2::pixels::Color;
use std::time::Duration;

pub fn main() -> Result<(), String> {
    // 1. Initialize SDL2 and the video subsystem
    let sdl_context = sdl2::init()?;
    let video_subsystem = sdl_context.video()?;

    // 2. Create a window and a hardware-accelerated 2D canvas
    let window = video_subsystem
        .window("Rust SDL2 Window", 800, 600)
        .position_centered()
        .build()
        .map_err(|e| e.to_string())?;

    let mut canvas = window.into_canvas().build().map_err(|e| e.to_string())?;

    // 3. Obtain the event pump for input/window events
    let mut event_pump = sdl_context.event_pump()?;

    // 4. Main game/application loop
    'running: loop {
        for event in event_pump.poll_iter() {
            match event {
                Event::Quit { .. }
                | Event::KeyDown {
                    keycode: Some(Keycode::Escape),
                    ..
                } => break 'running,
                _ => {}
            }
        }

        // Clear screen, draw, and swap buffers
        canvas.set_draw_color(Color::RGB(30, 30, 40));
        canvas.clear();
        canvas.present();

        std::thread::sleep(Duration::from_nanos(1_000_000_000 / 60));
    }

    Ok(())
}
