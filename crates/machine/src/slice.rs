//! Long runs, cut into slices that a contract can replay one at a time.
//!
//! A run of a billion steps does not fit in a transaction, nor in a thousand. But two people who
//! disagree about it disagree, first, about one slice of it. So whoever claims something about a long
//! run writes down one fingerprint of the whole machine after each slice. Anybody can run the programs
//! at home, compare, and point at the first fingerprint that is wrong. The contract then replays that
//! slice alone, from memory pages shown to it, and sees who lied.
//!
//! # Where the cuts are
//!
//! Always at the same places: [`Machine::run_slice`] ends a slice at the first jump after
//! [`SLICE_STEPS`] steps, or just before the instruction that would visit one page more than
//! [`SLICE_PAGES`]. Nobody chooses them, so nobody can prepare a slice too heavy to be replayed.
//!
//! # Fingerprints
//!
//! A SHA-256 whose first byte says what is inside, so that no two kinds can be confused:
//!
//! | First byte | Contents |
//! |---|---|
//! | 0, 1 | a page of memory that the program has never written to (0), or has (1) |
//! | 2 | two fingerprints: a node of the tree over all pages, of fixed depth [`DEPTH`] |
//! | 3 | a block of 1 KB of output, after the fingerprint of the blocks before it |
//! | 4 | the end of the output, which does not fill a block yet |
//! | 5 | everything: a [`Checkpoint`], the end of the output, the root of the tree |
//!
//! Pages that only hold code cannot change. They count as blank in the tree, and are never shown.

use crate::{
    rewrite_allowance, rule_on_original, rule_on_rewrite, uses_too_much_memory, Image, Machine, Memory,
    State, Stop, Verdict, MAX_CODE, MAX_OUTPUT, PAGE_SIZE, RAM_PAGES,
};

/// A slice ends at the first jump after this many steps.
pub const SLICE_STEPS: u32 = 600_000;
/// Pages of memory one slice can read or write, those that only hold code left out.
pub const SLICE_PAGES: usize = 96;
/// What an `ecall` counts for, on top of its own step, towards the end of a slice: it is much dearer to
/// replay than an ordinary instruction.
pub const CALL_STEPS: i32 = 19;
/// Levels of the tree above the pages.
pub const DEPTH: usize = RAM_PAGES.trailing_zeros() as usize;
/// Most fingerprints that go with the pages of one slice.
pub const MAX_SIBLINGS: usize = SLICE_PAGES * DEPTH;

pub type Hash = [u8; 32];

/// Computes SHA-256: the network does it for the contract, a library everywhere else.
pub trait Sha256 {
    fn sha256(&self, bytes: &[u8]) -> Hash;
}

fn hash_page(sha: &impl Sha256, written: bool, page: &[u8]) -> Hash {
    let mut bytes = [0; 1 + PAGE_SIZE];
    bytes[0] = written as u8;
    bytes[1..].copy_from_slice(page);
    sha.sha256(&bytes)
}

fn hash_node(sha: &impl Sha256, left: &Hash, right: &Hash) -> Hash {
    let mut bytes = [2; 65];
    bytes[1..33].copy_from_slice(left);
    bytes[33..].copy_from_slice(right);
    sha.sha256(&bytes)
}

fn hash_output_block(sha: &impl Sha256, before: &Hash, block: &[u8]) -> Hash {
    let mut bytes = [3; 33 + PAGE_SIZE];
    bytes[1..33].copy_from_slice(before);
    bytes[33..].copy_from_slice(block);
    sha.sha256(&bytes)
}

fn hash_output_end(sha: &impl Sha256, end: &[u8]) -> Hash {
    let mut bytes = [4; 1 + PAGE_SIZE];
    bytes[1..=end.len()].copy_from_slice(end);
    sha.sha256(&bytes[..=end.len()])
}

/// The machine between two slices: everything but its memory and the end of its output.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Checkpoint {
    pub state: State,
    /// [`Stop::Paused`] while the program runs.
    pub stop: Stop,
    /// Pages the program has written to so far.
    pub written: u32,
    /// Fingerprint of the whole blocks of 1 KB of the output.
    pub output: Hash,
}

const WORDS: usize = 31 + 6;
/// Length of a [`Checkpoint`] in bytes.
pub const CHECKPOINT_LEN: usize = 4 * WORDS + 32;

