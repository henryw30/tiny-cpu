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
    assert_eq!(instr, Instruction::SetReg { x: 0, byte: 0x0C });
    assert_eq!(cpu.pc, 0x202);
    assert_eq!(cpu.registers[0], 0x0C);

    let (pc_before, raw, instr) = cpu.step_with_trace();
    assert_eq!(pc_before, 0x202);
    assert_eq!(raw, [0x12, 0x02]);
    assert_eq!(instr, Instruction::Jump { addr: 0x202 });
    assert_eq!(cpu.pc, pc_before);
}

#[test]
fn decode_all_valid_opcodes() {
    let cpu = Cpu::new();

    let cases = [
        ([0x00, 0xE0], Instruction::Clear),
        ([0x00, 0xEE], Instruction::Ret),
        ([0x12, 0x28], Instruction::Jump { addr: 0x228 }),
        ([0x23, 0x45], Instruction::Call { addr: 0x345 }),
        ([0x31, 0xAB], Instruction::SkipEqByte { x: 1, byte: 0xAB }),
        ([0x42, 0xCD], Instruction::SkipNeByte { x: 2, byte: 0xCD }),
        ([0x53, 0x40], Instruction::SkipEqReg { x: 3, y: 4 }),
        ([0x60, 0x0C], Instruction::SetReg { x: 0, byte: 0x0C }),
        ([0x70, 0x09], Instruction::AddReg { x: 0, byte: 0x09 }),
        (
            [0x83, 0x10],
            Instruction::Alu {
                dst: 3,
                src: 1,
                op: AluOp::Assign,
            },
        ),
        (
            [0x83, 0x11],
            Instruction::Alu {
                dst: 3,
                src: 1,
                op: AluOp::Or,
            },
        ),
        (
            [0x83, 0x12],
            Instruction::Alu {
                dst: 3,
                src: 1,
                op: AluOp::And,
            },
        ),
        (
            [0x83, 0x13],
            Instruction::Alu {
                dst: 3,
                src: 1,
                op: AluOp::Xor,
            },
        ),
        (
            [0x83, 0x14],
            Instruction::Alu {
                dst: 3,
                src: 1,
                op: AluOp::Add,
            },
        ),
        (
            [0x83, 0x15],
            Instruction::Alu {
                dst: 3,
                src: 1,
                op: AluOp::Sub,
            },
        ),
        (
            [0x83, 0x16],
            Instruction::Alu {
                dst: 3,
                src: 1,
                op: AluOp::Shr,
            },
        ),
        (
            [0x83, 0x17],
            Instruction::Alu {
                dst: 3,
                src: 1,
                op: AluOp::ReverseSub,
            },
        ),
        (
            [0x83, 0x1E],
            Instruction::Alu {
                dst: 3,
                src: 1,
                op: AluOp::Shl,
            },
        ),
        ([0x95, 0x60], Instruction::SkipNeReg { x: 5, y: 6 }),
        ([0xA2, 0x2A], Instruction::SetIndex { addr: 0x22A }),
        ([0xB3, 0x20], Instruction::JumpWithV0 { addr: 0x320 }),
        ([0xC7, 0xF0], Instruction::Rand { x: 7, mask: 0xF0 }),
        (
            [0xD0, 0x1F],
            Instruction::Draw {
                x: 0,
                y: 1,
                height: 15,
            },
        ),
        ([0xE4, 0x9E], Instruction::SkipKeyPressed { x: 4 }),
        ([0xE5, 0xA1], Instruction::SkipKeyReleased { x: 5 }),
        ([0xF1, 0x07], Instruction::ReadDelayTimer { x: 1 }),
        ([0xF2, 0x0A], Instruction::WaitKey { x: 2 }),
        ([0xF3, 0x15], Instruction::SetDelayTimer { x: 3 }),
        ([0xF4, 0x18], Instruction::SetSoundTimer { x: 4 }),
        ([0xF8, 0x1E], Instruction::AddToIndex { x: 8 }),
        ([0xF9, 0x29], Instruction::SetIndexToFont { x: 9 }),
        ([0xFA, 0x33], Instruction::StoreBcd { x: 10 }),
        ([0xF3, 0x55], Instruction::StoreRegs { max_reg: 3 }),
        ([0xF2, 0x65], Instruction::LoadRegs { max_reg: 2 }),
    ];

    for (raw, expected) in cases {
        assert_eq!(cpu.decode(raw), expected, "opcode {raw:02X?}");
    }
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
fn execute_load_and_store_with_index() {
    let mut cpu = Cpu::new();
    cpu.i = 0x100;
    cpu.memory[0x100..0x103].copy_from_slice(&[0x0A, 0x0B, 0x0C]);

    cpu.execute(Instruction::LoadRegs { max_reg: 2 });
    assert_eq!(&cpu.registers[0..3], &[0x0A, 0x0B, 0x0C]);
    assert_eq!(cpu.i, 0x103);

    cpu.i = 0x150;
    cpu.execute(Instruction::StoreRegs { max_reg: 2 });
    assert_eq!(&cpu.memory[0x150..0x153], &[0x0A, 0x0B, 0x0C]);
    assert_eq!(cpu.i, 0x153);
}

#[test]
fn execute_call_and_ret() {
    let mut cpu = Cpu::new();
    cpu.pc = 0x202;

    cpu.execute(Instruction::Call { addr: 0x300 });
    assert_eq!(cpu.sp, 1);
    assert_eq!(cpu.stack[0], 0x202);
    assert_eq!(cpu.pc, 0x300);

    cpu.pc = 0x302;
    cpu.execute(Instruction::Call { addr: 0x400 });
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

    // 3XNN: SkipEqByte
    cpu.pc = 0x200;
    cpu.execute(Instruction::SkipEqByte { x: 0, byte: 0x42 });
    assert_eq!(cpu.pc, 0x202);
    cpu.execute(Instruction::SkipEqByte { x: 0, byte: 0x99 });
    assert_eq!(cpu.pc, 0x202);

    // 4XNN: SkipNeByte
    cpu.pc = 0x200;
    cpu.execute(Instruction::SkipNeByte { x: 0, byte: 0x99 });
    assert_eq!(cpu.pc, 0x202);
    cpu.execute(Instruction::SkipNeByte { x: 0, byte: 0x42 });
    assert_eq!(cpu.pc, 0x202);

    // 5XY0: SkipEqReg
    cpu.pc = 0x200;
    cpu.execute(Instruction::SkipEqReg { x: 0, y: 1 });
    assert_eq!(cpu.pc, 0x202);
    cpu.execute(Instruction::SkipEqReg { x: 0, y: 2 });
    assert_eq!(cpu.pc, 0x202);

    // 9XY0: SkipNeReg
    cpu.pc = 0x200;
    cpu.execute(Instruction::SkipNeReg { x: 0, y: 2 });
    assert_eq!(cpu.pc, 0x202);
    cpu.execute(Instruction::SkipNeReg { x: 0, y: 1 });
    assert_eq!(cpu.pc, 0x202);
}

#[test]
fn execute_keypad_skip_instructions() {
    let mut cpu = Cpu::new();
    cpu.registers[0] = 0x15; // low nibble -> key 5
    cpu.set_key(0x5, true);

    cpu.pc = 0x200;
    cpu.execute(Instruction::SkipKeyPressed { x: 0 });
    assert_eq!(cpu.pc, 0x202);

    cpu.execute(Instruction::SkipKeyReleased { x: 0 });
    assert_eq!(cpu.pc, 0x202);

    cpu.set_key(0x5, false);
    cpu.execute(Instruction::SkipKeyPressed { x: 0 });
    assert_eq!(cpu.pc, 0x202);

    cpu.execute(Instruction::SkipKeyReleased { x: 0 });
    assert_eq!(cpu.pc, 0x204);
}

#[test]
fn execute_wait_key_waits_for_press_and_release() {
    let mut cpu = Cpu::new();
    cpu.load_rom(&[0xF0, 0x0A, 0x00, 0xE0]);

    // Step 1: no key pressed -> PC rewinds to 0x200
    cpu.step();
    assert_eq!(cpu.pc, 0x200);
    assert_eq!(cpu.waiting_key, None);

    // Step 2: key 0xA pressed -> captured, PC still rewinds while held
    cpu.set_key(0xA, true);
    cpu.step();
    assert_eq!(cpu.pc, 0x200);
    assert_eq!(cpu.waiting_key, Some(0xA));

    // Step 3: key still held -> continues waiting
    cpu.step();
    assert_eq!(cpu.pc, 0x200);

    // Step 4: key released -> stores key in V0 and advances to 0x202
    cpu.set_key(0xA, false);
    cpu.step();
    assert_eq!(cpu.pc, 0x202);
    assert_eq!(cpu.registers[0], 0xA);
    assert_eq!(cpu.waiting_key, None);
}

#[test]
fn execute_timers_and_sound_active() {
    let mut cpu = Cpu::new();
    cpu.registers[0] = 2;
    cpu.registers[1] = 1;

    cpu.execute(Instruction::SetDelayTimer { x: 0 });
    cpu.execute(Instruction::SetSoundTimer { x: 1 });
    assert!(cpu.sound_active());

    cpu.execute(Instruction::ReadDelayTimer { x: 2 });
    assert_eq!(cpu.registers[2], 2);

    cpu.tick_timers();
    assert!(!cpu.sound_active());
    cpu.execute(Instruction::ReadDelayTimer { x: 2 });
    assert_eq!(cpu.registers[2], 1);

    // Saturates at zero rather than underflowing
    cpu.tick_timers();
    cpu.tick_timers();
    assert!(!cpu.sound_active());
    cpu.execute(Instruction::ReadDelayTimer { x: 2 });
    assert_eq!(cpu.registers[2], 0);
}

#[test]
fn execute_jump_with_v0_adds_v0() {
    let mut cpu = Cpu::new();
    cpu.registers[0] = 0x04;
    cpu.registers[3] = 0x99;

    cpu.execute(Instruction::JumpWithV0 { addr: 0x320 });
    assert_eq!(cpu.pc, 0x324);
}

#[test]
fn execute_rand_applies_mask_deterministically() {
    let mut cpu = Cpu::new();
    cpu.rng_state = 0x1234_5678;

    let initial_state = cpu.rng_state;
    cpu.execute(Instruction::Rand { x: 0, mask: 0x0F });
    assert_ne!(cpu.rng_state, initial_state);
    assert_eq!(cpu.registers[0] & !0x0F, 0);

    cpu.execute(Instruction::Rand { x: 1, mask: 0x00 });
    assert_eq!(cpu.registers[1], 0x00);
}

#[test]
fn execute_add_to_index_and_set_index_to_font() {
    let mut cpu = Cpu::new();

    // AddToIndex: normal add, wrapping add, and leaves VF untouched on COSMAC VIP
    cpu.i = 0x200;
    cpu.registers[0] = 0x05;
    cpu.registers[VF] = 1;
    cpu.execute(Instruction::AddToIndex { x: 0 });
    assert_eq!(cpu.i, 0x205);
    assert_eq!(cpu.registers[VF], 1);

    cpu.i = 0xFFF8;
    cpu.registers[0] = 0x10;
    cpu.execute(Instruction::AddToIndex { x: 0 });
    assert_eq!(cpu.i, 0x0008);
    assert_eq!(cpu.registers[VF], 1);

    // SetIndexToFont: low nibble selects 5-byte font sprite offset from FONT_START
    cpu.registers[0] = 0x00;
    cpu.execute(Instruction::SetIndexToFont { x: 0 });
    assert_eq!(cpu.i, FONT_START);

    cpu.registers[0] = 0x0F;
    cpu.execute(Instruction::SetIndexToFont { x: 0 });
    assert_eq!(cpu.i, FONT_START + 75);

    cpu.registers[0] = 0x1A;
    cpu.execute(Instruction::SetIndexToFont { x: 0 });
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
        cpu.execute(Instruction::StoreBcd { x: 0 });
        assert_eq!(&cpu.memory[0x300..0x303], &expected);
    }
}

