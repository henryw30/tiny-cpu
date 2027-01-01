use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

const MEMORY_SIZE: usize = 4096;
const NUM_REGISTERS: usize = 16;
const VF: usize = 0xF;
const NUM_KEYS: usize = 16;
const STACK_SIZE: usize = 16;
pub const SCREEN_WIDTH: usize = 64;
pub const SCREEN_HEIGHT: usize = 32;
const SPRITE_WIDTH: usize = 8;
const START_ADDR: u16 = 0x200;
const FONT_START: u16 = 0x050;
const FONT_GLYPH_HEIGHT: u16 = 5;
pub const MAX_ROM_SIZE: usize = MEMORY_SIZE - START_ADDR as usize;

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AluOp {
    Assign,
    Or,
    And,
    Xor,
    Add,
    Sub,
    ReverseSub,
    Shr,
    Shl,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Instruction {
    Clear,
    Ret,
    Jump { addr: u16 },
    Call { addr: u16 },
    SkipEqByte { x: u8, byte: u8 },
    SkipNeByte { x: u8, byte: u8 },
    SkipEqReg { x: u8, y: u8 },
    SkipNeReg { x: u8, y: u8 },
    SetReg { x: u8, byte: u8 },
    AddReg { x: u8, byte: u8 },
    SetIndex { addr: u16 },
    JumpWithV0 { addr: u16 },
    Rand { x: u8, mask: u8 },
    Draw { x: u8, y: u8, height: u8 },
    SkipKeyPressed { x: u8 },
    SkipKeyReleased { x: u8 },
    ReadDelayTimer { x: u8 },
    WaitKey { x: u8 },
    SetDelayTimer { x: u8 },
    SetSoundTimer { x: u8 },
    AddToIndex { x: u8 },
    SetIndexToFont { x: u8 },
    StoreBcd { x: u8 },
    StoreRegs { max_reg: u8 },
    LoadRegs { max_reg: u8 },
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

    memory: [u8; MEMORY_SIZE],
    keys: [bool; NUM_KEYS],
    waiting_key: Option<u8>,
}

impl fmt::Display for Cpu {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "PC: {:#05X} | I: {:#05X} | SP: {:X} | VF: {:02X} | V: {:02X?}",
            self.pc, self.i, self.sp, self.registers[VF], self.registers,
        )
    }
}

impl Default for Cpu {
    fn default() -> Self {
        Self::new()
    }
}

fn unknown_opcode(raw: [u8; 2]) -> ! {
    panic!("unknown opcode: {:#06X}", u16::from_be_bytes(raw));
}

impl Cpu {
    pub fn new() -> Self {
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.subsec_nanos())
            .unwrap_or(0xACE1)
            .max(1);