impl Checkpoint {
    /// Where every run of a program starts.
    pub fn start(image: &Image) -> Self {
        let mut registers = [0; 32];
        registers[2] = image.data_addr() as u32;
        let state = State { registers, pc: 0, steps: 0, input_pos: 0, output_len: 0 };
        Checkpoint { state, stop: Stop::Paused, written: 0, output: [0; 32] }
    }

    pub fn to_bytes(&self) -> [u8; CHECKPOINT_LEN] {
        let State { registers, pc, steps, input_pos, output_len } = &self.state;
        let rest = [*pc, *steps, *input_pos, *output_len, self.written, self.stop as u32];
        let mut bytes = [0; CHECKPOINT_LEN];
        for (bytes, word) in bytes.chunks_exact_mut(4).zip(registers[1..].iter().chain(&rest)) {
            bytes.copy_from_slice(&word.to_le_bytes());
        }
        bytes[4 * WORDS..].copy_from_slice(&self.output);
        bytes
    }

    pub fn from_bytes(bytes: &[u8; CHECKPOINT_LEN]) -> Option<Self> {
        let word = |i: usize| {
            u32::from_le_bytes([bytes[4 * i], bytes[4 * i + 1], bytes[4 * i + 2], bytes[4 * i + 3]])
        };
        let mut registers = [0; 32];
        for (i, register) in registers[1..].iter_mut().enumerate() {
            *register = word(i);
        }
        let mut output = [0; 32];
        output.copy_from_slice(&bytes[4 * WORDS..]);
        Some(Checkpoint {
            state: State {
                registers,
                pc: word(31),
                steps: word(32),
                input_pos: word(33),
                output_len: word(34),
            },
            written: word(35),
            stop: Stop::from_number(word(36))?,
            output,
        })
    }

    /// Bytes of output after the last whole block.
    pub fn output_end(&self) -> usize {
        self.state.output_len as usize % PAGE_SIZE
    }

    /// The fingerprint of everything. `end` is the one of the end of the output, `memory` the root of
    /// the tree.
    pub fn hash(&self, sha: &impl Sha256, end: &Hash, memory: &Hash) -> Hash {
        let mut bytes = [5; 1 + ENDING_LEN];
        bytes[1..=CHECKPOINT_LEN].copy_from_slice(&self.to_bytes());
        bytes[1 + CHECKPOINT_LEN..][..32].copy_from_slice(end);
        bytes[1 + CHECKPOINT_LEN + 32..].copy_from_slice(memory);
        sha.sha256(&bytes)
    }

    /// Moves to the state the machine is in after a slice. Returns the fingerprint of the end of the
    /// output.
    fn advance(&mut self, sha: &impl Sha256, state: State, stop: Stop, new_pages: u32, output: &[u8]) -> Hash {
        let from = self.state.output_len as usize / PAGE_SIZE * PAGE_SIZE;
        let blocks = output[from..].chunks_exact(PAGE_SIZE);
        let end = hash_output_end(sha, blocks.remainder());
        self.output = blocks.fold(self.output, |before, block| hash_output_block(sha, &before, block));
        self.state = state;
        self.stop = stop;
        self.written += new_pages;
        end
    }
}

/// A run at the end of its last slice, in a form that can be checked against its fingerprint: a
/// [`Checkpoint`], the fingerprint of the end of the output, and the root of the tree.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Ending {
    pub checkpoint: Checkpoint,
    pub output_end: Hash,
    pub memory: Hash,
}

/// Length of an [`Ending`] in bytes.
pub const ENDING_LEN: usize = CHECKPOINT_LEN + 64;

impl Ending {
    /// All zeroes, which is the end of nothing.
    const NOTHING: Ending = Ending {
        checkpoint: Checkpoint {
            state: State { registers: [0; 32], pc: 0, steps: 0, input_pos: 0, output_len: 0 },
            stop: Stop::Exit,
            written: 0,
            output: [0; 32],
        },
        output_end: [0; 32],
        memory: [0; 32],
    };

    pub fn to_bytes(&self) -> [u8; ENDING_LEN] {
        let mut bytes = [0; ENDING_LEN];
        bytes[..CHECKPOINT_LEN].copy_from_slice(&self.checkpoint.to_bytes());
        bytes[CHECKPOINT_LEN..][..32].copy_from_slice(&self.output_end);
        bytes[CHECKPOINT_LEN + 32..].copy_from_slice(&self.memory);
        bytes
    }

