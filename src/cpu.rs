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
mod tests {
    use super::*;

    #[test]
    fn fetch_reads_bytes_and_advances_pc() {
        let mut cpu = Cpu::new();
        cpu.load_rom(&[0xF2, 0x65, 0x83, 0x00]);

        assert_eq!(cpu.fetch(), [0xF2, 0x65]);
        assert_eq!(cpu.pc, 0x202);
        assert_eq!(cpu.fetch(), [0x83, 0x00]);
        assert_eq!(cpu.pc, 0x204);
    }

    #[test]
    fn step_with_trace_reports_instruction_and_pc() {
        let mut cpu = Cpu::new();
        cpu.load_rom(&[0x60, 0x0C, 0x12, 0x02]);

        let (pc_before, raw, instr) = cpu.step_with_trace();
        assert_eq!(pc_before, 0x200);
        assert_eq!(raw, [0x60, 0x0C]);
        assert!(matches!(instr, Instruction::SetX { x: 0, nn: 0x0C }));
        assert_eq!(cpu.pc(), 0x202);
        assert_eq!(cpu.registers[0], 0x0C);

        let (pc_before, raw, instr) = cpu.step_with_trace();
        assert_eq!(pc_before, 0x202);
        assert_eq!(raw, [0x12, 0x02]);
        assert!(matches!(instr, Instruction::Jump { nnn: 0x202 }));
        assert_eq!(cpu.pc(), pc_before);
    }

    #[test]
    fn decode_valid_opcodes() {
        let cpu = Cpu::new();

        assert!(matches!(
            cpu.decode([0xF2, 0x65]),
            Instruction::Load { x: 2 }
        ));
        assert!(matches!(
            cpu.decode([0xF3, 0x55]),
            Instruction::Store { x: 3 }
        ));
        assert!(matches!(
            cpu.decode([0x83, 0x10]),
            Instruction::Alu {
                dst: 3,
                src: 1,
                op: AluOp::Assign
            }
        ));
        assert!(matches!(
            cpu.decode([0x83, 0x11]),
            Instruction::Alu {
                dst: 3,
                src: 1,
                op: AluOp::Or
            }
        ));
        assert!(matches!(
            cpu.decode([0x83, 0x12]),
            Instruction::Alu {
                dst: 3,
                src: 1,
                op: AluOp::And
            }
        ));
        assert!(matches!(
            cpu.decode([0x83, 0x13]),
            Instruction::Alu {
                dst: 3,
                src: 1,
                op: AluOp::Xor
            }
        ));
        assert!(matches!(
            cpu.decode([0x83, 0x14]),
            Instruction::Alu {
                dst: 3,
                src: 1,
                op: AluOp::Add
            }
        ));
        assert!(matches!(
            cpu.decode([0x83, 0x15]),
            Instruction::Alu {
                dst: 3,
                src: 1,
                op: AluOp::Sub
            }
        ));
        assert!(matches!(
            cpu.decode([0x83, 0x16]),
            Instruction::Alu {
                dst: 3,
                src: 1,
                op: AluOp::Shr
            }
        ));
        assert!(matches!(
            cpu.decode([0x83, 0x17]),
            Instruction::Alu {
                dst: 3,
                src: 1,
                op: AluOp::SubRev
            }
        ));
        assert!(matches!(
            cpu.decode([0x83, 0x1E]),
            Instruction::Alu {
                dst: 3,
                src: 1,
                op: AluOp::Shl
            }
        ));
    }

    #[test]
    #[should_panic(expected = "unknown opcode: 0x800F")]
    fn decode_unknown_alu_sub_opcode_panics() {
        let cpu = Cpu::new();
        cpu.decode([0x80, 0x0F]);
    }

    #[test]
    #[should_panic(expected = "unknown opcode: 0xF099")]
    fn decode_unknown_f_opcode_panics() {
        let cpu = Cpu::new();
        cpu.decode([0xF0, 0x99]);
    }