#[test]
fn execute_alu_ops() {
    let mut cpu = Cpu::new();

    cpu.registers[0] = 0x0A;
    cpu.registers[1] = 0x03;

    // Assign does not touch VF
    cpu.registers[VF] = 1;
    cpu.execute(Instruction::Alu {
        dst: 2,
        src: 0,
        op: AluOp::Assign,
    });
    assert_eq!(cpu.registers[2], 0x0A);
    assert_eq!(cpu.registers[VF], 1);

    // OR, AND, XOR always reset VF = 0 on COSMAC VIP
    cpu.execute(Instruction::Alu {
        dst: 2,
        src: 1,
        op: AluOp::Or,
    });
    assert_eq!(cpu.registers[2], 0x0B);
    assert_eq!(cpu.registers[VF], 0);

    cpu.registers[VF] = 1;
    cpu.execute(Instruction::Alu {
        dst: 2,
        src: 0,
        op: AluOp::And,
    });
    assert_eq!(cpu.registers[2], 0x0A);
    assert_eq!(cpu.registers[VF], 0);

    cpu.registers[VF] = 1;
    cpu.execute(Instruction::Alu {
        dst: 2,
        src: 1,
        op: AluOp::Xor,
    });
    assert_eq!(cpu.registers[2], 0x09);
    assert_eq!(cpu.registers[VF], 0);

    // Add: overflow sets VF = 1, no overflow sets VF = 0
    cpu.registers[2] = 0xFF;
    cpu.execute(Instruction::Alu {
        dst: 2,
        src: 1,
        op: AluOp::Add,
    });
    assert_eq!(cpu.registers[2], 0x02);
    assert_eq!(cpu.registers[VF], 1);

    cpu.execute(Instruction::Alu {
        dst: 2,
        src: 1,
        op: AluOp::Add,
    });
    assert_eq!(cpu.registers[2], 0x05);
    assert_eq!(cpu.registers[VF], 0);

    // Sub: no borrow (vx >= vy) sets VF = 1, borrow sets VF = 0
    cpu.execute(Instruction::Alu {
        dst: 0,
        src: 1,
        op: AluOp::Sub,
    });
    assert_eq!(cpu.registers[0], 0x07);
    assert_eq!(cpu.registers[VF], 1);

    cpu.registers[0] = 0x02;
    cpu.execute(Instruction::Alu {
        dst: 0,
        src: 1,
        op: AluOp::Sub,
    });
    assert_eq!(cpu.registers[0], 0xFF);
    assert_eq!(cpu.registers[VF], 0);

    // Shr shifts VY (not VX) into VX and puts shifted-out LSB into VF
    cpu.registers[0] = 0xAA;
    cpu.registers[1] = 0x03;
    cpu.execute(Instruction::Alu {
        dst: 0,
        src: 1,
        op: AluOp::Shr,
    });
    assert_eq!(cpu.registers[0], 0x01);
    assert_eq!(cpu.registers[VF], 1);

    // ReverseSub: vy - vx, VF = 1 if no borrow (vy >= vx), else 0
    cpu.registers[0] = 0x07;
    cpu.registers[1] = 0x05;
    cpu.execute(Instruction::Alu {
        dst: 1,
        src: 0,
        op: AluOp::ReverseSub,
    });
    assert_eq!(cpu.registers[1], 0x02);
    assert_eq!(cpu.registers[VF], 1);

    cpu.registers[0] = 0x01;
    cpu.registers[1] = 0x05;
    cpu.execute(Instruction::Alu {
        dst: 1,
        src: 0,
        op: AluOp::ReverseSub,
    });
    assert_eq!(cpu.registers[1], 0xFC);
    assert_eq!(cpu.registers[VF], 0);

    // Shl shifts VY (not VX) into VX and puts shifted-out MSB into VF
    cpu.registers[2] = 0x00;
    cpu.registers[1] = 0xFE;
    cpu.execute(Instruction::Alu {
        dst: 2,
        src: 1,
        op: AluOp::Shl,
    });
    assert_eq!(cpu.registers[2], 0xFC);
    assert_eq!(cpu.registers[VF], 1);
}