    pub fn from_bytes(bytes: &[u8; ENDING_LEN]) -> Option<Self> {
        let (checkpoint, rest) = bytes.split_first_chunk::<CHECKPOINT_LEN>()?;
        let (output_end, memory) = rest.split_first_chunk::<32>()?;
        Some(Ending {
            checkpoint: Checkpoint::from_bytes(checkpoint)?,
            output_end: *output_end,
            memory: *memory.first_chunk()?,
        })
    }

    pub fn hash(&self, sha: &impl Sha256) -> Hash {
        self.checkpoint.hash(sha, &self.output_end, &self.memory)
    }

    /// One fingerprint for the whole output.
    pub fn output(&self, sha: &impl Sha256) -> Hash {
        hash_node(sha, &self.checkpoint.output, &self.output_end)
    }
}

/// Steps after which a rewrite is too slow in a long claim. A duel in one go may stop it a little earlier: it
/// looks at every jump, and there is one in any stretch as long as the code.
pub fn longest_rewrite(original_steps: u32) -> u32 {
    rewrite_allowance(original_steps).saturating_add(MAX_CODE as u32 / 4)
}

/// What two finished runs mean, by the rules of [`crate::duel`]. `None` if a run is not finished: the
/// list of fingerprints stops too early.
pub fn rule_on_endings(
    original: &Ending,
    rewrite: &Ending,
    max_steps: u32,
    memory_factor: u32,
) -> Option<Verdict> {
    let (a, b) = (&original.checkpoint, &rewrite.checkpoint);
    if a.state.steps > max_steps {
        return Some(Verdict::OriginalTooLong);
    }
    if a.stop == Stop::Paused {
        return None;
    }
    if let Err(no_verdict) = rule_on_original(a.stop) {
        return Some(no_verdict);
    }
    if b.state.steps > longest_rewrite(a.state.steps) {
        return Some(Verdict::RewriteTooSlow);
    }
    if b.stop == Stop::Paused {
        return None;
    }
    let same = a.state.exit_code() == b.state.exit_code()
        && a.state.output_len == b.state.output_len
        && a.output == b.output
        && original.output_end == rewrite.output_end;
    let too_hungry = uses_too_much_memory(memory_factor, a.written, b.stop, b.written);
    Some(rule_on_rewrite(b.stop, same, too_hungry))
}

/// The root of the tree of a program that has not started.
pub fn starting_root(sha: &impl Sha256, image: &Image, memory: &Memory) -> Hash {
    // Only the page the code shares with the stack, and those of the data, are not blank.
    let mut blank = hash_page(sha, false, &[0; PAGE_SIZE]);
    let first = image.code_len() / PAGE_SIZE;
    let data = image.data_addr() / PAGE_SIZE..(image.data_addr() + image.data_len()).div_ceil(PAGE_SIZE);
    // At most the data of a program file, unaligned, and the shared page.
    let mut nodes = [([0; 32], 0u16); MAX_STARTING_PAGES];
    let mut count = 0;
    for page in (first..first + 1).chain(data) {
        nodes[count] = (hash_page(sha, false, memory.page(page)), page as u16);
        count += 1;
    }
    for _ in 0..DEPTH {
        let (mut from, mut to) = (0, 0);
        while from < count {
            let (hash, at) = nodes[from];
            let has_twin = at & 1 == 0 && from + 1 < count && nodes[from + 1].1 == at + 1;
            let parent = match at & 1 {
                0 if has_twin => hash_node(sha, &hash, &nodes[from + 1].0),
                0 => hash_node(sha, &hash, &blank),
                _ => hash_node(sha, &blank, &hash),
            };
            nodes[to] = (parent, at >> 1);
            from += 1 + has_twin as usize;
            to += 1;
        }
        count = to;
        blank = hash_node(sha, &blank, &blank);
    }
    nodes[0].0
}

const MAX_STARTING_PAGES: usize = crate::MAX_PROGRAM / PAGE_SIZE + 3;

/// The fingerprint of a program that has not started.
pub fn starting_hash(sha: &impl Sha256, image: &Image, memory: &Memory) -> Hash {
    let memory = starting_root(sha, image, memory);
    Checkpoint::start(image).hash(sha, &hash_output_end(sha, &[]), &memory)
}

/// A page in a proof: its number, and two facts about it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Shown(u16);

impl Shown {
    const WRITTEN: u16 = 1 << 14;
    const BLANK: u16 = 1 << 15;