    #[test]
    fn execute_load_and_store_with_index() {
        let mut cpu = Cpu::new();
        cpu.i = 0x100;
        cpu.memory[0x100..0x103].copy_from_slice(&[0x0A, 0x0B, 0x0C]);

        cpu.execute(Instruction::Load { x: 2 });
        assert_eq!(&cpu.registers[0..3], &[0x0A, 0x0B, 0x0C]);
        assert_eq!(cpu.i, 0x103);

        cpu.i = 0x150;
        cpu.execute(Instruction::Store { x: 2 });
        assert_eq!(&cpu.memory[0x150..0x153], &[0x0A, 0x0B, 0x0C]);
        assert_eq!(cpu.i, 0x153);
    }

    #[test]
    fn decode_remaining_opcodes() {
        let cpu = Cpu::new();

        assert!(matches!(cpu.decode([0x00, 0xEE]), Instruction::Ret));
        assert!(matches!(
            cpu.decode([0x23, 0x45]),
            Instruction::Call { nnn: 0x345 }
        ));
        assert!(matches!(
            cpu.decode([0x31, 0xAB]),
            Instruction::SkipEqual { x: 1, nn: 0xAB }
        ));
        assert!(matches!(
            cpu.decode([0x42, 0xCD]),
            Instruction::SkipNotEqual { x: 2, nn: 0xCD }
        ));
        assert!(matches!(
            cpu.decode([0x53, 0x40]),
            Instruction::SkipXY { x: 3, y: 4 }
        ));
        assert!(matches!(
            cpu.decode([0x95, 0x60]),
            Instruction::SkipNotXY { x: 5, y: 6 }
        ));
        assert!(matches!(
            cpu.decode([0xB3, 0x20]),
            Instruction::JumpVN { nnn: 0x320 }
        ));
        assert!(matches!(
            cpu.decode([0xC7, 0xF0]),
            Instruction::Rand { x: 7, nn: 0xF0 }
        ));
        assert!(matches!(
            cpu.decode([0xF8, 0x1E]),
            Instruction::AddVxI { x: 8 }
        ));
        assert!(matches!(
            cpu.decode([0xF9, 0x29]),
            Instruction::FontI { x: 9 }
        ));
        assert!(matches!(
            cpu.decode([0xFA, 0x33]),
            Instruction::Bcd { x: 10 }
        ));
    }

    #[test]
    #[should_panic(expected = "unknown opcode: 0x5011")]
    fn decode_invalid_skip_xy_panics() {
        let cpu = Cpu::new();
        cpu.decode([0x50, 0x11]);
    }

    #[test]
    #[should_panic(expected = "unknown opcode: 0x9011")]
    fn decode_invalid_skip_not_xy_panics() {
        let cpu = Cpu::new();
        cpu.decode([0x90, 0x11]);
    }

    #[test]
    fn execute_call_and_ret() {
        let mut cpu = Cpu::new();
        cpu.pc = 0x202;

        cpu.execute(Instruction::Call { nnn: 0x300 });
        assert_eq!(cpu.sp, 1);
        assert_eq!(cpu.stack[0], 0x202);
        assert_eq!(cpu.pc, 0x300);

        cpu.pc = 0x302;
        cpu.execute(Instruction::Call { nnn: 0x400 });
        assert_eq!(cpu.sp, 2);
        assert_eq!(cpu.stack[1], 0x302);
        assert_eq!(cpu.pc, 0x400);

        cpu.execute(Instruction::Ret);
        assert_eq!(cpu.sp, 1);
        assert_eq!(cpu.pc, 0x302);

        cpu.execute(Instruction::Ret);
        assert_eq!(cpu.sp, 0);
        assert_eq!(cpu.pc, 0x202);
    }

