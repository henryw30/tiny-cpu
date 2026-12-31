mod cpu;

use std::env;
use std::fs;
use std::process::ExitCode;

use cpu::{Cpu, Instruction, MAX_ROM_SIZE};
use sdl2::audio::{AudioCallback, AudioSpecDesired};
use sdl2::event::Event;
use sdl2::keyboard::Scancode;
use sdl2::pixels::Color;
use sdl2::rect::Point;
use std::time::{Duration, Instant};

const DEFAULT_MAX_STEPS: usize = 10_000;
const SCREEN_WIDTH: usize = 64;
const SCREEN_HEIGHT: usize = 32;
const SCALE: u32 = 10;
const CYCLES_PER_FRAME: usize = 15;

struct CliArgs {
    rom_path: String,
    max_steps: Option<usize>,
    trace: bool,
    headless: bool,
}

fn print_usage() {
    eprintln!(
        "Usage: tiny-cpu <rom.ch8> [--steps N] [--trace] [--headless]\n\
         \n\
         Options:\n\
         \x20 --steps N   Stop after N instructions (headless default: {DEFAULT_MAX_STEPS})\n\
         \x20 --trace     Print each executed instruction and CPU state\n\
         \x20 --headless  Run without a window and print the final screen\n\
         \x20 -h, --help  Show this help message"
    );
}
struct SquareWave {
    step: f32,
    phase: f32,
}

impl AudioCallback for SquareWave {
    type Channel = f32;
    fn callback(&mut self, out: &mut [f32]) {
        for sample in out {
            *sample = if self.phase < 0.5 { 0.1 } else { -0.1 };
            self.phase = (self.phase + self.step) % 1.0;
        }
    }
}

// Physical layout 1234/QWER/ASDF/ZXCV -> CHIP-8 123C/456D/789E/A0BF
fn map_key(code: Scancode) -> Option<usize> {
    use Scancode::*;
    Some(match code {
        Num1 => 0x1,
        Num2 => 0x2,
        Num3 => 0x3,
        Num4 => 0xC,
        Q => 0x4,
        W => 0x5,
        E => 0x6,
        R => 0xD,
        A => 0x7,
        S => 0x8,
        D => 0x9,
        F => 0xE,
        Z => 0xA,
        X => 0x0,
        C => 0xB,
        V => 0xF,
        _ => return None,
    })
}

fn parse_args() -> Result<Option<CliArgs>, String> {
    let mut args = env::args().skip(1);
    let mut rom_path = None;
    let mut max_steps = None;
    let mut trace = false;
    let mut headless = false;

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => return Ok(None),
            "--trace" => trace = true,
            "--headless" => headless = true,
            "--steps" => {
                let value = args
                    .next()
                    .ok_or_else(|| "--steps requires a positive integer".to_string())?;
                let parsed: usize = value
                    .parse()
                    .map_err(|_| format!("invalid --steps value: '{value}'"))?;
                if parsed == 0 {
                    return Err("--steps must be greater than 0".to_string());
                }
                max_steps = Some(parsed);
            }
            flag if flag.starts_with('-') => {
                return Err(format!("unknown option: '{flag}'"));
            }
            path => {
                if rom_path.is_some() {
                    return Err(format!("unexpected extra argument: '{path}'"));
                }
                rom_path = Some(path.to_string());
            }
        }
    }

    let rom_path = rom_path.ok_or_else(|| "missing required <rom.ch8> argument".to_string())?;
    Ok(Some(CliArgs {
        rom_path,
        max_steps,
        trace,
        headless,
    }))
}

fn load_rom(path: &str) -> Result<Vec<u8>, String> {
    let rom = fs::read(path).map_err(|err| format!("failed to read '{path}': {err}"))?;
    if rom.is_empty() {
        return Err(format!("ROM '{path}' is empty"));
    }
    if rom.len() > MAX_ROM_SIZE {
        return Err(format!(
            "ROM '{path}' is {} bytes (max supported size is {MAX_ROM_SIZE} bytes)",
            rom.len()
        ));
    }
    Ok(rom)
}

/// Runs one instruction. Returns true if it was a jump to itself.
fn step(cpu: &mut Cpu, count: usize, trace: bool) -> bool {
    let (pc_before, raw, instr) = cpu.step_with_trace();
    if trace {
        let instr_text = format!("{instr:?}");
        println!(
            "[{count:04}] {pc_before:#05X}: {:02X}{:02X} {instr_text:<32} | {cpu}",
            raw[0], raw[1]
        );
    }
    // FX0A also leaves pc unchanged while waiting, so check for a real jump.
    matches!(instr, Instruction::Jump { nnn } if nnn == pc_before)
}

