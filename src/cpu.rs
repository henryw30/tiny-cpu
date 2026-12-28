use std::fmt;

const NUM_REGISTERS: usize = 16;

#[derive(Debug)]
pub enum Instruction {
    Load { x: u8 },
    Store { x: u8 },
    Add { dst: u8, src: u8 },
    Sub { dst: u8, src: u8 },
    Assign { dst: u8, src: u8 },
    Or { dst: u8, src: u8 },
    And { dst: u8, src: u8 },
    ShiftRight { dst: u8, src: u8 },
    ShiftLeft { dst: u8, src: u8 },
    ReverseSub { dst: u8, src: u8 },
    Xor { dst: u8, src: u8 },
}

pub struct Cpu {
    registers: [u8; NUM_REGISTERS],
    pc: usize,
    i: u16,
    pub memory: [u8; 4096],
}

impl fmt::Display for Cpu {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "PC: {:#05X} | I: {:#05X} | V: {:02X?} | MEM[0..4]: {:02X?}",
            self.pc,
            self.i,
            self.registers,
            &self.memory[0x000..0x004]
        )
    }
}

impl Cpu {
    pub fn new() -> Self {
        Self {
            registers: [0; NUM_REGISTERS],
            pc: 0x200,
            i: 0,
            memory: [0; 4096],
        }
    }

    pub fn load_rom(&mut self, rom: &[u8]) {
        let start = 0x200;
        let end = start + rom.len();
        self.memory[start..end].copy_from_slice(rom);
    }

    pub fn fetch(&mut self) -> [u8; 2] {
        let bytes = [self.memory[self.pc], self.memory[self.pc + 1]];
        self.pc += 2;
        bytes
    }

    pub fn decode(&self, raw: [u8; 2]) -> Instruction {
        let opcode = (raw[0] >> 4) & 0x0F;
        let sub_opcode = raw[1] & 0x0F;

        let load_store_op = raw[1];
        match (opcode, sub_opcode, load_store_op) {
            (0x8, 0x0, _) => Instruction::Assign {
                dst: raw[0] & 0x0F,
                src: (raw[1] >> 4) & 0x0F,
            },
            (0x8, 0x1, _) => Instruction::Or {
                dst: raw[0] & 0x0F,
                src: (raw[1] >> 4) & 0x0F,
            },
            (0x8, 0x2, _) => Instruction::And {
                dst: raw[0] & 0x0F,
                src: (raw[1] >> 4) & 0x0F,
            },
            (0x8, 0x3, _) => Instruction::Xor {
                dst: raw[0] & 0x0F,
                src: (raw[1] >> 4) & 0x0F,
            },
            (0x8, 0x4, _) => Instruction::Add {
                dst: raw[0] & 0x0F,
                src: (raw[1] >> 4) & 0x0F,
            },
            (0x8, 0x5, _) => Instruction::Sub {
                dst: raw[0] & 0x0F,
                src: (raw[1] >> 4) & 0x0F,
            },
            (0x8, 0x6, _) => Instruction::ShiftRight {
                dst: raw[0] & 0x0F,
                src: (raw[1] >> 4) & 0x0F,
            },
            (0x8, 0x7, _) => Instruction::ReverseSub {
                dst: raw[0] & 0x0F,
                src: (raw[1] >> 4) & 0x0F,
            },
            (0x8, 0xE, _) => Instruction::ShiftLeft {
                dst: raw[0] & 0x0F,
                src: (raw[1] >> 4) & 0x0F,
            },
            (0xF, _, 0x65) => Instruction::Load { x: raw[0] & 0x0F },
            (0xF, _, 0x55) => Instruction::Store { x: raw[0] & 0x0F },
            _ => panic!("unknown opcode"),
        }
    }

    pub fn execute(&mut self, instr: Instruction) {
        match instr {
            Instruction::Load { x } => {
                for k in 0..=x {
                    let idx = (self.i as usize) + (k as usize);
                    self.registers[k as usize] = self.memory[idx];
                }
            }
            Instruction::Store { x } => {
                for k in 0..=x {
                    let idx = (self.i as usize) + (k as usize);
                    self.memory[idx] = self.registers[k as usize];
                }
            }
            Instruction::Assign { dst, src } => {
                self.registers[dst as usize] = self.registers[src as usize];
            }
            Instruction::Or { dst, src } => {
                self.registers[dst as usize] |= self.registers[src as usize];
            }
            Instruction::And { dst, src } => {
                self.registers[dst as usize] &= self.registers[src as usize];
            }
            Instruction::Xor { dst, src } => {
                self.registers[dst as usize] ^= self.registers[src as usize];
            }
            Instruction::Add { dst, src } => {
                self.registers[dst as usize] =
                    self.registers[dst as usize].wrapping_add(self.registers[src as usize]);
            }
            Instruction::Sub { dst, src } => {
                self.registers[dst as usize] =
                    self.registers[dst as usize].wrapping_sub(self.registers[src as usize]);
            }
            Instruction::ReverseSub { dst, src } => {
                self.registers[dst as usize] =
                    self.registers[src as usize].wrapping_sub(self.registers[dst as usize]);
            }
            Instruction::ShiftRight { dst, src } => {
                self.registers[dst as usize] = self.registers[dst as usize] >> 1;
            }
            Instruction::ShiftLeft { dst, src } => {
                self.registers[dst as usize] = self.registers[dst as usize] << 1;
            }
        }
    }

    pub fn run(&mut self) {
        for _ in 0..11 {
            let raw = self.fetch();
            let instr = self.decode(raw);
            self.execute(instr);
            println!("{}", self);
        }
    }
}