    pub fn new(page: usize, written: bool, blank: bool) -> Self {
        Shown(page as u16 | written as u16 * Self::WRITTEN | blank as u16 * Self::BLANK)
    }

    pub fn from_bytes(bytes: [u8; 2]) -> Self {
        Shown(u16::from_le_bytes(bytes))
    }

    pub fn to_bytes(self) -> [u8; 2] {
        self.0.to_le_bytes()
    }

    pub fn page(self) -> usize {
        (self.0 & (Self::WRITTEN - 1)) as usize
    }

    /// Had the program written to it before this slice?
    pub fn written(self) -> bool {
        self.0 & Self::WRITTEN != 0
    }

    /// All zeroes: its contents are left out of the proof.
    pub fn blank(self) -> bool {
        self.0 & Self::BLANK != 0
    }
}

/// Why a slice cannot be judged from what was shown. This says nothing about the fingerprints.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BadProof {
    /// The proof is not made as it should.
    Malformed,
    /// What was shown does not have the fingerprint the slice starts from.
    WrongStart,
    /// The slice visits a page that was not shown.
    PageMissing,
}

/// What is shown to replay one slice, besides the contents of the pages.
#[derive(Clone, Copy)]
pub struct Proof<'p> {
    /// The machine at the start of the slice.
    pub from: &'p Checkpoint,
    /// Every page the slice visits, or any single one if it visits none, in increasing order.
    pub shown: &'p [Shown],
    /// The other nodes needed to reach the root, level after level, from the pages up.
    pub siblings: &'p [u8],
}

/// Replays one slice, and returns the fingerprint it really ends with.
///
/// `memory` holds the code of the program and nothing else, except the contents of the pages shown, and
/// the end of the output at its place. `starts_from` is the fingerprint the slice before ended with.
pub fn replay(
    sha: &impl Sha256,
    memory: &mut Memory,
    image: &Image,
    input: &[u8],
    Proof { from, shown, siblings }: Proof,
    starts_from: &Hash,
) -> Result<Hash, BadProof> {
    let first_page = image.code_len() / PAGE_SIZE;
    let ordered = shown.windows(2).all(|two| two[0].page() < two[1].page());
    let valid = |page: &Shown| (first_page..RAM_PAGES).contains(&page.page());
    let output_fits = from.state.output_len as usize <= MAX_OUTPUT;
    if shown.is_empty() || shown.len() > SLICE_PAGES || !ordered || !shown.iter().all(valid) || !output_fits {
        return Err(BadProof::Malformed);
    }

    let blank = [false, true].map(|written| hash_page(sha, written, &[0; PAGE_SIZE]));
    let mut climb = Climb { nodes: [Node::EMPTY; SLICE_PAGES], count: shown.len() };
    for (node, page) in climb.nodes.iter_mut().zip(shown) {
        let hash = if page.blank() {
            blank[page.written() as usize]
        } else {
            hash_page(sha, page.written(), memory.page(page.page()))
        };
        *node = Node { at: page.page() as u16, before: hash, after: hash, changed: false };
    }
    let end_from = from.state.output_len as usize;
    let end = hash_output_end(sha, &memory.output(end_from)[end_from - from.output_end()..]);

    let mut to = *from;
    let mut end_after = end;
    // A program that has stopped stays as it is.
    if from.stop == Stop::Paused {
        let mut machine =
            Machine::resume(memory, image, input, &from.state).ok_or(BadProof::Malformed)?;
        let stop = machine.run_slice();
        let state = machine.state();
        let mut pages = shown.iter().map(|shown| shown.page());
        for visited in memory.visited_pages().filter(|page| *page >= first_page) {
            if !pages.any(|page| page == visited) {
                return Err(BadProof::PageMissing);
            }
        }
        let mut new_pages = 0;
        for (node, page) in climb.nodes.iter_mut().zip(shown) {
            if memory.is_touched(page.page()) {
                node.after = hash_page(sha, true, memory.page(page.page()));
                node.changed = true;
                new_pages += !page.written() as u32;
            }
        }
        let output = memory.output(state.output_len as usize);
        end_after = to.advance(sha, state, stop, new_pages, output);
    }

    let (before, after) = climb.to_the_root(sha, siblings).ok_or(BadProof::Malformed)?;
    if from.hash(sha, &end, &before) != *starts_from {
        return Err(BadProof::WrongStart);
    }
    Ok(to.hash(sha, &end_after, &after))
}