    #[test]
    fn execute_skip_instructions() {
        let mut cpu = Cpu::new();
        cpu.registers[0] = 0x42;
        cpu.registers[1] = 0x42;
        cpu.registers[2] = 0x99;

        // 3XNN: SkipEqual
        cpu.pc = 0x200;
        cpu.execute(Instruction::SkipEqual { x: 0, nn: 0x42 });
        assert_eq!(cpu.pc, 0x202);
        cpu.execute(Instruction::SkipEqual { x: 0, nn: 0x99 });
        assert_eq!(cpu.pc, 0x202);

        // 4XNN: SkipNotEqual
        cpu.pc = 0x200;
        cpu.execute(Instruction::SkipNotEqual { x: 0, nn: 0x99 });
        assert_eq!(cpu.pc, 0x202);
        cpu.execute(Instruction::SkipNotEqual { x: 0, nn: 0x42 });
        assert_eq!(cpu.pc, 0x202);

        // 5XY0: SkipXY
        cpu.pc = 0x200;
        cpu.execute(Instruction::SkipXY { x: 0, y: 1 });
        assert_eq!(cpu.pc, 0x202);
        cpu.execute(Instruction::SkipXY { x: 0, y: 2 });
        assert_eq!(cpu.pc, 0x202);

        // 9XY0: SkipNotXY
        cpu.pc = 0x200;
        cpu.execute(Instruction::SkipNotXY { x: 0, y: 2 });
        assert_eq!(cpu.pc, 0x202);
        cpu.execute(Instruction::SkipNotXY { x: 0, y: 1 });
        assert_eq!(cpu.pc, 0x202);
    }

    #[test]
    fn execute_jump_vn_uses_v0() {
        let mut cpu = Cpu::new();
        cpu.registers[0] = 0x04;
        cpu.registers[3] = 0x99;

        cpu.execute(Instruction::JumpVN { nnn: 0x320 });
        assert_eq!(cpu.pc, 0x324);
    }

    #[test]
    fn execute_rand_applies_mask_deterministically() {
        let mut cpu = Cpu::new();
        cpu.rng_state = 0x1234_5678;

        let initial_state = cpu.rng_state;
        cpu.execute(Instruction::Rand { x: 0, nn: 0x0F });
        assert_ne!(cpu.rng_state, initial_state);
        assert_eq!(cpu.registers[0] & !0x0F, 0);

        cpu.execute(Instruction::Rand { x: 1, nn: 0x00 });
        assert_eq!(cpu.registers[1], 0x00);
    }

    #[test]
    fn execute_add_vx_i_and_font_i() {
        let mut cpu = Cpu::new();

        // AddVxI: normal add, wrapping add, and leaves VF untouched on COSMAC VIP
        cpu.i = 0x200;
        cpu.registers[0] = 0x05;
        cpu.registers[0xF] = 1;
        cpu.execute(Instruction::AddVxI { x: 0 });
        assert_eq!(cpu.i, 0x205);
        assert_eq!(cpu.registers[0xF], 1);

        cpu.i = 0xFFF8;
        cpu.registers[0] = 0x10;
        cpu.execute(Instruction::AddVxI { x: 0 });
        assert_eq!(cpu.i, 0x0008);
        assert_eq!(cpu.registers[0xF], 1);

        // FontI: low nibble selects 5-byte font sprite offset from FONT_START
        cpu.registers[0] = 0x00;
        cpu.execute(Instruction::FontI { x: 0 });
        assert_eq!(cpu.i, FONT_START);

        cpu.registers[0] = 0x0F;
        cpu.execute(Instruction::FontI { x: 0 });
        assert_eq!(cpu.i, FONT_START + 75);

        cpu.registers[0] = 0x1A;
        cpu.execute(Instruction::FontI { x: 0 });
        assert_eq!(cpu.i, FONT_START + 50);
    }

    #[test]
    fn execute_bcd_stores_decimal_digits() {
        let mut cpu = Cpu::new();
        cpu.i = 0x300;

        for (value, expected) in [
            (0, [0, 0, 0]),
            (100, [1, 0, 0]),
            (239, [2, 3, 9]),
            (255, [2, 5, 5]),
        ] {
            cpu.registers[0] = value;
            cpu.execute(Instruction::Bcd { x: 0 });
            assert_eq!(&cpu.memory[0x300..0x303], &expected);
        }
    }

