//! Everything a run needs, with sizes fixed at compile time.

use crate::decode::{op, Cell};
use crate::{Image, MAX_CODE, MAX_OUTPUT, PAGE_SHIFT, PAGE_SIZE, RAM_PAGES, RAM_SIZE};

pub(crate) const CELLS: usize = MAX_CODE / 4 + 1;

/// The memory of one simulated computer, its decoded code and its output.
///
/// It is large (more than 16 MiB) and must never travel on the stack. A fresh one is all zeroes, so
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
    /// One byte per page: 1 if the slice that runs has read it or written to it.
    pub(crate) visited: [u8; RAM_PAGES],
    pub(crate) output: [u8; MAX_OUTPUT],
}

impl Memory {
    pub const EMPTY: Memory = Memory {
        ram: [0; RAM_SIZE],
        cells: [Cell::EMPTY; CELLS],
        touched: [0; RAM_PAGES],
        visited: [0; RAM_PAGES],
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
        self.blank_touched();
        // A page can hold the end of the code and the start of the stack.
        self.load(image, body);
    }

    /// Makes room for another program after a run of this one. Costs much less than [`Memory::clear`], but
    /// leaves what was brought in with [`Memory::page_mut`].
    pub fn unload(&mut self, image: &Image) {
        self.blank_touched();
        self.code_mut(image).fill(0);
        self.data_mut(image).fill(0);
        self.cells[..=image.code_len() / 4].fill(Cell::EMPTY);
    }

    /// Undoes every write of a program, but does not bring back what was loaded.
    fn blank_touched(&mut self) {
        let mut from = 0;
        while let Some(page) = next_set(&self.touched, from) {
            self.touched[page] = 0;
            self.page_mut(page).fill(0);
            from = page + 1;
        }
    }

    /// The pages [`Memory::is_touched`] is true of, in order.
    pub fn touched_pages(&self) -> impl Iterator<Item = usize> + '_ {
        set_pages(&self.touched)
    }

    /// The pages [`Memory::is_visited`] is true of, in order.
    pub fn visited_pages(&self) -> impl Iterator<Item = usize> + '_ {
        set_pages(&self.visited)
    }

    /// How many pages [`Memory::is_touched`] is true of.
    pub fn pages_touched(&self) -> u32 {
        (0..RAM_PAGES / 8).map(|at| group(&self.touched, at).count_ones()).sum()
    }

    /// Instructions of the program that ran at least once since it was loaded, however many runs that took. A
    /// search uses this to see that an input went where no other had been.
    pub fn instructions_reached(&self, image: &Image) -> u32 {
        self.cells[..image.code_len() / 4].iter().map(|cell| (cell.op != op::EMPTY) as u32).sum()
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

    /// Did the last slice read this page, or write to it? Always true of pages that only hold code.
    pub fn is_visited(&self, page: usize) -> bool {
        self.visited[page] != 0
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

/// Eight pages.
fn group(flags: &[u8; RAM_PAGES], group: usize) -> u64 {
    u64::from_le_bytes(flags.as_chunks().0[group])
}

/// The first page from `from` on whose flag is not zero. Looks at eight pages at once: few programs write to
/// most of their memory.
#[inline(never)]
fn next_set(flags: &[u8; RAM_PAGES], from: usize) -> Option<usize> {
    let mut at = from / 8;
    if at >= RAM_PAGES / 8 {
        return None;
    }
    let mut word = group(flags, at) >> (from % 8 * 8) << (from % 8 * 8);
    while word == 0 {
        at += 1;
        if at >= RAM_PAGES / 8 {
            return None;
        }
        word = group(flags, at);
    }
    Some(at * 8 + word.trailing_zeros() as usize / 8)
}

fn set_pages(flags: &[u8; RAM_PAGES]) -> impl Iterator<Item = usize> + '_ {
    let mut from = 0;
    core::iter::from_fn(move || {
        let page = next_set(flags, from)?;
        from = page + 1;
        Some(page)
    })
}