/// A node of the tree, before and after the slice.
#[derive(Clone, Copy)]
struct Node {
    at: u16,
    changed: bool,
    before: Hash,
    after: Hash,
}

impl Node {
    const EMPTY: Node = Node { at: 0, changed: false, before: [0; 32], after: [0; 32] };
}

struct Climb {
    nodes: [Node; SLICE_PAGES],
    count: usize,
}

impl Climb {
    /// Works out the root before and after, going up both trees at once: they have the same siblings.
    fn to_the_root(mut self, sha: &impl Sha256, siblings: &[u8]) -> Option<(Hash, Hash)> {
        let mut siblings = siblings.chunks(32);
        for _ in 0..DEPTH {
            let (mut from, mut to) = (0, 0);
            while from < self.count {
                let node = self.nodes[from];
                let is_left = node.at & 1 == 0;
                let twin = self.nodes[..self.count].get(from + 1).copied();
                let (left, right) = match twin.filter(|twin| is_left && twin.at == node.at + 1) {
                    Some(twin) => (node, twin),
                    None => {
                        let hash: Hash = siblings.next()?.try_into().ok()?;
                        let sibling = Node { at: node.at ^ 1, changed: false, before: hash, after: hash };
                        if is_left { (node, sibling) } else { (sibling, node) }
                    }
                };
                from += if twin.is_some_and(|twin| is_left && twin.at == node.at + 1) { 2 } else { 1 };
                let before = hash_node(sha, &left.before, &right.before);
                let changed = left.changed || right.changed;
                let after = if changed { hash_node(sha, &left.after, &right.after) } else { before };
                self.nodes[to] = Node { at: node.at >> 1, changed, before, after };
                to += 1;
            }
            self.count = to;
        }
        siblings.next().is_none().then_some((self.nodes[0].before, self.nodes[0].after))
    }
}

/// Runs a program slice by slice, and works out the fingerprints. This is what is done at home, by who
/// claims and by who checks; the contract only knows [`replay`].
///
/// It is large, and all zeroes is a valid value: keep it in a `static`, or in `alloc_zeroed` memory.
pub struct Tracer {
    pub memory: Memory,
    /// The tree: the root is number 1, the children of `n` are `2n` and `2n + 1`.
    nodes: [Hash; 2 * RAM_PAGES],
    /// One byte per page: 1 if the program has ever written to it.
    written: [u8; RAM_PAGES],
    started: bool,
    at: Ending,
}

/// Memory as it was before a slice. Only needed to prove one.
pub struct Before {
    ram: [u8; crate::RAM_SIZE],
    written: [u8; RAM_PAGES],
}

impl Before {
    pub const EMPTY: Before = Before { ram: [0; crate::RAM_SIZE], written: [0; RAM_PAGES] };
}

impl Tracer {
    pub const EMPTY: Tracer = Tracer {
        memory: Memory::EMPTY,
        nodes: [[0; 32]; 2 * RAM_PAGES],
        written: [0; RAM_PAGES],
        started: false,
        at: Ending::NOTHING,
    };

    /// Loads a program. `body` is the file without its header. Returns the fingerprint it starts from.
    pub fn begin(&mut self, sha: &impl Sha256, image: &Image, body: &[u8]) -> Hash {
        self.memory.clear();
        self.memory.load(image, body);
        self.written.fill(0);
        let mut blank = hash_page(sha, false, &[0; PAGE_SIZE]);
        for level in (0..=DEPTH).rev() {
            self.nodes[1 << level..2 << level].fill(blank);
            blank = hash_node(sha, &blank, &blank);
        }
        for page in image.code_len() / PAGE_SIZE..RAM_PAGES {
            if !image.is_blank(page) {
                self.update(sha, page);
            }
        }
        let ending = Ending {
            checkpoint: Checkpoint::start(image),
            output_end: hash_output_end(sha, &[]),
            memory: self.nodes[1],
        };
        (self.started, self.at) = (true, ending);
        ending.hash(sha)
    }

    /// Brings the tree up to date for one page.
    fn update(&mut self, sha: &impl Sha256, page: usize) {
        let mut at = RAM_PAGES + page;
        self.nodes[at] = hash_page(sha, self.written[page] != 0, self.memory.page(page));
        while at > 1 {
            at >>= 1;
            self.nodes[at] = hash_node(sha, &self.nodes[2 * at], &self.nodes[2 * at + 1]);
        }
    }