    #[test]
    fn execute_alu_ops() {
        let mut cpu = Cpu::new();

        cpu.registers[0] = 0x0A;
        cpu.registers[1] = 0x03;

        // Assign does not touch VF
        cpu.registers[0xF] = 1;
        cpu.execute(Instruction::Alu {
            dst: 2,
            src: 0,
            op: AluOp::Assign,
        });
        assert_eq!(cpu.registers[2], 0x0A);
        assert_eq!(cpu.registers[0xF], 1);

        // OR, AND, XOR always reset VF = 0 on COSMAC VIP
        cpu.execute(Instruction::Alu {
            dst: 2,
            src: 1,
            op: AluOp::Or,
        });
        assert_eq!(cpu.registers[2], 0x0B);
        assert_eq!(cpu.registers[0xF], 0);

        cpu.registers[0xF] = 1;
        cpu.execute(Instruction::Alu {
            dst: 2,
            src: 0,
            op: AluOp::And,
        });
        assert_eq!(cpu.registers[2], 0x0A);
        assert_eq!(cpu.registers[0xF], 0);

        cpu.registers[0xF] = 1;
        cpu.execute(Instruction::Alu {
            dst: 2,
            src: 1,
            op: AluOp::Xor,
        });
        assert_eq!(cpu.registers[2], 0x09);
        assert_eq!(cpu.registers[0xF], 0);

        // Add: overflow sets VF = 1, no overflow sets VF = 0
        cpu.registers[2] = 0xFF;
        cpu.execute(Instruction::Alu {
            dst: 2,
            src: 1,
            op: AluOp::Add,
        });
        assert_eq!(cpu.registers[2], 0x02);
        assert_eq!(cpu.registers[0xF], 1);

        cpu.execute(Instruction::Alu {
            dst: 2,
            src: 1,
            op: AluOp::Add,
        });
        assert_eq!(cpu.registers[2], 0x05);
        assert_eq!(cpu.registers[0xF], 0);

        // Sub: no borrow (vx >= vy) sets VF = 1, borrow sets VF = 0
        cpu.execute(Instruction::Alu {
            dst: 0,
            src: 1,
            op: AluOp::Sub,
        });
        assert_eq!(cpu.registers[0], 0x07);
        assert_eq!(cpu.registers[0xF], 1);

        cpu.registers[0] = 0x02;
        cpu.execute(Instruction::Alu {
            dst: 0,
            src: 1,
            op: AluOp::Sub,
        });
        assert_eq!(cpu.registers[0], 0xFF);
        assert_eq!(cpu.registers[0xF], 0);

        // Shr shifts VY (not VX) into VX and puts shifted-out LSB into VF
        cpu.registers[0] = 0xAA;
        cpu.registers[1] = 0x03;
        cpu.execute(Instruction::Alu {
            dst: 0,
            src: 1,
            op: AluOp::Shr,
        });
        assert_eq!(cpu.registers[0], 0x01);
        assert_eq!(cpu.registers[0xF], 1);

        // SubRev: vy - vx, VF = 1 if no borrow (vy >= vx), else 0
        cpu.registers[0] = 0x07;
        cpu.registers[1] = 0x05;
        cpu.execute(Instruction::Alu {
            dst: 1,
            src: 0,
            op: AluOp::SubRev,
        });
        assert_eq!(cpu.registers[1], 0x02);
        assert_eq!(cpu.registers[0xF], 1);

        cpu.registers[0] = 0x01;
        cpu.registers[1] = 0x05;
        cpu.execute(Instruction::Alu {
            dst: 1,
            src: 0,
            op: AluOp::SubRev,
        });
        assert_eq!(cpu.registers[1], 0xFC);
        assert_eq!(cpu.registers[0xF], 0);

        // Shl shifts VY (not VX) into VX and puts shifted-out MSB into VF
        cpu.registers[2] = 0x00;
        cpu.registers[1] = 0xFE;
        cpu.execute(Instruction::Alu {
            dst: 2,
            src: 1,
            op: AluOp::Shl,
        });
        assert_eq!(cpu.registers[2], 0xFC);
        assert_eq!(cpu.registers[0xF], 1);
    }

