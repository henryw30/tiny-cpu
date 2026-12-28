use std::fmt;

const NUM_REGISTERS: usize = 16;

#[derive(Debug)]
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

#[derive(Debug)]
pub enum Instruction {
    Load { x: u8 },
    Store { x: u8 },
    Alu { dst: u8, src: u8, op: AluOp },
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
            (0xF, x, _, _) => match lo {
                0x55 => Instruction::Store { x },
                0x65 => Instruction::Load { x },
                _ => panic!("unknown opcode: {:#06X}", u16::from_be_bytes(raw)),
            },
            _ => panic!("unknown opcode: {:#06X}", u16::from_be_bytes(raw)),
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
            Instruction::Alu { dst, src, op } => {
                let (vx, vy) = (self.registers[dst as usize], self.registers[src as usize]);
                self.registers[dst as usize] = match op {
                    AluOp::Assign => vy,
                    AluOp::Or => vx | vy,
                    AluOp::And => vx & vy,
                    AluOp::Xor => vx ^ vy,
                    AluOp::Add => vx.wrapping_add(vy),
                    AluOp::Sub => vx.wrapping_sub(vy),
                    AluOp::SubRev => vy.wrapping_sub(vx),
                    AluOp::Shr => vx >> 1,
                    AluOp::Shl => vx << 1,
                };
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

        cpu.i = 0x150;
        cpu.execute(Instruction::Store { x: 2 });
        assert_eq!(&cpu.memory[0x150..0x153], &[0x0A, 0x0B, 0x0C]);
    }

    #[test]
    fn execute_alu_ops() {
        let mut cpu = Cpu::new();

        cpu.registers[0] = 0x0A;
        cpu.registers[1] = 0x03;

        cpu.execute(Instruction::Alu {
            dst: 2,
            src: 0,
            op: AluOp::Assign,
        });
        assert_eq!(cpu.registers[2], 0x0A);

        cpu.execute(Instruction::Alu {
            dst: 2,
            src: 1,
            op: AluOp::Or,
        });
        assert_eq!(cpu.registers[2], 0x0B);

        cpu.execute(Instruction::Alu {
            dst: 2,
            src: 0,
            op: AluOp::And,
        });
        assert_eq!(cpu.registers[2], 0x0A);

        cpu.execute(Instruction::Alu {
            dst: 2,
            src: 1,
            op: AluOp::Xor,
        });
        assert_eq!(cpu.registers[2], 0x09);

        cpu.registers[2] = 0xFF;
        cpu.execute(Instruction::Alu {
            dst: 2,
            src: 1,
            op: AluOp::Add,
        });
        assert_eq!(cpu.registers[2], 0x02);

        cpu.execute(Instruction::Alu {
            dst: 0,
            src: 1,
            op: AluOp::Sub,
        });
        assert_eq!(cpu.registers[0], 0x07);

        cpu.execute(Instruction::Alu {
            dst: 0,
            src: 1,
            op: AluOp::Shr,
        });
        assert_eq!(cpu.registers[0], 0x03);

        cpu.registers[1] = 0x05;
        cpu.execute(Instruction::Alu {
            dst: 1,
            src: 0,
            op: AluOp::SubRev,
        });
        assert_eq!(cpu.registers[1], 0xFE);

        cpu.execute(Instruction::Alu {
            dst: 2,
            src: 1,
            op: AluOp::Shl,
        });
        assert_eq!(cpu.registers[2], 0x04);
    }

    #[test]
    fn run_sample_program() {
        let rom = [
            0xF2, 0x65, // Load V0..=V2
            0x83, 0x00, // V3 = V0 -> 10
            0x83, 0x11, // V3 |= V1 -> 11
            0x83, 0x02, // V3 &= V0 -> 10
            0x83, 0x13, // V3 ^= V1 -> 9
            0x82, 0x14, // V2 += V1 -> 2 (wrapping)
            0x80, 0x15, // V0 -= V1 -> 7
            0x80, 0x16, // V0 >>= 1 -> 3
            0x81, 0x07, // V1 = V0 - V1 -> 0
            0x82, 0x1E, // V2 <<= 1 -> 4
            0xF3, 0x55, // Store V0..=V3
        ];

        let mut cpu = Cpu::new();
        cpu.load_rom(&rom);
        cpu.memory[0x000..0x003].copy_from_slice(&[0x0A, 0x03, 0xFF]);

        cpu.run();

        assert_eq!(cpu.pc, 0x200 + rom.len());
        assert_eq!(&cpu.registers[0..4], &[3, 0, 4, 9]);
        assert_eq!(&cpu.memory[0x000..0x004], &[3, 0, 4, 9]);
    }
}
