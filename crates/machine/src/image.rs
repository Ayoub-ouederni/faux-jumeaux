//! The `.fj` file: a program, ready to be loaded.
//!
//! ```text
//! 0   "FJ01"
//! 4   code_len    bytes of code, loaded at address 0
//! 8   data_addr   where the data goes, and where the stack starts
//! 12  data_len    bytes of initialised data
//! 16  code, then data
//! ```
//! Numbers are little-endian. A program is known by the SHA-256 of the whole file, so
//! `sha256sum program.fj` prints the name it has on the chain.

use crate::{MAX_CODE, MIN_STACK, PAGE_SIZE, RAM_SIZE};

pub const MAGIC: [u8; 4] = *b"FJ01";
pub const HEADER_LEN: usize = 16;

/// The header of a program that has been checked.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Image {
    code_len: u32,
    data_addr: u32,
    data_len: u32,
}

/// What is wrong with a file that is not a program.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BadImage {
    /// The file does not start with [`MAGIC`].
    Magic,
    /// The file is longer or shorter than its header says.
    Length,
    /// The code is empty, too long, or not a whole number of instructions.
    Code,
    /// The data overlaps the stack, leaves the memory, or is not aligned.
    Data,
}

impl Image {
    /// Checks the header of a file of `file_len` bytes.
    pub fn parse(header: &[u8; HEADER_LEN], file_len: usize) -> Result<Image, BadImage> {
        let word = |at: usize| {
            u32::from_le_bytes([header[at], header[at + 1], header[at + 2], header[at + 3]])
        };
        if header[..4] != MAGIC {
            return Err(BadImage::Magic);
        }
        let image = Image { code_len: word(4), data_addr: word(8), data_len: word(12) };
        let (code, addr, data) =
            (image.code_len as u64, image.data_addr as u64, image.data_len as u64);
        if code == 0 || code > MAX_CODE as u64 || code % 4 != 0 {
            return Err(BadImage::Code);
        }
        // The stack pointer starts at `data_addr`, and the RISC-V ABI wants it aligned on 16 bytes.
        if addr % 16 != 0 || addr < code + MIN_STACK as u64 || addr + data > RAM_SIZE as u64 {
            return Err(BadImage::Data);
        }
        if file_len as u64 != HEADER_LEN as u64 + code + data {
            return Err(BadImage::Length);
        }
        Ok(image)
    }

    /// Is this page all zeroes when the program starts?
    pub fn is_blank(&self, page: usize) -> bool {
        let (start, end) = (page * PAGE_SIZE, (page + 1) * PAGE_SIZE);
        let data_end = self.data_addr() + self.data_len();
        start >= self.code_len() && (end <= self.data_addr() || start >= data_end)
    }

    pub fn code_len(&self) -> usize {
        self.code_len as usize
    }

    pub fn data_addr(&self) -> usize {
        self.data_addr as usize
    }

    pub fn data_len(&self) -> usize {
        self.data_len as usize
    }
}
