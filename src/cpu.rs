use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

const NUM_REGISTERS: usize = 16;
const NUM_KEYS: usize = 16;
const STACK_SIZE: usize = 16;
const SCREEN_WIDTH: usize = 64;
const SCREEN_HEIGHT: usize = 32;
const CHAR_WIDTH: u8 = 8;
const START_ADDR: u16 = 0x200;
const FONT_START: u16 = 0x050;
pub const MAX_ROM_SIZE: usize = 4096 - START_ADDR as usize;

const FONTSET: [u8; 80] = [
    0xF0, 0x90, 0x90, 0x90, 0xF0, // 0
    0x20, 0x60, 0x20, 0x20, 0x70, // 1
    0xF0, 0x10, 0xF0, 0x80, 0xF0, // 2
    0xF0, 0x10, 0xF0, 0x10, 0xF0, // 3
    0x90, 0x90, 0xF0, 0x10, 0x10, // 4
    0xF0, 0x80, 0xF0, 0x10, 0xF0, // 5
    0xF0, 0x80, 0xF0, 0x90, 0xF0, // 6
    0xF0, 0x10, 0x20, 0x40, 0x40, // 7
    0xF0, 0x90, 0xF0, 0x90, 0xF0, // 8
    0xF0, 0x90, 0xF0, 0x10, 0xF0, // 9
    0xF0, 0x90, 0xF0, 0x90, 0x90, // A
    0xE0, 0x90, 0xE0, 0x90, 0xE0, // B
    0xF0, 0x80, 0x80, 0x80, 0xF0, // C
    0xE0, 0x90, 0x90, 0x90, 0xE0, // D
    0xF0, 0x80, 0xF0, 0x80, 0xF0, // E
    0xF0, 0x80, 0xF0, 0x80, 0x80, // F
];

#[derive(Debug, Clone, Copy)]
pub enum AluOp {
    Assign,
    Or,
    And,
    Xor,
    Add,
    Sub,
    SubRev,
    Shr,
    Shl,
}

#[derive(Debug, Clone)]
pub enum Instruction {
    Load { x: u8 },
    Store { x: u8 },
    Clear,
    Ret,
    Jump { nnn: u16 },
    Call { nnn: u16 },
    SkipEqual { x: u8, nn: u8 },
    SkipNotEqual { x: u8, nn: u8 },
    SkipXY { x: u8, y: u8 },
    SkipNotXY { x: u8, y: u8 },
    SetX { x: u8, nn: u8 },
    AddX { x: u8, nn: u8 },
    SetIndex { nnn: u16 },
    JumpVN { nnn: u16 },
    Rand { x: u8, nn: u8 },
    Draw { x: u8, y: u8, n: u8 },
    SkipIf { x: u8 },
    SkipIfNot { x: u8 },
    SetVxDelay { x: u8 },
    WaitKey { x: u8 },
    SetDelay { x: u8 },
    SetSound { x: u8 },
    AddVxI { x: u8 },
    FontI { x: u8 },
    Bcd { x: u8 },
    Alu { dst: u8, src: u8, op: AluOp },
}

pub struct Cpu {
    registers: [u8; NUM_REGISTERS],
    pc: u16,
    sp: usize,
    stack: [u16; STACK_SIZE],
    i: u16,
    display: [bool; SCREEN_WIDTH * SCREEN_HEIGHT],
    rng_state: u32,
    delay_timer: u8,
    sound_timer: u8,

    memory: [u8; 4096],
    keys: [bool; NUM_KEYS],
    waiting_key: Option<u8>,
}

impl fmt::Display for Cpu {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "PC: {:#05X} | I: {:#05X} | SP: {:X} | VF: {:02X} | V: {:02X?}",
            self.pc, self.i, self.sp, self.registers[0xF], self.registers,
        )
    }
}

impl Cpu {
    pub fn new() -> Self {
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.subsec_nanos())
            .unwrap_or(0xACE1)
            .max(1);

        let mut memory = [0; 4096];
        let font_start = FONT_START as usize;
        memory[font_start..font_start + FONTSET.len()].copy_from_slice(&FONTSET);