    #[test]
    fn execute_alu_dst_vf_keeps_flag() {
        let mut cpu = Cpu::new();

        cpu.registers[0xF] = 0xFF;
        cpu.registers[1] = 0x01;
        cpu.execute(Instruction::Alu {
            dst: 0xF,
            src: 1,
            op: AluOp::Add,
        });
        assert_eq!(cpu.registers[0xF], 1);

        cpu.registers[0xF] = 0x02;
        cpu.registers[1] = 0x05;
        cpu.execute(Instruction::Alu {
            dst: 0xF,
            src: 1,
            op: AluOp::Sub,
        });
        assert_eq!(cpu.registers[0xF], 0);

        cpu.registers[1] = 0x80;
        cpu.execute(Instruction::Alu {
            dst: 0xF,
            src: 1,
            op: AluOp::Shl,
        });
        assert_eq!(cpu.registers[0xF], 1);
    }

    #[test]
    fn run_sample_program() {
        let rom = [
            0xF2, 0x65, // Load V0..=V2, I += 3 -> I = 0x003
            0x83, 0x00, // V3 = V0 -> 10, VF unchanged
            0x83, 0x11, // V3 |= V1 -> 11, VF = 0
            0x83, 0x02, // V3 &= V0 -> 10, VF = 0
            0x83, 0x13, // V3 ^= V1 -> 9, VF = 0
            0x82, 0x14, // V2 += V1 -> 2, VF = 1 (overflow)
            0x80, 0x15, // V0 -= V1 -> 7, VF = 1 (no borrow)
            0x80, 0x16, // V0 = V1 >> 1 -> 1, VF = 1
            0x81, 0x07, // V1 = V0 - V1 -> 254, VF = 0 (borrow)
            0x82, 0x1E, // V2 = V1 << 1 -> 252, VF = 1
            0xF3, 0x55, // Store V0..=V3 at memory[0x003..=0x006], I += 4 -> I = 0x007
        ];

        let mut cpu = Cpu::new();
        cpu.load_rom(&rom);
        cpu.memory[0x000..0x003].copy_from_slice(&[0x0A, 0x03, 0xFF]);

        cpu.run();

        assert_eq!(cpu.pc as usize, 0x200 + rom.len());
        assert_eq!(cpu.i, 0x007);
        assert_eq!(&cpu.registers[0..4], &[1, 0xFE, 0xFC, 9]);
        assert_eq!(cpu.registers[0xF], 1);
        assert_eq!(&cpu.memory[0x003..0x007], &[1, 0xFE, 0xFC, 9]);
    }

    #[test]
    fn decode_display_and_control_opcodes() {
        let cpu = Cpu::new();

        assert!(matches!(cpu.decode([0x00, 0xE0]), Instruction::Clear));
        assert!(matches!(
            cpu.decode([0x12, 0x28]),
            Instruction::Jump { nnn: 0x228 }
        ));
        assert!(matches!(
            cpu.decode([0x60, 0x0C]),
            Instruction::SetX { x: 0, nn: 0x0C }
        ));
        assert!(matches!(
            cpu.decode([0x70, 0x09]),
            Instruction::AddX { x: 0, nn: 0x09 }
        ));
        assert!(matches!(
            cpu.decode([0xA2, 0x2A]),
            Instruction::SetIndex { nnn: 0x22A }
        ));
        assert!(matches!(
            cpu.decode([0xD0, 0x1F]),
            Instruction::Draw { x: 0, y: 1, n: 15 }
        ));
    }

    #[test]
    fn execute_clear_jump_set_add_index() {
        let mut cpu = Cpu::new();

        cpu.display[0] = true;
        cpu.display[SCREEN_WIDTH * 10 + 20] = true;
        cpu.execute(Instruction::Clear);
        assert!(cpu.display.iter().all(|&px| !px));

        cpu.execute(Instruction::Jump { nnn: 0x300 });
        assert_eq!(cpu.pc, 0x300);

        cpu.execute(Instruction::SetX { x: 0, nn: 0xFE });
        assert_eq!(cpu.registers[0], 0xFE);

        cpu.registers[0xF] = 0;
        cpu.execute(Instruction::AddX { x: 0, nn: 0x05 });
        assert_eq!(cpu.registers[0], 0x03);
        assert_eq!(cpu.registers[0xF], 0);

        cpu.execute(Instruction::SetIndex { nnn: 0x22A });
        assert_eq!(cpu.i, 0x22A);
    }

