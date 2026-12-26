#[derive(Debug)]
enum Instruction {
    Load { reg: usize, value: u8 },
    Add { dst: usize, src: usize },
    Sub { dst: usize, src: usize },
    Print { reg: usize },
    Halt,
}

struct Cpu {
    registers: [u8; 4],
    pc: usize,
    memory: Vec<u8>,
    halted: bool,
}

impl Cpu {
    fn new(program: Vec<u8>) -> Self {
        Self {
            registers: [0; 4],
            pc: 0,
            memory: program,
            halted: false,
        }
    }

    fn fetch(&mut self) -> [u8; 3] {
        let bytes = [
            self.memory[self.pc],
            self.memory[self.pc + 1],
            self.memory[self.pc + 2],
        ];
        self.pc += 3;
        bytes
    }

    fn decode(&self, raw: [u8; 3]) -> Instruction {
        match raw[0] {
            0x01 => Instruction::Load {
                reg: raw[1] as usize,
                value: raw[2],
            },
            0x02 => Instruction::Add {
                dst: raw[1] as usize,
                src: raw[2] as usize,
            },
            0x03 => Instruction::Sub {
                dst: raw[1] as usize,
                src: raw[2] as usize,
            },
            0x04 => Instruction::Print {
                reg: raw[1] as usize,
            },
            0xFF => Instruction::Halt,
            _ => panic!("unknown opcode {:#04x}", raw[0]),
        }
    }

    fn execute(&mut self, instr: Instruction) {
        match instr {
            Instruction::Load { reg, value } => {
                self.registers[reg] = value;
            }
            Instruction::Add { dst, src } => {
                self.registers[dst] = self.registers[dst].wrapping_add(self.registers[src]);
            }
            Instruction::Sub { dst, src } => {
                self.registers[dst] = self.registers[dst].wrapping_sub(self.registers[src]);
            }
            Instruction::Print { reg } => {
                println!(">>> OUTPUT: R{} = {}", reg, self.registers[reg]);
            }
            Instruction::Halt => {
                self.halted = true;
            }
        }
    }

    fn run(&mut self) {
        let mut cycle = 1;
        while !self.halted {
            println!("cycle {}, pc {}", cycle, self.pc);

            let raw = self.fetch();
            println!(
                "  FETCH:   [{:#04x}, {:#04x}, {:#04x}]",
                raw[0], raw[1], raw[2]
            );

            let instr = self.decode(raw);
            println!("decode {:?}", instr);

            self.execute(instr);
            println!("execute: regs={:?}\n", self.registers);

            cycle += 1;
        }
    }
}

fn main() {
    let program = vec![
        0x01, 0, 10, // LOAD R0, 10
        0x01, 1, 5, // LOAD R1, 5
        0x02, 0, 1, // ADD  R0, R1
        0x04, 0, 0, // PRINT R0
        0x03, 0, 1, // SUB  R0, R1
        0x04, 0, 0, // PRINT R0
        0xFF, 0, 0, // HALT
    ];
    let mut cpu = Cpu::new(program);
    cpu.run();
}
