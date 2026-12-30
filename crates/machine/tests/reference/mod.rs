//! The same machine, written the slow and obvious way: one instruction at a time, straight from the
//! RISC-V manual, with ordinary bounds checks. It exists only to be compared with the fast one.

use std::collections::BTreeSet;

use faux_jumeaux_machine::{call, Image, Stop, MAX_OUTPUT, MAX_TRANSFER, PAGE_SIZE, RAM_SIZE};

pub struct Reference {
    pub x: [u32; 32],
    pub pc: u32,
    pub steps: u32,
    pub ram: Vec<u8>,
    /// Pages the program has written to.
    pub written: BTreeSet<usize>,
    pub output: Vec<u8>,
    input: Vec<u8>,
    code_len: u32,
}

impl Reference {
    pub fn start(image: &Image, body: &[u8], input: &[u8]) -> Self {
        let mut ram = vec![0; RAM_SIZE];
        let (code, data) = body.split_at(image.code_len());
        ram[..code.len()].copy_from_slice(code);
        ram[image.data_addr()..][..data.len()].copy_from_slice(data);
        let mut x = [0; 32];
        x[2] = image.data_addr() as u32;
        Reference {
            x,
            pc: 0,
            steps: 0,
            ram,
            written: BTreeSet::new(),
            output: vec![],
            input: input.to_vec(),
            code_len: image.code_len() as u32,
        }
    }

    pub fn run(&mut self, allowance: u32) -> Stop {
        let end = self.steps + allowance;
        loop {
            match self.step() {
                Ok(jumped) => {
                    self.steps += 1;
                    if jumped && self.steps > end {
                        return Stop::Paused;
                    }
                }
                Err(Stop::Exit) => {
                    self.steps += 1;
                    return Stop::Exit;
                }
                Err(Stop::BadAccess) if self.x[2] < self.code_len || self.x[2] > RAM_SIZE as u32 => {
                    return Stop::StackFull;
                }
                Err(stop) => return stop,
            }
        }
    }

    fn load(&self, address: u32, size: usize) -> Result<u32, Stop> {
        let at = address as usize;
        // The last word is the highest address the machine lets a program use, whatever the size.
        if at > RAM_SIZE - 4 {
            return Err(Stop::BadAccess);
        }
        Ok((0..size).fold(0, |v, i| v | (self.ram[at + i] as u32) << (8 * i)))
    }

    fn write(&mut self, at: usize, byte: u8) {
        self.ram[at] = byte;
        self.written.insert(at / PAGE_SIZE);
    }

    fn store(&mut self, address: u32, size: usize, value: u32) -> Result<(), Stop> {
        let at = address as usize;
        if at > RAM_SIZE - 4 || address < self.code_len {
            return Err(Stop::BadAccess);
        }
        for i in 0..size {
            self.write(at + i, (value >> (8 * i)) as u8);
        }
        Ok(())
    }