    /// Where the run is now.
    ///
    /// # Panics
    /// If no program was loaded.
    pub fn ending(&self) -> Ending {
        assert!(self.started, "begin() comes first");
        self.at
    }

    /// Runs one slice and returns the fingerprint it ends with.
    pub fn slice(&mut self, sha: &impl Sha256, image: &Image, input: &[u8]) -> Hash {
        let mut ending = self.ending();
        if ending.checkpoint.stop == Stop::Paused {
            self.memory.forget_touched();
            let mut machine = Machine::resume(&mut self.memory, image, input, &ending.checkpoint.state)
                .expect("a state the machine was in");
            let stop = machine.run_slice();
            let state = machine.state();
            let mut new_pages = 0;
            for page in image.code_len() / PAGE_SIZE..RAM_PAGES {
                if self.memory.is_touched(page) {
                    new_pages += (self.written[page] == 0) as u32;
                    self.written[page] = 1;
                    self.update(sha, page);
                }
            }
            let output = self.memory.output(state.output_len as usize);
            ending.output_end = ending.checkpoint.advance(sha, state, stop, new_pages, output);
            ending.memory = self.nodes[1];
            self.at = ending;
        }
        ending.hash(sha)
    }

    /// Runs one slice and writes down what the contract needs to replay it. Returns the length.
    ///
    /// ```text
    /// Checkpoint | end of the output | pages: u16 | Shown for each | contents, blank ones left out | siblings
    /// ```
    pub fn prove(
        &mut self,
        sha: &impl Sha256,
        image: &Image,
        input: &[u8],
        before: &mut Before,
        proof: &mut [u8; MAX_PROOF],
    ) -> usize {
        let Checkpoint { stop, .. } = self.ending().checkpoint;
        before.ram.copy_from_slice(&self.memory.ram);
        before.written = self.written;
        let mut writer = Writer { proof, length: 0 };
        let from = self.ending().checkpoint;
        writer.put(&from.to_bytes());
        let output_len = from.state.output_len as usize;
        writer.put(&self.memory.output(output_len)[output_len - from.output_end()..]);

        self.slice(sha, image, input);

        let mut pages = [0u16; SLICE_PAGES];
        let mut count = 0;
        if stop == Stop::Paused {
            for page in image.code_len() / PAGE_SIZE..RAM_PAGES {
                if self.memory.is_visited(page) {
                    pages[count] = page as u16;
                    count += 1;
                }
            }
        }
        if count == 0 {
            // One path to the root is always needed.
            pages[0] = RAM_PAGES as u16 - 1;
            count = 1;
        }
        writer.put(&(count as u16).to_le_bytes());
        let contents = |page: u16| &before.ram[page as usize * PAGE_SIZE..][..PAGE_SIZE];
        let is_blank = |page: u16| contents(page).iter().all(|byte| *byte == 0);
        for &page in &pages[..count] {
            let shown = Shown::new(page as usize, before.written[page as usize] != 0, is_blank(page));
            writer.put(&shown.to_bytes());
        }
        for &page in pages[..count].iter().filter(|page| !is_blank(**page)) {
            writer.put(contents(page));
        }
        // The slice has not changed any of these: every page it wrote to is shown.
        for level in (0..DEPTH).rev() {
            let (mut from, mut to) = (0, 0);
            while from < count {
                let page = pages[from];
                let has_twin = page & 1 == 0 && from + 1 < count && pages[from + 1] == page + 1;
                if !has_twin {
                    writer.put(&self.nodes[(2 << level) + (page ^ 1) as usize]);
                }
                pages[to] = page >> 1;
                from += 1 + has_twin as usize;
                to += 1;
            }
            count = to;
        }
        writer.length
    }
}

/// Longest proof of one slice.
pub const MAX_PROOF: usize =
    CHECKPOINT_LEN + PAGE_SIZE + 2 + SLICE_PAGES * (2 + PAGE_SIZE) + 32 * MAX_SIBLINGS;

struct Writer<'p> {
    proof: &'p mut [u8; MAX_PROOF],
    length: usize,
}

impl Writer<'_> {
    fn put(&mut self, bytes: &[u8]) {
        self.proof[self.length..][..bytes.len()].copy_from_slice(bytes);
        self.length += bytes.len();
    }
}

// Two bits of a `Shown` are taken.
const _: () = assert!(RAM_PAGES.is_power_of_two() && RAM_PAGES <= 1 << 14);
