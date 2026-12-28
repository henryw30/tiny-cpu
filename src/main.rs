mod cpu;

use cpu::Cpu;

fn main() {
    let rom: Vec<u8> = vec![
        // Load initial values from memory[0x000..=0x002] into V0..=V2
        0xF2, 0x65, // 0x200: Load V0..=V2 -> V0 = 10, V1 = 3, V2 = 255
        // Run all 9 ALU opcodes (8XY_)
        0x83, 0x00, // 0x202: V3 = V0 (Assign -> V3 = 10)
        0x83, 0x11, // 0x204: V3 |= V1 (OR -> 10 | 3 = 11)
        0x83, 0x02, // 0x206: V3 &= V0 (AND -> 11 & 10 = 10)
        0x83, 0x13, // 0x208: V3 ^= V1 (XOR -> 10 ^ 3 = 9)
        0x82, 0x14, // 0x20A: V2 += V1 (Add -> 255 + 3 = 2, VF = 1 overflow)
        0x80, 0x15, // 0x20C: V0 -= V1 (Sub -> 10 - 3 = 7, VF = 1 no borrow)
        0x80, 0x16, // 0x20E: V0 >>= 1 (Shift Right -> 7 >> 1 = 3, VF = 1)
        0x81, 0x07, // 0x210: V1 = V0 - V1 (Reverse Sub -> 3 - 3 = 0, VF = 1)
        0x82, 0x1E, // 0x212: V2 <<= 1 (Shift Left -> 2 << 1 = 4, VF = 0)
        // Store results V0..=V3 back into memory[0x000..=0x003]
        0xF3, 0x55, // 0x214: Store V0..=V3 into RAM
    ];
    let mut cpu = Cpu::new();
    cpu.load_rom(&rom);
    cpu.memory[0x000] = 0x0A;
    cpu.memory[0x001] = 0x03;
    cpu.memory[0x002] = 0xFF;
    cpu.run();
}
