mod cpu;

use cpu::Cpu;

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
