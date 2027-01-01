mod cpu;

use std::env;
use std::fs;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use cpu::{Cpu, Instruction, MAX_ROM_SIZE, SCREEN_HEIGHT, SCREEN_WIDTH};
use sdl2::EventPump;
use sdl2::audio::{AudioCallback, AudioDevice, AudioSpecDesired};
use sdl2::event::Event;
use sdl2::keyboard::Scancode;
use sdl2::pixels::Color;
use sdl2::rect::Point;
use sdl2::render::Canvas;
use sdl2::video::Window;

const DEFAULT_MAX_STEPS: usize = 10_000;
const WINDOW_SCALE: u32 = 10;
const TARGET_FPS: u64 = 60;
const HEADLESS_CYCLES_PER_FRAME: usize = 15;

const AUDIO_SAMPLE_RATE: i32 = 44_100;
const AUDIO_BUFFER_SAMPLES: u16 = 512;
const BEEP_FREQUENCY_HZ: f32 = 440.0;
const BEEP_AMPLITUDE: f32 = 0.1;

struct CliArgs {
    rom_path: String,
    max_steps: Option<usize>,
    trace: bool,
    headless: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum StepOutcome {
    Continue,
    Halted,
}

struct RomProfile {
    cycles_per_frame: usize,
    background: Color,
    foreground: Color,
    // CHIP-8 key mapped to Spacebar
    action_key: usize,
}

struct SquareWave {
    phase_step: f32,
    phase: f32,
}

impl AudioCallback for SquareWave {
    type Channel = f32;

