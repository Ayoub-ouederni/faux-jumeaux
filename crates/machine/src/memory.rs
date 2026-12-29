//! Everything a run needs, with sizes fixed at compile time.

use crate::decode::Cell;
use crate::{Image, MAX_CODE, MAX_OUTPUT, PAGE_SHIFT, PAGE_SIZE, RAM_PAGES, RAM_SIZE};

pub(crate) const CELLS: usize = MAX_CODE / 4 + 1;

/// The memory of one simulated computer, its decoded code and its output.
///
/// It is large (about 2.4 MiB) and must never travel on the stack. A fresh one is all zeroes, so
/// it can live in a `static`, where a Soroban contract gets it for free, or come from
/// `alloc_zeroed`.
///
/// Every page written by the program is recorded. That is what lets a run be saved between two
/// transactions, and what lets a search reuse the same memory thousands of times per second.
#[repr(C, align(16))]
pub struct Memory {
    pub(crate) ram: [u8; RAM_SIZE],
    pub(crate) cells: [Cell; CELLS],
    /// One byte per page: 1 if the program has written to it.
    pub(crate) touched: [u8; RAM_PAGES],
    pub(crate) output: [u8; MAX_OUTPUT],
}

impl Memory {
    pub const EMPTY: Memory = Memory {
        ram: [0; RAM_SIZE],
        cells: [Cell::EMPTY; CELLS],
        touched: [0; RAM_PAGES],
        output: [0; MAX_OUTPUT],
    };

    /// Where the code of `image` must be copied before a run.
    pub fn code_mut(&mut self, image: &Image) -> &mut [u8] {
        &mut self.ram[..image.code_len()]
    }

    /// Where the data of `image` must be copied before a run.
    pub fn data_mut(&mut self, image: &Image) -> &mut [u8] {
        &mut self.ram[image.data_addr()..][..image.data_len()]
    }

    /// Copies a whole program in. `body` is the file without its header.
    pub fn load(&mut self, image: &Image, body: &[u8]) {
        let (code, data) = body.split_at(image.code_len());
        self.code_mut(image).copy_from_slice(code);
        self.data_mut(image).copy_from_slice(data);
    }

    /// Prepares another run of the *same* program: undoes every write of the previous run and keeps
    /// the decoded code.
    pub fn rewind(&mut self, image: &Image, body: &[u8]) {
        for page in 0..RAM_PAGES {
            if self.touched[page] != 0 {
                self.touched[page] = 0;
                self.page_mut(page).fill(0);
            }
        }
        // A page can hold the end of the code and the start of the stack.
        self.load(image, body);
    }

    /// Forgets the program and everything it wrote.
    pub fn clear(&mut self) {
        self.ram.fill(0);
        self.cells.fill(Cell::EMPTY);
        self.touched.fill(0);
    }

    /// Has the program written to this page since the last load, rewind or [`Memory::forget`]?
    pub fn is_touched(&self, page: usize) -> bool {
        self.touched[page] != 0
    }

    /// Starts recording writes afresh, without changing the memory.
    pub fn forget_touched(&mut self) {
        self.touched.fill(0);
    }

    pub fn page(&self, page: usize) -> &[u8] {
        &self.ram[page << PAGE_SHIFT..][..PAGE_SIZE]
    }

    pub fn page_mut(&mut self, page: usize) -> &mut [u8] {
        &mut self.ram[page << PAGE_SHIFT..][..PAGE_SIZE]
    }

    pub fn output(&self, len: usize) -> &[u8] {
        &self.output[..len]
    }

    pub fn output_mut(&mut self) -> &mut [u8] {
        &mut self.output
    }
}