    #[test]
    fn execute_draw_collision_and_clipping() {
        let mut cpu = Cpu::new();
        cpu.i = 0x300;
        cpu.memory[0x300] = 0b1010_0000;

        // First draw sets pixels with no collision
        cpu.registers[0] = 2;
        cpu.registers[1] = 3;
        cpu.execute(Instruction::Draw { x: 0, y: 1, n: 1 });
        assert_eq!(cpu.registers[0xF], 0);
        assert!(cpu.display[3 * SCREEN_WIDTH + 2]);
        assert!(!cpu.display[3 * SCREEN_WIDTH + 3]);
        assert!(cpu.display[3 * SCREEN_WIDTH + 4]);

        // Second draw at the same position XORs them off and sets VF = 1
        cpu.execute(Instruction::Draw { x: 0, y: 1, n: 1 });
        assert_eq!(cpu.registers[0xF], 1);
        assert!(!cpu.display[3 * SCREEN_WIDTH + 2]);
        assert!(!cpu.display[3 * SCREEN_WIDTH + 4]);

        // Starting coordinates wrap modulo 64 / 32
        cpu.registers[0] = 66; // 66 % 64 == 2
        cpu.registers[1] = 35; // 35 % 32 == 3
        cpu.execute(Instruction::Draw { x: 0, y: 1, n: 1 });
        assert_eq!(cpu.registers[0xF], 0);
        assert!(cpu.display[3 * SCREEN_WIDTH + 2]);
        assert!(cpu.display[3 * SCREEN_WIDTH + 4]);

        // Clipping at right and bottom edges does not wrap mid-sprite or panic
        cpu.execute(Instruction::Clear);
        cpu.memory[0x300] = 0xFF;
        cpu.memory[0x301] = 0xFF;
        cpu.registers[0] = 62;
        cpu.registers[1] = 31;
        cpu.execute(Instruction::Draw { x: 0, y: 1, n: 2 });
        assert_eq!(cpu.registers[0xF], 0);
        assert!(cpu.display[31 * SCREEN_WIDTH + 62]);
        assert!(cpu.display[31 * SCREEN_WIDTH + 63]);
        assert!(!cpu.display[31 * SCREEN_WIDTH]);
        assert!(!cpu.display[0]);
    }

