mod cpu;

use cpu::Cpu;

fn main() {
    let rom: Vec<u8> = vec![
        // Load initial values from memory[0x000..=0x002] into V0..=V2
        0xF2, 0x65, // 0x200: Load V0..=V2 -> V0 = 10, V1 = 3, V2 = 255, I += 3 -> 0x003
        // Run all 9 ALU opcodes (8XY_)
        0x83, 0x00, // 0x202: V3 = V0 (Assign -> V3 = 10, VF unchanged)
        0x83, 0x11, // 0x204: V3 |= V1 (OR -> 10 | 3 = 11, VF = 0)
        0x83, 0x02, // 0x206: V3 &= V0 (AND -> 11 & 10 = 10, VF = 0)
        0x83, 0x13, // 0x208: V3 ^= V1 (XOR -> 10 ^ 3 = 9, VF = 0)
        0x82, 0x14, // 0x20A: V2 += V1 (Add -> 255 + 3 = 2, VF = 1 overflow)
        0x80, 0x15, // 0x20C: V0 -= V1 (Sub -> 10 - 3 = 7, VF = 1 no borrow)
        0x80, 0x16, // 0x20E: V0 = V1 >> 1 (Shift Right -> 3 >> 1 = 1, VF = 1)
        0x81, 0x07, // 0x210: V1 = V0 - V1 (Reverse Sub -> 1 - 3 = 254, VF = 0 borrow)
        0x82, 0x1E, // 0x212: V2 = V1 << 1 (Shift Left -> 254 << 1 = 252, VF = 1)
        // Store results V0..=V3 into memory[0x003..=0x006]
        0xF3, 0x55, // 0x214: Store V0..=V3 into RAM, I += 4 -> 0x007
    ];
    let mut cpu = Cpu::new();
    cpu.load_rom(&rom);
    cpu.memory[0x000] = 0x0A;
    cpu.memory[0x001] = 0x03;
    cpu.memory[0x002] = 0xFF;
    cpu.run();
}