    fn callback(&mut self, out: &mut [f32]) {
        for sample in out {
            *sample = if self.phase < 0.5 {
                BEEP_AMPLITUDE
            } else {
                -BEEP_AMPLITUDE
            };
            self.phase = (self.phase + self.phase_step) % 1.0;
        }
    }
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

// Physical layout 1234/QWER/ASDF/ZXCV -> CHIP-8 123C/456D/789E/A0BF
fn map_key(scancode: Scancode, action_key: usize) -> Option<usize> {
    use Scancode::*;
    Some(match scancode {
        Space => action_key,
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

fn step_cpu(cpu: &mut Cpu, step_count: usize, trace: bool) -> StepOutcome {
    let (pc_before, raw, instr) = cpu.step_with_trace();
    if trace {
        let instr_text = format!("{instr:?}");
        println!(
            "[{step_count:04}] {pc_before:#05X}: {:02X}{:02X} {instr_text:<32} | {cpu}",
            raw[0], raw[1]
        );
    }
    // FX0A also leaves PC unchanged while waiting, so check for a real self-jump.
    if matches!(instr, Instruction::Jump { addr } if addr == pc_before) {
        StepOutcome::Halted
    } else {
        StepOutcome::Continue
    }
}

fn run_headless(cpu: &mut Cpu, args: &CliArgs) {
    let max_steps = args.max_steps.unwrap_or(DEFAULT_MAX_STEPS);
    for step_count in 1..=max_steps {
        let outcome = step_cpu(cpu, step_count, args.trace);
        // Keep the delay timer moving so ROMs that wait on it can progress.
        if step_count % HEADLESS_CYCLES_PER_FRAME == 0 {
            cpu.tick_timers();
        }
        if outcome == StepOutcome::Halted {
            println!("Halted at self-loop after {step_count} steps");
            return;
        }
    }
    println!("Reached step limit ({max_steps})");
}

fn profile_for(path: &str) -> RomProfile {
    if path.ends_with("slipperyslope.ch8") {
        RomProfile {
            cycles_per_frame: 30,
            background: Color::RGB(0xB0, 0xE0, 0xE6),
            foreground: Color::RGB(0x00, 0x00, 0x80),
            action_key: 0x6,
        }
    } else if path.ends_with("dinorun.ch8") {
        RomProfile {
            cycles_per_frame: 15,
            background: Color::RGB(0xC7, 0xF0, 0xD8),
            foreground: Color::RGB(0x00, 0x40, 0x20),
            action_key: 0x5,
        }
    } else {
        RomProfile {
            cycles_per_frame: 15,
            background: Color::BLACK,
            foreground: Color::WHITE,
            action_key: 0x5,
        }
    }
}

fn open_beeper(audio: &sdl2::AudioSubsystem) -> Result<AudioDevice<SquareWave>, String> {
    let spec = AudioSpecDesired {
        freq: Some(AUDIO_SAMPLE_RATE),
        channels: Some(1),
        samples: Some(AUDIO_BUFFER_SAMPLES),
    };
    audio.open_playback(None, &spec, |obtained| SquareWave {
        phase_step: BEEP_FREQUENCY_HZ / obtained.freq as f32,
        phase: 0.0,
    })
}

/// Polls pending SDL events and updates keypad state. Returns `true` to quit.
fn handle_events(events: &mut EventPump, cpu: &mut Cpu, action_key: usize) -> bool {
    for event in events.poll_iter() {
        match event {
            Event::Quit { .. }
            | Event::KeyDown {
                scancode: Some(Scancode::Escape),
                ..
            } => return true,
            Event::KeyDown {
                scancode: Some(scancode),
                ..
            } => {
                if let Some(key) = map_key(scancode, action_key) {
                    cpu.set_key(key, true);
                }
            }
            Event::KeyUp {
                scancode: Some(scancode),
                ..
            } => {
                if let Some(key) = map_key(scancode, action_key) {
                    cpu.set_key(key, false);
                }
            }
            _ => {}
        }
    }
    false
}

fn draw_display(
    canvas: &mut Canvas<Window>,
    display: &[bool],
    profile: &RomProfile,
) -> Result<(), String> {
    canvas.set_draw_color(profile.background);
    canvas.clear();
    canvas.set_draw_color(profile.foreground);

    for (y, row) in display.as_chunks::<SCREEN_WIDTH>().0.iter().enumerate() {
        for (x, &is_lit) in row.iter().enumerate() {
            if is_lit {
                canvas.draw_point(Point::new(x as i32, y as i32))?;
            }
        }
    }
    canvas.present();
    Ok(())
}

fn run_window(cpu: &mut Cpu, args: &CliArgs) -> Result<(), String> {
    let sdl = sdl2::init()?;
    let video = sdl.video()?;
    let audio = sdl.audio()?;

    let window = video
        .window(
            "CHIP-8",
            SCREEN_WIDTH as u32 * WINDOW_SCALE,
            SCREEN_HEIGHT as u32 * WINDOW_SCALE,
        )
        .position_centered()
        .build()
        .map_err(|err| err.to_string())?;
    let mut canvas = window
        .into_canvas()
        .build()
        .map_err(|err| err.to_string())?;
    canvas
        .set_logical_size(SCREEN_WIDTH as u32, SCREEN_HEIGHT as u32)
        .map_err(|err| err.to_string())?;

    let beeper = open_beeper(&audio)?;
    let mut events = sdl.event_pump()?;
    let frame_duration = Duration::from_nanos(1_000_000_000 / TARGET_FPS);
    let profile = profile_for(&args.rom_path);

    let mut step_count = 0;
    let mut halted = false;

    loop {
        let frame_start = Instant::now();

        if handle_events(&mut events, cpu, profile.action_key) {
            break;
        }

        // After a self-loop, stop executing instructions but keep the window open.
        let mut reached_step_limit = false;
        for _ in 0..profile.cycles_per_frame {
            if halted {
                break;
            }
            step_count += 1;
            halted = step_cpu(cpu, step_count, args.trace) == StepOutcome::Halted;
            if args.max_steps == Some(step_count) {
                reached_step_limit = true;
                break;
            }
        }

        if cpu.sound_active() {
            beeper.resume();
        } else {
            beeper.pause();
        }
        cpu.tick_timers();

        draw_display(&mut canvas, cpu.display(), &profile)?;

        if reached_step_limit {
            break;
        }

        if let Some(remaining) = frame_duration.checked_sub(frame_start.elapsed()) {
            std::thread::sleep(remaining);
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