    #[test]
    fn ibm_logo_rom_renders_correctly() {
        // Canonical 132-byte IBM Logo CHIP-8 test ROM
        const IBM_LOGO_ROM: [u8; 132] = [
            0x00, 0xE0, // 0x200: Clear screen
            0xA2, 0x2A, // 0x202: I = 0x22A
            0x60, 0x0C, // 0x204: V0 = 12
            0x61, 0x08, // 0x206: V1 = 8
            0xD0, 0x1F, // 0x208: Draw sprite (I, 15) at (V0, V1)
            0x70, 0x09, // 0x20A: V0 += 9
            0xA2, 0x39, // 0x20C: I = 0x239
            0xD0, 0x1F, // 0x20E: Draw sprite (B left, 15)
            0xA2, 0x48, // 0x210: I = 0x248
            0x70, 0x08, // 0x212: V0 += 8
            0xD0, 0x1F, // 0x214: Draw sprite (B right, 15)
            0x70, 0x04, // 0x216: V0 += 4
            0xA2, 0x57, // 0x218: I = 0x257
            0xD0, 0x1F, // 0x21A: Draw sprite (M left, 15)
            0x70, 0x08, // 0x21C: V0 += 8
            0xA2, 0x66, // 0x21E: I = 0x266
            0xD0, 0x1F, // 0x220: Draw sprite (M mid, 15)
            0x70, 0x08, // 0x222: V0 += 8
            0xA2, 0x75, // 0x224: I = 0x275
            0xD0, 0x1F, // 0x226: Draw sprite (M right, 15)
            0x12, 0x28, // 0x228: Jump to 0x228 (infinite loop)
            // Sprite data (0x22A..0x284, 6 sprites x 15 bytes)
            0xFF, 0x00, 0xFF, 0x00, 0x3C, 0x00, 0x3C, 0x00, 0x3C, 0x00, 0x3C, 0x00, 0xFF, 0x00,
            0xFF, // 0x22A
            0xFF, 0x00, 0xFE, 0x00, 0x38, 0x00, 0x3F, 0x00, 0x3F, 0x00, 0x38, 0x00, 0xFE, 0x00,
            0xFF, // 0x239
            0x80, 0x00, 0xE0, 0x00, 0xE0, 0x00, 0x80, 0x00, 0x80, 0x00, 0xE0, 0x00, 0xE0, 0x00,
            0x80, // 0x248
            0xF8, 0x00, 0xFC, 0x00, 0x3E, 0x00, 0x3F, 0x00, 0x3B, 0x00, 0x39, 0x00, 0xF8, 0x00,
            0xF8, // 0x257
            0x03, 0x00, 0x07, 0x00, 0x0F, 0x00, 0xBF, 0x00, 0xFB, 0x00, 0xF3, 0x00, 0xE3, 0x00,
            0x43, // 0x266
            0xE0, 0x00, 0xE0, 0x00, 0x80, 0x00, 0x80, 0x00, 0x80, 0x00, 0x80, 0x00, 0xE0, 0x00,
            0xE0, // 0x275
        ];

        let mut cpu = Cpu::new();
        cpu.load_rom(&IBM_LOGO_ROM);

        for _ in 0..25 {
            cpu.step();
        }

        let rendered = cpu.render_display();
        println!("{rendered}");

        let expected_rows = [
            "            ######## #########   #####         #####            ",
            "            ######## ####### ### ######       ######            ",
            "              ####     ###   ###   #####     #####              ",
            "              ####     #######     ####### #######              ",
            "              ####     #######     ### ####### ###              ",
            "              ####     ###   ###   ###  #####  ###              ",
            "            ######## ####### ### #####   ###   #####            ",
            "            ######## #########   #####    #    #####            ",
        ];
        let mut expected = String::new();
        for row in 0..SCREEN_HEIGHT {
            if (8..=22).contains(&row) && row % 2 == 0 {
                expected.push_str(expected_rows[(row - 8) / 2]);
            } else {
                expected.push_str(&" ".repeat(SCREEN_WIDTH));
            }
            expected.push('\n');
        }

        assert_eq!(cpu.pc, 0x228);
        assert_eq!(cpu.i, 0x275);
        assert_eq!(cpu.registers[0], 49);
        assert_eq!(cpu.registers[1], 8);
        assert_eq!(cpu.registers[0xF], 0);
        assert_eq!(rendered, expected);
    }

    #[test]
    fn fontset_loaded_and_fx29_draws_digit() {
        let mut cpu = Cpu::new();
        assert_eq!(&cpu.memory[0x050..0x0A0], &FONTSET);

        // Draw glyph '0' at (0, 0)
        cpu.registers[0] = 0x00;
        cpu.registers[1] = 0;
        cpu.registers[2] = 0;
        cpu.execute(Instruction::FontI { x: 0 });
        cpu.execute(Instruction::Draw { x: 1, y: 2, n: 5 });
        assert_eq!(cpu.registers[0xF], 0);

        // Draw glyph 'A' via low-nibble masking (0x1A -> 0x0A) at (6, 0)
        cpu.registers[0] = 0x1A;
        cpu.registers[1] = 6;
        cpu.registers[2] = 0;
        cpu.execute(Instruction::FontI { x: 0 });
        cpu.execute(Instruction::Draw { x: 1, y: 2, n: 5 });
        assert_eq!(cpu.registers[0xF], 0);

        let rendered = cpu.render_display();
        let rows: Vec<&str> = rendered.lines().take(5).collect();
        let expected_top_rows = [
            "####  ####",
            "#  #  #  #",
            "#  #  ####",
            "#  #  #  #",
            "####  #  #",
        ];
        for (row, expected) in rows.iter().zip(expected_top_rows.iter()) {
            assert_eq!(&row[..expected.len()], *expected);
        }
    }
}