        let mut memory = [0; MEMORY_SIZE];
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
        assert!(
            rom.len() <= MAX_ROM_SIZE,
            "ROM is {} bytes (max supported size is {MAX_ROM_SIZE} bytes)",
            rom.len()
        );
        let start = START_ADDR as usize;
        self.memory[start..start + rom.len()].copy_from_slice(rom);
    }

    fn reg(&self, index: u8) -> u8 {
        self.registers[index as usize]
    }

    fn set_reg(&mut self, index: u8, value: u8) {
        self.registers[index as usize] = value;
    }

    fn skip_if(&mut self, condition: bool) {
        if condition {
            self.pc += 2;
        }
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
        let pc = self.pc as usize;
        assert!(
            pc + 1 < MEMORY_SIZE,
            "program counter out of bounds: {:#05X}",
            self.pc
        );
        let bytes = [self.memory[pc], self.memory[pc + 1]];
        self.pc += 2;
        bytes
    }

    pub fn decode(&self, raw: [u8; 2]) -> Instruction {
        let [hi, lo] = raw;
        let (op, x, y, n) = (hi >> 4, hi & 0x0F, lo >> 4, lo & 0x0F);
        let addr = u16::from_be_bytes(raw) & 0x0FFF;
        let byte = lo;

        match (op, x, y, n) {
            (0x0, 0x0, 0xE, 0x0) => Instruction::Clear,
            (0x0, 0x0, 0xE, 0xE) => Instruction::Ret,
            (0x1, _, _, _) => Instruction::Jump { addr },
            (0x2, _, _, _) => Instruction::Call { addr },
            (0x3, _, _, _) => Instruction::SkipEqByte { x, byte },
            (0x4, _, _, _) => Instruction::SkipNeByte { x, byte },
            (0x5, _, _, 0x0) => Instruction::SkipEqReg { x, y },
            (0x6, _, _, _) => Instruction::SetReg { x, byte },
            (0x7, _, _, _) => Instruction::AddReg { x, byte },
            (0x8, dst, src, sub) => {
                let alu_op = match sub {
                    0x0 => AluOp::Assign,
                    0x1 => AluOp::Or,
                    0x2 => AluOp::And,
                    0x3 => AluOp::Xor,
                    0x4 => AluOp::Add,
                    0x5 => AluOp::Sub,
                    0x6 => AluOp::Shr,
                    0x7 => AluOp::ReverseSub,
                    0xE => AluOp::Shl,
                    _ => unknown_opcode(raw),
                };
                Instruction::Alu {
                    dst,
                    src,
                    op: alu_op,
                }
            }
            (0x9, _, _, 0x0) => Instruction::SkipNeReg { x, y },
            (0xA, _, _, _) => Instruction::SetIndex { addr },
            (0xB, _, _, _) => Instruction::JumpWithV0 { addr },
            (0xC, _, _, _) => Instruction::Rand { x, mask: byte },
            (0xD, _, _, _) => Instruction::Draw { x, y, height: n },
            (0xE, _, 0x9, 0xE) => Instruction::SkipKeyPressed { x },
            (0xE, _, 0xA, 0x1) => Instruction::SkipKeyReleased { x },
            (0xF, x, _, _) => match lo {
                0x07 => Instruction::ReadDelayTimer { x },
                0x0A => Instruction::WaitKey { x },
                0x15 => Instruction::SetDelayTimer { x },
                0x18 => Instruction::SetSoundTimer { x },
                0x1E => Instruction::AddToIndex { x },
                0x29 => Instruction::SetIndexToFont { x },
                0x33 => Instruction::StoreBcd { x },
                0x55 => Instruction::StoreRegs { max_reg: x },
                0x65 => Instruction::LoadRegs { max_reg: x },
                _ => unknown_opcode(raw),
            },
            _ => unknown_opcode(raw),
        }
    }

    pub fn execute(&mut self, instr: Instruction) {
        match instr {
            Instruction::Clear => {
                self.display.fill(false);
            }
            Instruction::Ret => {
                assert!(self.sp > 0, "call stack underflow");
                self.sp -= 1;
                self.pc = self.stack[self.sp];
            }
            Instruction::Jump { addr } => self.pc = addr,
            Instruction::Call { addr } => {
                assert!(self.sp < STACK_SIZE, "call stack overflow");
                self.stack[self.sp] = self.pc;
                self.sp += 1;
                self.pc = addr;
            }
            Instruction::SkipEqByte { x, byte } => self.skip_if(self.reg(x) == byte),
            Instruction::SkipNeByte { x, byte } => self.skip_if(self.reg(x) != byte),
            Instruction::SkipEqReg { x, y } => self.skip_if(self.reg(x) == self.reg(y)),
            Instruction::SkipNeReg { x, y } => self.skip_if(self.reg(x) != self.reg(y)),
            Instruction::SetReg { x, byte } => self.set_reg(x, byte),
            Instruction::AddReg { x, byte } => {
                self.set_reg(x, self.reg(x).wrapping_add(byte));
            }
            Instruction::SetIndex { addr } => self.i = addr,
            Instruction::JumpWithV0 { addr } => {
                self.pc = self.registers[0] as u16 + addr;
            }
            Instruction::Rand { x, mask } => {
                let random = self.rand_byte() & mask;
                self.set_reg(x, random);
            }
            Instruction::Draw { x, y, height } => {
                let start_x = self.reg(x) as usize % SCREEN_WIDTH;
                let start_y = self.reg(y) as usize % SCREEN_HEIGHT;

                self.registers[VF] = 0;

                for row in 0..height as usize {
                    let draw_y = start_y + row;
                    if draw_y >= SCREEN_HEIGHT {
                        break;
                    }
                    let sprite_row = self.memory[self.i as usize + row];

                    for col in 0..SPRITE_WIDTH {
                        let draw_x = start_x + col;
                        if draw_x >= SCREEN_WIDTH {
                            break;
                        }
                        if (sprite_row & (0x80 >> col)) == 0 {
                            continue;
                        }

                        let pixel = &mut self.display[draw_y * SCREEN_WIDTH + draw_x];
                        if *pixel {
                            self.registers[VF] = 1;
                        }
                        *pixel ^= true;
                    }
                }
            }
            Instruction::SkipKeyPressed { x } => {
                let key = (self.reg(x) & 0x0F) as usize;
                self.skip_if(self.keys[key]);
            }
            Instruction::SkipKeyReleased { x } => {
                let key = (self.reg(x) & 0x0F) as usize;
                self.skip_if(!self.keys[key]);
            }
            Instruction::LoadRegs { max_reg } => {
                let start = self.i as usize;
                let count = max_reg as usize + 1;
                self.registers[..count].copy_from_slice(&self.memory[start..start + count]);
                self.i = self.i.wrapping_add(count as u16);
            }
            Instruction::StoreRegs { max_reg } => {
                let start = self.i as usize;
                let count = max_reg as usize + 1;
                self.memory[start..start + count].copy_from_slice(&self.registers[..count]);
                self.i = self.i.wrapping_add(count as u16);
            }
            Instruction::ReadDelayTimer { x } => {
                self.set_reg(x, self.delay_timer);
            }
            Instruction::WaitKey { x } => match self.waiting_key {
                // Key was pressed and has now been released: complete the instruction.
                Some(key) if !self.keys[key as usize] => {
                    self.set_reg(x, key);
                    self.waiting_key = None;
                }
                // Key is still held down: rewind PC to re-execute on the next cycle.
                Some(_) => {
                    self.pc -= 2;
                }
                // No key captured yet: record the first pressed key and keep waiting.
                None => {
                    if let Some(key) = self.keys.iter().position(|&down| down) {
                        self.waiting_key = Some(key as u8);
                    }
                    self.pc -= 2;
                }
            },
            Instruction::SetDelayTimer { x } => {
                self.delay_timer = self.reg(x);
            }
            Instruction::SetSoundTimer { x } => {
                self.sound_timer = self.reg(x);
            }
            Instruction::AddToIndex { x } => {
                self.i = self.i.wrapping_add(self.reg(x) as u16);
            }
            Instruction::SetIndexToFont { x } => {
                let digit = (self.reg(x) & 0x0F) as u16;
                self.i = FONT_START + digit * FONT_GLYPH_HEIGHT;
            }
            Instruction::StoreBcd { x } => {
                let value = self.reg(x);
                let addr = self.i as usize;

                self.memory[addr] = value / 100;
                self.memory[addr + 1] = (value / 10) % 10;
                self.memory[addr + 2] = value % 10;
            }
            Instruction::Alu { dst, src, op } => {
                let vx = self.reg(dst);
                let vy = self.reg(src);
                let (result, flag) = match op {
                    AluOp::Assign => (vy, None),
                    AluOp::Or => (vx | vy, Some(0)),
                    AluOp::And => (vx & vy, Some(0)),
                    AluOp::Xor => (vx ^ vy, Some(0)),
                    AluOp::Add => {
                        let (sum, overflow) = vx.overflowing_add(vy);
                        (sum, Some(u8::from(overflow)))
                    }
                    AluOp::Sub => (vx.wrapping_sub(vy), Some(u8::from(vx >= vy))),
                    AluOp::ReverseSub => (vy.wrapping_sub(vx), Some(u8::from(vy >= vx))),
                    AluOp::Shr => (vy >> 1, Some(vy & 0x01)),
                    AluOp::Shl => (vy << 1, Some(vy >> 7)),
                };

                self.set_reg(dst, result);
                if let Some(vf) = flag {
                    self.registers[VF] = vf;
                }
            }
        }
    }

    pub fn step_with_trace(&mut self) -> (u16, [u8; 2], Instruction) {
        let pc_before = self.pc;
        let raw = self.fetch();
        let instr = self.decode(raw);
        self.execute(instr);
        (pc_before, raw, instr)
    }

    #[cfg(test)]
    pub fn step(&mut self) {
        let _ = self.step_with_trace();
    }

    pub fn render_display(&self) -> String {
        let mut out = String::with_capacity((SCREEN_WIDTH + 1) * SCREEN_HEIGHT);
        for row in self.display.as_chunks::<SCREEN_WIDTH>().0 {
            for &lit in row {
                out.push(if lit { '#' } else { ' ' });
            }
            out.push('\n');
        }
        out
    }

    pub fn set_key(&mut self, key: usize, down: bool) {
        if let Some(slot) = self.keys.get_mut(key) {
            *slot = down;
        }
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