#[test]
fn execute_alu_dst_vf_keeps_flag() {
    let mut cpu = Cpu::new();

    cpu.registers[VF] = 0xFF;
    cpu.registers[1] = 0x01;
    cpu.execute(Instruction::Alu {
        dst: VF as u8,
        src: 1,
        op: AluOp::Add,
    });
    assert_eq!(cpu.registers[VF], 1);

    cpu.registers[VF] = 0x02;
    cpu.registers[1] = 0x05;
    cpu.execute(Instruction::Alu {
        dst: VF as u8,
        src: 1,
        op: AluOp::Sub,
    });
    assert_eq!(cpu.registers[VF], 0);

    cpu.registers[1] = 0x80;
    cpu.execute(Instruction::Alu {
        dst: VF as u8,
        src: 1,
        op: AluOp::Shl,
    });
    assert_eq!(cpu.registers[VF], 1);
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

    for _ in 0..11 {
        cpu.step();
    }

    assert_eq!(cpu.pc as usize, 0x200 + rom.len());
    assert_eq!(cpu.i, 0x007);
    assert_eq!(&cpu.registers[0..4], &[1, 0xFE, 0xFC, 9]);
    assert_eq!(cpu.registers[VF], 1);
    assert_eq!(&cpu.memory[0x003..0x007], &[1, 0xFE, 0xFC, 9]);
}