        Self {
            registers: [0; NUM_REGISTERS],
            pc: START_ADDR,
            sp: 0,
            stack: [0; STACK_SIZE],
            i: 0,
            display: [false; SCREEN_WIDTH * SCREEN_HEIGHT],
            rng_state: seed,
            delay_timer: 0,
            sound_timer: 0,
            memory,
            keys: [false; NUM_KEYS],
            waiting_key: None,
        }
    }

    pub fn load_rom(&mut self, rom: &[u8]) {
        let start = 0x200;
        let end = start + rom.len();
        self.memory[start..end].copy_from_slice(rom);
    }

    fn rand_byte(&mut self) -> u8 {
        // Marsaglia's 32-bit Xorshift algorithm
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng_state = x;
        x as u8
    }

    pub fn fetch(&mut self) -> [u8; 2] {
        let bytes = [
            self.memory[self.pc as usize],
            self.memory[self.pc as usize + 1],
        ];
        self.pc += 2;
        bytes
    }

    pub fn decode(&self, raw: [u8; 2]) -> Instruction {
        let [hi, lo] = raw;
        let (op, x, y, n) = (hi >> 4, hi & 0x0F, lo >> 4, lo & 0x0F);

        match (op, x, y, n) {
            (0x8, dst, src, sub) => {
                let alu_op = match sub {
                    0x0 => AluOp::Assign,
                    0x1 => AluOp::Or,
                    0x2 => AluOp::And,
                    0x3 => AluOp::Xor,
                    0x4 => AluOp::Add,
                    0x5 => AluOp::Sub,
                    0x6 => AluOp::Shr,
                    0x7 => AluOp::SubRev,
                    0xE => AluOp::Shl,
                    _ => panic!("unknown opcode: {:#06X}", u16::from_be_bytes(raw)),
                };
                Instruction::Alu {
                    dst,
                    src,
                    op: alu_op,
                }
            }
            (0x0, 0x0, 0xE, 0x0) => Instruction::Clear,
            (0x0, 0x0, 0xE, 0xE) => Instruction::Ret,
            (0x1, _, _, _) => {
                let nnn = ((x as u16) << 8) | ((y as u16) << 4) | (n as u16);
                Instruction::Jump { nnn }
            }
            (0x2, _, _, _) => {
                let nnn = ((x as u16) << 8) | ((y as u16) << 4) | (n as u16);
                Instruction::Call { nnn }
            }
            (0x3, _, _, _) => {
                let nn = (y << 4) | n;
                Instruction::SkipEqual { x, nn }
            }
            (0x4, _, _, _) => {
                let nn = (y << 4) | n;
                Instruction::SkipNotEqual { x, nn }
            }
            (0x5, _, _, 0x0) => Instruction::SkipXY { x, y },
            (0x6, _, _, _) => {
                let nn = (y << 4) | n;
                Instruction::SetX { x, nn }
            }
            (0x7, _, _, _) => {
                let nn = (y << 4) | n;
                Instruction::AddX { x, nn }
            }
            (0x9, _, _, 0x0) => Instruction::SkipNotXY { x, y },
            (0xA, _, _, _) => {
                let nnn = ((x as u16) << 8) | ((y as u16) << 4) | (n as u16);
                Instruction::SetIndex { nnn }
            }
            (0xB, _, _, _) => {
                let nnn = ((x as u16) << 8) | ((y as u16) << 4) | (n as u16);
                Instruction::JumpVN { nnn }
            }
            (0xC, _, _, _) => {
                let nn = (y << 4) | n;
                Instruction::Rand { x, nn }
            }
            (0xD, _, _, _) => Instruction::Draw { x, y, n },
            (0xE, _, 0x9, 0xE) => Instruction::SkipIf { x },
            (0xE, _, 0xA, 0x1) => Instruction::SkipIfNot { x },
            (0xF, x, _, _) => match lo {
                0x07 => Instruction::SetVxDelay { x },
                0x0A => Instruction::WaitKey { x },
                0x15 => Instruction::SetDelay { x },
                0x18 => Instruction::SetSound { x },
                0x1E => Instruction::AddVxI { x },
                0x29 => Instruction::FontI { x },
                0x33 => Instruction::Bcd { x },
                0x55 => Instruction::Store { x },
                0x65 => Instruction::Load { x },
                _ => panic!("unknown opcode: {:#06X}", u16::from_be_bytes(raw)),
            },
            _ => panic!("unknown opcode: {:#06X}", u16::from_be_bytes(raw)),
        }
    }

    pub fn execute(&mut self, instr: Instruction) {
        match instr {
            Instruction::Clear => {
                self.display.fill(false);
            }
            Instruction::Ret => {
                self.sp -= 1;
                self.pc = self.stack[self.sp];
            }
            Instruction::Jump { nnn } => self.pc = nnn,
            Instruction::Call { nnn } => {
                self.stack[self.sp] = self.pc;
                self.sp += 1;
                self.pc = nnn;
            }
            Instruction::SkipEqual { x, nn } => {
                let vx = self.registers[x as usize];
                if vx == nn {
                    self.pc += 2;
                }
            }
            Instruction::SkipNotEqual { x, nn } => {
                let vx = self.registers[x as usize];
                if vx != nn {
                    self.pc += 2;
                }
            }
            Instruction::SkipXY { x, y } => {
                if self.registers[x as usize] == self.registers[y as usize] {
                    self.pc += 2;
                }
            }
            Instruction::SkipNotXY { x, y } => {
                if self.registers[x as usize] != self.registers[y as usize] {
                    self.pc += 2;
                }
            }
            Instruction::SetX { x, nn } => {
                self.registers[x as usize] = nn;
            }
            Instruction::AddX { x, nn } => {
                self.registers[x as usize] = self.registers[x as usize].wrapping_add(nn);
            }
            Instruction::SetIndex { nnn } => self.i = nnn,
            Instruction::JumpVN { nnn } => {
                self.pc = self.registers[0] as u16 + nnn;
            }
            Instruction::Rand { x, nn } => {
                self.registers[x as usize] = self.rand_byte() & nn;
            }
            Instruction::Draw { x, y, n } => {
                self.registers[0xF] = 0;

                let (start_x, start_y) = (
                    self.registers[x as usize] % SCREEN_WIDTH as u8,
                    self.registers[y as usize] % SCREEN_HEIGHT as u8,
                );

                for row in 0..n {
                    let sprite = self.memory[self.i as usize + row as usize];
                    let draw_y = start_y as usize + row as usize;
                    if draw_y >= SCREEN_HEIGHT {
                        break;
                    }

                    for col in 0..CHAR_WIDTH {
                        let draw_x = start_x as usize + col as usize;
                        if draw_x >= SCREEN_WIDTH {
                            break;
                        }

                        // Skip if the sprite pixel is off
                        if (sprite & (0x80 >> col)) == 0 {
                            continue;
                        }

                        let display_idx = draw_y * SCREEN_WIDTH + draw_x;
                        if self.display[display_idx] {
                            self.registers[0xF] = 1;
                        }

                        self.display[display_idx] ^= true;
                    }
                }
            }
            Instruction::SkipIf { x } => {
                let key = (self.registers[x as usize] & 0x0F) as usize;
                if self.keys[key] {
                    self.pc += 2;
                }
            }
            Instruction::SkipIfNot { x } => {
                let key = (self.registers[x as usize] & 0x0F) as usize;
                if !self.keys[key] {
                    self.pc += 2;
                }
            }
            Instruction::Load { x } => {
                for k in 0..=x {
                    let idx = (self.i as usize) + (k as usize);
                    self.registers[k as usize] = self.memory[idx];
                }
                self.i = self.i.wrapping_add((x as u16) + 1);
            }
            Instruction::Store { x } => {
                for k in 0..=x {
                    let idx = (self.i as usize) + (k as usize);
                    self.memory[idx] = self.registers[k as usize];
                }
                self.i = self.i.wrapping_add((x as u16) + 1);
            }
            Instruction::SetVxDelay { x } => {
                self.registers[x as usize] = self.delay_timer;
            }
            Instruction::WaitKey { x } => match self.waiting_key {
                // Key is released
                Some(k) if !self.keys[k as usize] => {
                    self.registers[x as usize] = k;
                    self.waiting_key = None;
                }
                // Key is still held down
                Some(_) => {
                    self.pc -= 2;
                }
                // Key is pressed
                None => {
                    if let Some(key) = self.keys.iter().position(|&down| down) {
                        self.waiting_key = Some(key as u8);
                    }
                    self.pc -= 2;
                }
            },
            Instruction::SetDelay { x } => {
                self.delay_timer = self.registers[x as usize];
            }
            Instruction::SetSound { x } => {
                self.sound_timer = self.registers[x as usize];
            }
            Instruction::AddVxI { x } => {
                self.i = self.i.wrapping_add(self.registers[x as usize] as u16)
            }
            Instruction::FontI { x } => {
                self.i = FONT_START + (self.registers[x as usize] & 0x0F) as u16 * 5;
            }
            Instruction::Bcd { x } => {
                let vx = self.registers[x as usize];
                let i = self.i as usize;

                self.memory[i] = vx / 100;
                self.memory[i + 1] = (vx / 10) % 10;
                self.memory[i + 2] = vx % 10;
            }
            Instruction::Alu { dst, src, op } => {
                let (vx, vy) = (self.registers[dst as usize], self.registers[src as usize]);
                let (result, vf) = match op {
                    AluOp::Assign => (vy, None),
                    AluOp::Or => (vx | vy, Some(0)),
                    AluOp::And => (vx & vy, Some(0)),
                    AluOp::Xor => (vx ^ vy, Some(0)),
                    AluOp::Add => {
                        let (sum, overflow) = vx.overflowing_add(vy);
                        (sum, Some(u8::from(overflow)))
                    }
                    AluOp::Sub => (vx.wrapping_sub(vy), Some(u8::from(vx >= vy))),
                    AluOp::SubRev => (vy.wrapping_sub(vx), Some(u8::from(vy >= vx))),
                    AluOp::Shr => (vy >> 1, Some(vy & 0x01)),
                    AluOp::Shl => (vy << 1, Some(vy >> 7)),
                };

                self.registers[dst as usize] = result;
                if let Some(flag) = vf {
                    self.registers[0xF] = flag;
                }
            }
        }
    }

    #[cfg(test)]
    fn pc(&self) -> u16 {
        self.pc
    }

    pub fn step_with_trace(&mut self) -> (u16, [u8; 2], Instruction) {
        let pc_before = self.pc;
        let raw = self.fetch();
        let instr = self.decode(raw);
        let trace_instr = instr.clone();
        self.execute(instr);
        (pc_before, raw, trace_instr)
    }

    #[cfg(test)]
    pub fn step(&mut self) {
        let _ = self.step_with_trace();
    }

    #[cfg(test)]
    pub fn run(&mut self) {
        for _ in 0..11 {
            self.step();
            println!("{}", self);
        }
    }

    pub fn render_display(&self) -> String {
        let mut out = String::with_capacity((SCREEN_WIDTH + 1) * SCREEN_HEIGHT);
        for row in 0..SCREEN_HEIGHT {
            for col in 0..SCREEN_WIDTH {
                let ch = if self.display[row * SCREEN_WIDTH + col] {
                    '#'
                } else {
                    ' '
                };
                out.push(ch);
            }
            out.push('\n');
        }
        out
    }

    pub fn set_key(&mut self, key: usize, down: bool) {
        self.keys[key] = down;
    }

    pub fn display(&self) -> &[bool] {
        &self.display
    }

    pub fn sound_active(&self) -> bool {
        self.sound_timer > 0
    }

    pub fn tick_timers(&mut self) {
        self.delay_timer = self.delay_timer.saturating_sub(1);
        self.sound_timer = self.sound_timer.saturating_sub(1);
    }
}

#[cfg(test)]
mod tests;