fn run_headless(cpu: &mut Cpu, args: &CliArgs) {
    let max_steps = args.max_steps.unwrap_or(DEFAULT_MAX_STEPS);
    for count in 1..=max_steps {
        let halted = step(cpu, count, args.trace);
        // Keep the delay timer moving so ROMs that wait on it can progress.
        if count % CYCLES_PER_FRAME == 0 {
            cpu.tick_timers();
        }
        if halted {
            println!("Halted at self-loop after {count} steps");
            return;
        }
    }
    println!("Reached step limit ({max_steps})");
}

struct Profile {
    tickrate: usize,
    background: Color,
    foreground: Color,
    action_key: usize, // the JSON "a" key
}

fn profile_for(path: &str) -> Profile {
    let (tickrate, background, foreground, action_key) = if path.ends_with("slipperyslope.ch8") {
        (
            30,
            Color::RGB(0xB0, 0xE0, 0xE6),
            Color::RGB(0x00, 0x00, 0x80),
            0x6,
        )
    } else {
        // Dino Run, also the fallback
        (
            15,
            Color::RGB(0xC7, 0xF0, 0xD8),
            Color::RGB(0x00, 0x40, 0x20),
            0x5,
        )
    };
    Profile {
        tickrate,
        background,
        foreground,
        action_key,
    }
}

fn run_window(cpu: &mut Cpu, args: &CliArgs) -> Result<(), String> {
    let sdl = sdl2::init()?;
    let video = sdl.video()?;
    let audio = sdl.audio()?;

    let window = video
        .window(
            "CHIP-8",
            SCREEN_WIDTH as u32 * SCALE,
            SCREEN_HEIGHT as u32 * SCALE,
        )
        .position_centered()
        .build()
        .map_err(|e| e.to_string())?;
    let mut canvas = window.into_canvas().build().map_err(|e| e.to_string())?;
    canvas
        .set_logical_size(SCREEN_WIDTH as u32, SCREEN_HEIGHT as u32)
        .map_err(|e| e.to_string())?;

    let spec = AudioSpecDesired {
        freq: Some(44_100),
        channels: Some(1),
        samples: Some(512),
    };
    let beeper = audio.open_playback(None, &spec, |spec| SquareWave {
        step: 440.0 / spec.freq as f32,
        phase: 0.0,
    })?;

    let mut events = sdl.event_pump()?;
    let frame = Duration::from_nanos(1_000_000_000 / 60);
    let mut count = 0;
    let mut halted = false;

    let profile = profile_for(&args.rom_path);
    let key_for = |sc| match sc {
        Scancode::Space => Some(profile.action_key),
        _ => map_key(sc),
    };

    'running: loop {
        let start = Instant::now();

        for event in events.poll_iter() {
            match event {
                Event::Quit { .. }
                | Event::KeyDown {
                    scancode: Some(Scancode::Escape),
                    ..
                } => break 'running,
                Event::KeyDown {
                    scancode: Some(sc), ..
                } => {
                    if let Some(k) = key_for(sc) {
                        cpu.set_key(k, true);
                    }
                }
                Event::KeyUp {
                    scancode: Some(sc), ..
                } => {
                    if let Some(k) = key_for(sc) {
                        cpu.set_key(k, false);
                    }
                }
                _ => {}
            }
        }

        // After a self-loop, stop executing but keep the window open.
        for _ in 0..profile.tickrate {
            if halted {
                break;
            }
            count += 1;
            halted = step(cpu, count, args.trace);
            if args.max_steps == Some(count) {
                break 'running;
            }
        }

        if cpu.sound_active() {
            beeper.resume();
        } else {
            beeper.pause();
        }
        cpu.tick_timers();

        canvas.set_draw_color(profile.background);
        canvas.clear();
        canvas.set_draw_color(profile.foreground);
        for (i, &on) in cpu.display().iter().enumerate() {
            if on {
                let x = (i % SCREEN_WIDTH) as i32;
                let y = (i / SCREEN_WIDTH) as i32;
                canvas.draw_point(Point::new(x, y))?;
            }
        }
        canvas.present();

        if let Some(rest) = frame.checked_sub(start.elapsed()) {
            std::thread::sleep(rest);
        }
    }
    Ok(())
}

fn print_bordered_display(display: &str) {
    let border = format!("+{}+", "-".repeat(SCREEN_WIDTH));
    println!("{border}");
    for line in display.lines() {
        println!("|{line}|");
    }
    println!("{border}");
}

fn run() -> Result<(), String> {
    let Some(args) = parse_args()? else {
        print_usage();
        return Ok(());
    };
    let rom = load_rom(&args.rom_path)?;

    let mut cpu = Cpu::new();
    cpu.load_rom(&rom);
    println!("Loaded '{}' ({} bytes)", args.rom_path, rom.len());

    if args.headless {
        run_headless(&mut cpu, &args);
        println!("{cpu}");
        print_bordered_display(&cpu.render_display());
        Ok(())
    } else {
        run_window(&mut cpu, &args)
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}
