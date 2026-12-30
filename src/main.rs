mod cpu;

use std::env;
use std::fs;
use std::process::ExitCode;

use cpu::{Cpu, MAX_ROM_SIZE};

const DEFAULT_MAX_STEPS: usize = 10_000;
const SCREEN_WIDTH: usize = 64;

struct CliArgs {
    rom_path: String,
    max_steps: usize,
    trace: bool,
}

fn print_usage() {
    eprintln!(
        "Usage: tiny-cpu <rom.ch8> [--steps N] [--trace]\n\
         \n\
         Options:\n\
         \x20 --steps N   Maximum instructions to execute (default: {DEFAULT_MAX_STEPS})\n\
         \x20 --trace     Print each executed instruction and CPU state\n\
         \x20 -h, --help  Show this help message"
    );
}

fn parse_args() -> Result<Option<CliArgs>, String> {
    let mut args = env::args().skip(1);
    let mut rom_path = None;
    let mut max_steps = DEFAULT_MAX_STEPS;
    let mut trace = false;

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => return Ok(None),
            "--trace" => trace = true,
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
                max_steps = parsed;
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
    }))
}

fn print_bordered_display(display: &str) {
    let border = format!("+{}+", "-".repeat(SCREEN_WIDTH));
    println!("{border}");
    for line in display.lines() {
        println!("|{line}|");
    }
    println!("{border}");
}

fn main() -> ExitCode {
    let args = match parse_args() {
        Ok(Some(args)) => args,
        Ok(None) => {
            print_usage();
            return ExitCode::SUCCESS;
        }
        Err(err) => {
            eprintln!("error: {err}\n");
            print_usage();
            return ExitCode::FAILURE;
        }
    };

    let rom = match fs::read(&args.rom_path) {
        Ok(bytes) => bytes,
        Err(err) => {
            eprintln!("error: failed to read '{}': {err}", args.rom_path);
            return ExitCode::FAILURE;
        }
    };

    if rom.is_empty() {
        eprintln!("error: ROM '{}' is empty", args.rom_path);
        return ExitCode::FAILURE;
    }

    if rom.len() > MAX_ROM_SIZE {
        eprintln!(
            "error: ROM '{}' is {} bytes (max supported size is {} bytes)",
            args.rom_path,
            rom.len(),
            MAX_ROM_SIZE
        );
        return ExitCode::FAILURE;
    }

    let mut cpu = Cpu::new();
    cpu.load_rom(&rom);

    let mut steps_executed = 0;
    let mut self_loop_pc = None;

    for step in 1..=args.max_steps {
        let (pc_before, raw, instr) = cpu.step_with_trace();
        steps_executed = step;

        if args.trace {
            let instr_text = format!("{instr:?}");
            println!(
                "[{step:04}] {pc_before:#05X}: {:02X}{:02X} {instr_text:<32} | {cpu}",
                raw[0], raw[1]
            );
        }

        if cpu.pc() == pc_before {
            self_loop_pc = Some(pc_before);
            break;
        }
    }

    match self_loop_pc {
        Some(pc) => println!(
            "Loaded '{}' ({} bytes) — halted at self-loop {pc:#05X} after {steps_executed} steps",
            args.rom_path,
            rom.len()
        ),
        None => println!(
            "Loaded '{}' ({} bytes) — reached step limit ({}) after {steps_executed} steps",
            args.rom_path,
            rom.len(),
            args.max_steps
        ),
    }
    println!("{cpu}");
    print_bordered_display(&cpu.render_display());

    ExitCode::SUCCESS
}
