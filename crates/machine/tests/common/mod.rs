#![allow(dead_code)]

use faux_jumeaux_machine::{Image, Memory, HEADER_LEN, MAGIC};

/// A blank memory, allocated without going through the stack.
pub fn zeroed_memory() -> Box<Memory> {
    // SAFETY: `Memory` is made of integers only, for which all zeroes is a valid value, and
    // `Memory::EMPTY` is all zeroes.
    unsafe { Box::<Memory>::new_zeroed().assume_init() }
}

pub fn image_file(code: &[u8], data_addr: u32, data: &[u8]) -> Vec<u8> {
    let mut file = MAGIC.to_vec();
    for word in [code.len() as u32, data_addr, data.len() as u32] {
        file.extend(word.to_le_bytes());
    }
    file.extend(code);
    file.extend(data);
    file
}

pub fn open_image(file: &[u8]) -> (Image, &[u8]) {
    let (header, body) = file.split_first_chunk::<HEADER_LEN>().expect("too short");
    (Image::parse(header, file.len()).expect("bad image"), body)
}

/// Assembles a list of instruction words.
pub fn words(code: &[u32]) -> Vec<u8> {
    code.iter().flat_map(|word| word.to_le_bytes()).collect()
}

/// Number of rounds of a random test; `FJ_ROUNDS=10` runs ten times as many.
pub fn rounds(default: usize) -> usize {
    let factor = std::env::var("FJ_ROUNDS").ok().and_then(|v| v.parse().ok()).unwrap_or(1);
    default * factor
}

/// xorshift64*: good enough to make programs up, and the same everywhere.
pub struct Random(u64);

impl Random {
    pub fn new(seed: u64) -> Self {
        Random(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1)
    }

    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 16
    }

    pub fn below(&mut self, bound: usize) -> usize {
        self.next() as usize % bound
    }

    pub fn pick<'a, T>(&mut self, choices: &'a [T]) -> &'a T {
        &choices[self.below(choices.len())]
    }
}