    /// Executes one instruction. `Ok(true)` if it jumped.
    fn step(&mut self) -> Result<bool, Stop> {
        if self.pc >= self.code_len {
            return Err(Stop::BadInstruction);
        }
        let pc = self.pc;
        let w = self.load(pc, 4)?;
        let bits = |low: u32, count: u32| (w >> low) & ((1 << count) - 1);
        let sign = |v: u32, width: u32| ((v << (32 - width)) as i32 >> (32 - width)) as u32;
        let (rd, f3, f7) = (bits(7, 5) as usize, bits(12, 3), bits(25, 7));
        let (a, b) = (self.x[bits(15, 5) as usize], self.x[bits(20, 5) as usize]);
        let imm_i = sign(bits(20, 12), 12);
        let imm_s = sign(bits(25, 7) << 5 | bits(7, 5), 12);
        let imm_b = sign(bits(31, 1) << 12 | bits(7, 1) << 11 | bits(25, 6) << 5 | bits(8, 4) << 1, 13);
        let imm_j = sign(bits(31, 1) << 20 | bits(12, 8) << 12 | bits(20, 1) << 11 | bits(21, 10) << 1, 21);

        let mut next = pc + 4;
        let mut jumped = false;
        let mut result = None;
        let mut jump = |target: u32| {
            if target % 4 != 0 || target >= self.code_len {
                return Err(Stop::BadJump);
            }
            next = target;
            jumped = true;
            Ok(())
        };

        match bits(0, 7) {
            0b0110111 => result = Some(w & 0xffff_f000),
            0b0010111 => result = Some(pc.wrapping_add(w & 0xffff_f000)),
            0b1101111 => {
                jump(pc.wrapping_add(imm_j))?;
                result = Some(pc + 4);
            }
            0b1100111 if f3 == 0 => {
                jump(a.wrapping_add(imm_i) & !1)?;
                result = Some(pc + 4);
            }
            0b1100011 => {
                let taken = match f3 {
                    0 => a == b,
                    1 => a != b,
                    4 => (a as i32) < b as i32,
                    5 => a as i32 >= b as i32,
                    6 => a < b,
                    7 => a >= b,
                    _ => return Err(Stop::BadInstruction),
                };
                if taken {
                    jump(pc.wrapping_add(imm_b))?;
                }
            }
            0b0000011 => {
                let at = a.wrapping_add(imm_i);
                result = Some(match f3 {
                    0 => sign(self.load(at, 1)?, 8),
                    1 => sign(self.load(at, 2)?, 16),
                    2 => self.load(at, 4)?,
                    4 => self.load(at, 1)?,
                    5 => self.load(at, 2)?,
                    _ => return Err(Stop::BadInstruction),
                });
            }
            0b0100011 if f3 <= 2 => self.store(a.wrapping_add(imm_s), 1 << f3, b)?,
            0b0010011 => {
                result = Some(match (f3, f7) {
                    (0, _) => a.wrapping_add(imm_i),
                    (2, _) => ((a as i32) < imm_i as i32) as u32,
                    (3, _) => (a < imm_i) as u32,
                    (4, _) => a ^ imm_i,
                    (6, _) => a | imm_i,
                    (7, _) => a & imm_i,
                    (1, 0) => a << bits(20, 5),
                    (5, 0) => a >> bits(20, 5),
                    (5, 32) => (a as i32 >> bits(20, 5)) as u32,
                    _ => return Err(Stop::BadInstruction),
                })
            }
            0b0110011 => {
                let (sa, sb) = (a as i32, b as i32);
                result = Some(match (f7, f3) {
                    (0, 0) => a.wrapping_add(b),
                    (32, 0) => a.wrapping_sub(b),
                    (0, 1) => a << (b & 31),
                    (0, 2) => (sa < sb) as u32,
                    (0, 3) => (a < b) as u32,
                    (0, 4) => a ^ b,
                    (0, 5) => a >> (b & 31),
                    (32, 5) => (sa >> (b & 31)) as u32,
                    (0, 6) => a | b,
                    (0, 7) => a & b,
                    (1, 0) => a.wrapping_mul(b),
                    (1, 1) => ((sa as i128 * sb as i128) >> 32) as u32,
                    (1, 2) => ((sa as i128 * b as i128) >> 32) as u32,
                    (1, 3) => ((a as u128 * b as u128) >> 32) as u32,
                    (1, 4) if b == 0 => u32::MAX,
                    (1, 4) => sa.wrapping_div(sb) as u32,
                    (1, 5) if b == 0 => u32::MAX,
                    (1, 5) => a / b,
                    (1, 6) if b == 0 => a,
                    (1, 6) => sa.wrapping_rem(sb) as u32,
                    (1, 7) if b == 0 => a,
                    (1, 7) => a % b,
                    _ => return Err(Stop::BadInstruction),
                })
            }
            0b0001111 if f3 == 0 => {}
            0b1110011 if w == 0x73 => self.system_call()?,
            _ => return Err(Stop::BadInstruction),
        }

        if let (Some(value), 1..) = (result, rd) {
            self.x[rd] = value;
        }
        self.pc = next;
        Ok(jumped)
    }

    fn system_call(&mut self) -> Result<(), Stop> {
        let (address, length) = (self.x[10] as usize, self.x[11] as usize);
        match self.x[17] {
            call::EXIT | call::EXIT_LINUX => Err(Stop::Exit),
            call::OUT_OF_MEMORY => Err(Stop::HeapFull),
            call::OUT_OF_SCOPE => Err(Stop::OutOfScope),
            call::READ => {
                let count = length.min(self.input.len());
                if address < self.code_len as usize || address + count > RAM_SIZE {
                    return Err(Stop::BadAccess);
                }
                let bytes: Vec<u8> = self.input.drain(..count).collect();
                for (i, byte) in bytes.into_iter().enumerate() {
                    self.write(address + i, byte);
                }
                self.x[10] = count as u32;
                Ok(())
            }
            call::WRITE => {
                if address as u64 + length as u64 > RAM_SIZE as u64 {
                    return Err(Stop::BadAccess);
                }
                if length > MAX_TRANSFER {
                    return Err(Stop::BadAccess);
                }
                if self.output.len() + length > MAX_OUTPUT {
                    return Err(Stop::OutputFull);
                }
                self.output.extend_from_slice(&self.ram[address..address + length]);
                Ok(())
            }
            _ => Err(Stop::BadInstruction),
        }
    }
}