#[test]
fn execute_clear_jump_set_add_index() {
    let mut cpu = Cpu::new();

    cpu.display[0] = true;
    cpu.display[SCREEN_WIDTH * 10 + 20] = true;
    cpu.execute(Instruction::Clear);
    assert!(cpu.display.iter().all(|&px| !px));

    cpu.execute(Instruction::Jump { addr: 0x300 });
    assert_eq!(cpu.pc, 0x300);

    cpu.execute(Instruction::SetReg { x: 0, byte: 0xFE });
    assert_eq!(cpu.registers[0], 0xFE);

    cpu.registers[VF] = 0;
    cpu.execute(Instruction::AddReg { x: 0, byte: 0x05 });
    assert_eq!(cpu.registers[0], 0x03);
    assert_eq!(cpu.registers[VF], 0);

    cpu.execute(Instruction::SetIndex { addr: 0x22A });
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
    cpu.execute(Instruction::Draw {
        x: 0,
        y: 1,
        height: 1,
    });
    assert_eq!(cpu.registers[VF], 0);
    assert!(cpu.display[3 * SCREEN_WIDTH + 2]);
    assert!(!cpu.display[3 * SCREEN_WIDTH + 3]);
    assert!(cpu.display[3 * SCREEN_WIDTH + 4]);

    // Second draw at the same position XORs them off and sets VF = 1
    cpu.execute(Instruction::Draw {
        x: 0,
        y: 1,
        height: 1,
    });
    assert_eq!(cpu.registers[VF], 1);
    assert!(!cpu.display[3 * SCREEN_WIDTH + 2]);
    assert!(!cpu.display[3 * SCREEN_WIDTH + 4]);

    // Starting coordinates wrap modulo 64 / 32
    cpu.registers[0] = 66; // 66 % 64 == 2
    cpu.registers[1] = 35; // 35 % 32 == 3
    cpu.execute(Instruction::Draw {
        x: 0,
        y: 1,
        height: 1,
    });
    assert_eq!(cpu.registers[VF], 0);
    assert!(cpu.display[3 * SCREEN_WIDTH + 2]);
    assert!(cpu.display[3 * SCREEN_WIDTH + 4]);

    // Clipping at right and bottom edges does not wrap mid-sprite or panic
    cpu.execute(Instruction::Clear);
    cpu.memory[0x300] = 0xFF;
    cpu.memory[0x301] = 0xFF;
    cpu.registers[0] = 62;
    cpu.registers[1] = 31;
    cpu.execute(Instruction::Draw {
        x: 0,
        y: 1,
        height: 2,
    });
    assert_eq!(cpu.registers[VF], 0);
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
    assert_eq!(cpu.registers[VF], 0);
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
    cpu.execute(Instruction::SetIndexToFont { x: 0 });
    cpu.execute(Instruction::Draw {
        x: 1,
        y: 2,
        height: 5,
    });
    assert_eq!(cpu.registers[VF], 0);

    // Draw glyph 'A' via low-nibble masking (0x1A -> 0x0A) at (6, 0)
    cpu.registers[0] = 0x1A;
    cpu.registers[1] = 6;
    cpu.registers[2] = 0;
    cpu.execute(Instruction::SetIndexToFont { x: 0 });
    cpu.execute(Instruction::Draw {
        x: 1,
        y: 2,
        height: 5,
    });
    assert_eq!(cpu.registers[VF], 0);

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
