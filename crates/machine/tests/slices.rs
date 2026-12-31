//! Long runs cut into slices: the same run, the same fingerprints for everybody, and a proof for any slice.

mod common;

use common::{image_file, open_image, rounds, words, zeroed_memory, Random};
use faux_jumeaux_machine::slice::{
    replay, starting_hash, BadProof, Before, Checkpoint, Hash, Proof, Sha256, Shown, Tracer,
    CHECKPOINT_LEN, MAX_PROOF, SLICE_PAGES, SLICE_STEPS,
};
use faux_jumeaux_machine::{Image, Machine, Memory, Stop, MAX_CODE, PAGE_SIZE};
use sha2::Digest;

struct Sha;
impl Sha256 for Sha {
    fn sha256(&self, bytes: &[u8]) -> Hash {
        sha2::Sha256::digest(bytes).into()
    }
}

fn blank<T>() -> Box<T> {
    // SAFETY: only used for types made of integers, and for `Tracer`, whose documentation allows it.
    unsafe { Box::<T>::new_zeroed().assume_init() }
}

struct Run<'a> {
    image: Image,
    body: &'a [u8],
    input: &'a [u8],
    /// The fingerprint of the start, then one per slice.
    list: Vec<Hash>,
    proofs: Vec<Vec<u8>>,
}

/// Runs a program to its end, or for `most` slices, and proves every slice.
fn trace<'a>(file: &'a [u8], input: &'a [u8], most: usize) -> (Run<'a>, Box<Tracer>) {
    let (image, body) = open_image(file);
    let (mut tracer, mut before, mut proof) = (blank::<Tracer>(), blank::<Before>(), Box::new([0; MAX_PROOF]));
    let mut run = Run { image, body, input, list: vec![tracer.begin(&Sha, &image, body)], proofs: vec![] };
    while tracer.ending().checkpoint.stop == Stop::Paused && run.proofs.len() < most {
        let length = tracer.prove(&Sha, &image, input, &mut before, &mut proof);
        run.proofs.push(proof[..length].to_vec());
        run.list.push(tracer.ending().hash(&Sha));
    }
    (run, tracer)
}

/// The parts of a proof, as the contract takes it apart.
#[derive(Clone)]
struct Parts {
    from: Checkpoint,
    end: Vec<u8>,
    shown: Vec<Shown>,
    contents: Vec<u8>,
    siblings: Vec<u8>,
}

impl Parts {
    fn of(proof: &[u8]) -> Self {
        let (from, rest) = proof.split_first_chunk::<CHECKPOINT_LEN>().unwrap();
        let from = Checkpoint::from_bytes(from).unwrap();
        let (end, rest) = rest.split_at(from.output_end());
        let (count, rest) = rest.split_first_chunk::<2>().unwrap();
        let (shown, rest) = rest.split_at(2 * u16::from_le_bytes(*count) as usize);
        let shown: Vec<_> = shown.chunks(2).map(|two| Shown::from_bytes(two.try_into().unwrap())).collect();
        let (contents, siblings) = rest.split_at(shown.iter().filter(|page| !page.blank()).count() * PAGE_SIZE);
        Parts { from, end: end.to_vec(), shown, contents: contents.to_vec(), siblings: siblings.to_vec() }
    }

    /// Replays the slice in a memory that only knows the code and what is shown.
    fn replay(&self, run: &Run, starts_from: &Hash) -> Result<Hash, BadProof> {
        let mut memory: Box<Memory> = zeroed_memory();
        memory.code_mut(&run.image).copy_from_slice(&run.body[..run.image.code_len()]);
        let filled = self.shown.iter().filter(|page| !page.blank());
        for (page, contents) in filled.zip(self.contents.chunks(PAGE_SIZE)) {
            memory.page_mut(page.page()).copy_from_slice(contents);
        }
        let output_len = self.from.state.output_len as usize;
        if let Some(space) = memory.output_mut().get_mut(output_len - self.end.len()..output_len) {
            space.copy_from_slice(&self.end);
        }
        let proof = Proof { from: &self.from, shown: &self.shown, siblings: &self.siblings };
        replay(&Sha, &mut memory, &run.image, run.input, proof, starts_from)
    }
}

/// Runs the program in one go and compares; then replays every slice from its proof alone.
fn check(file: &[u8], input: &[u8]) -> usize {
    let (run, tracer) = trace(file, input, usize::MAX);
    let ending = tracer.ending();

    let mut memory = zeroed_memory();
    memory.load(&run.image, run.body);
    assert_eq!(run.list[0], starting_hash(&Sha, &run.image, &memory));
    let mut whole = Machine::start(&mut memory, &run.image, input);
    let mut stop = Stop::Paused;
    while stop == Stop::Paused {
        stop = whole.run(1 << 30);
    }
    assert_eq!((whole.state(), stop), (ending.checkpoint.state, ending.checkpoint.stop));
    let output_len = whole.output_len();
    assert_eq!(memory.output(output_len), tracer.memory.output(output_len));
    let pages = 0..faux_jumeaux_machine::RAM_PAGES;
    assert!(pages.clone().all(|page| memory.page(page) == tracer.memory.page(page)));
    assert_eq!(ending.checkpoint.written as usize, pages.filter(|&page| memory.is_touched(page)).count());

    for (i, proof) in run.proofs.iter().enumerate() {
        assert_eq!(Parts::of(proof).replay(&run, &run.list[i]), Ok(run.list[i + 1]), "slice {i}");
    }
    run.proofs.len()
}

fn built(name: &str) -> Vec<u8> {
    std::fs::read(format!("{}/../../programs/built/{name}.fj", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

fn input(name: &str) -> Vec<u8> {
    std::fs::read(format!("{}/../../tests/inputs/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

#[test]
fn real_programs_can_be_replayed_slice_by_slice() {
    for program in ["gif-original", "gif-published"] {
        assert!(check(&built(program), &input("porsche.gif")) > 3);
        assert_eq!(check(&built(program), &input("treescap.gif")), 1);
    }
    let numbers = format!("[{}]", vec!["12.5"; 9_000].join(","));
    assert!(check(&built("json-original"), numbers.as_bytes()) > 3);
}

/// `lui` then `addi`.
fn set(code: &mut Vec<u32>, register: u32, value: u32) {
    code.push((value.wrapping_add(0x800) & 0xffff_f000) | register << 7 | 0x37);
    code.push((value & 0xfff) << 20 | register << 15 | register << 7 | 0x13);
}

const EXIT: [u32; 2] = [0x13 | 17 << 7, 0x73];

/// Straight-line programs that jump from page to page: loads, stores and calls, aligned or not.
fn wanderer(random: &mut Random) -> Vec<u8> {
    let mut code = vec![];
    for _ in 0..1 + random.below(900) {
        let near = *random.pick(&[0x4000, 0x8000, 0x4_0000, 0xc0_0000, 0xff_f000]);
        let address = near + random.below(0x1000) as u32;
        match random.below(12) {
            0 => {
                set(&mut code, 10, address);
                set(&mut code, 11, random.below(40_000) as u32);
                set(&mut code, 17, 1 + random.below(2) as u32);
                code.push(0x73);
            }
            choice => {
                set(&mut code, 5, near + random.below(0x4_0000) as u32 % (0xff_fff0 - near));
                let (width, offset) = (random.below(3) as u32, random.below(12) as u32);
                code.push(match choice {
                    1..=4 => offset << 20 | 5 << 15 | width << 12 | 6 << 7 | 0x03,
                    _ => 6 << 20 | 5 << 15 | width << 12 | offset << 7 | 0x23,
                });
            }
        }
        // A jump to the next instruction, now and then.
        if random.below(4) == 0 {
            code.push(0x0040_006f);
        }
    }
    code.extend(EXIT);
    let data: Vec<u8> = (0..random.below(5_000)).map(|_| random.next() as u8).collect();
    image_file(&words(&code), 0x4000, &data)
}

#[test]
fn programs_that_wander_through_memory_are_cut_by_pages() {
    let mut random = Random::new(3);
    let mut most = 0;
    for _ in 0..rounds(60) {
        let file = wanderer(&mut random);
        let input: Vec<u8> = (0..random.below(60_000)).map(|_| random.next() as u8).collect();
        most = most.max(check(&file, &input));
    }
    assert!(most > 3, "no program was cut more than {most} times");
}

/// Where a run is cut, and what its fingerprints are, is part of the rules: with another cut, nobody could check
/// a claim made under the present ones. If this test fails, the contract must be deployed again and the pacts
/// that are open must be left to the old one. The only other reason is a new gif-published.fj: put the former one
/// back, and see the test pass, before changing the number below.
#[test]
fn the_cuts_and_the_fingerprints_never_change() {
    let mut everything = vec![];
    let mut add = |file: &[u8], input: &[u8]| {
        let (run, tracer) = trace(file, input, usize::MAX);
        everything.extend(run.list.concat());
        everything.extend(tracer.ending().to_bytes());
    };
    add(&built("gif-published"), &input("porsche.gif"));
    let mut random = Random::new(9);
    for _ in 0..40 {
        let file = wanderer(&mut random);
        let input: Vec<u8> = (0..random.below(60_000)).map(|_| random.next() as u8).collect();
        add(&file, &input);
    }
    let hash: String = Sha.sha256(&everything).iter().map(|byte| format!("{byte:02x}")).collect();
    assert_eq!(hash, "1b75e93a00d1a5f52996ad56c2af4698cda5a5aa5fc70ff5b81d4e41c718774c");
}

#[test]
fn a_slice_is_never_longer_than_one_transaction_can_bear() {
    // A call at every step, each one counted as twenty.
    let mut code = vec![];
    set(&mut code, 17, 2);
    let start = code.len() as i32;
    code.extend([0x73; 64]);
    let back = ((start - code.len() as i32) * 4) as u32;
    code.push((back >> 20 & 1) << 31 | (back >> 1 & 1023) << 21 | (back >> 11 & 1) << 20 | (back >> 12 & 255) << 12 | 0x6f);
    let calls = image_file(&words(&code), 0x4000, &[]);
    // Ordinary instructions only.
    let nothing = image_file(&words(&[0x13, 0x13, 0x13, 0xff5f_f06f]), 0x4000, &[]);
    for (file, expected) in [(calls, SLICE_STEPS / 20), (nothing, SLICE_STEPS)] {
        let (run, tracer) = trace(&file, &[], 2);
        let steps = tracer.ending().checkpoint.state.steps / 2;
        assert!((expected - 100..=expected + MAX_CODE as u32 / 4).contains(&steps), "{steps}");
        assert_eq!(Parts::of(&run.proofs[1]).replay(&run, &run.list[1]), Ok(run.list[2]));
    }
}

#[test]
fn a_proof_cannot_lie() {
    let (file, picture) = (built("gif-original"), input("porsche.gif"));
    let (run, _) = trace(&file, &picture, 3);
    let honest = Parts::of(&run.proofs[2]);
    let judge = |change: &dyn Fn(&mut Parts)| {
        let mut parts = honest.clone();
        change(&mut parts);
        parts.replay(&run, &run.list[2])
    };
    assert_eq!(judge(&|_| {}), Ok(run.list[3]));

    // Another start, another page, another end of the output, other neighbours.
    assert_eq!(judge(&|parts| parts.from.state.registers[8] ^= 1), Err(BadProof::WrongStart));
    assert_eq!(judge(&|parts| parts.from.state.steps += 1), Err(BadProof::WrongStart));
    assert_eq!(judge(&|parts| parts.from.written += 1), Err(BadProof::WrongStart));
    assert_eq!(judge(&|parts| parts.from.output[0] ^= 1), Err(BadProof::WrongStart));
    assert_eq!(judge(&|parts| parts.from.stop = Stop::Exit), Err(BadProof::WrongStart));
    assert_eq!(judge(&|parts| parts.siblings[40] ^= 1), Err(BadProof::WrongStart));
    assert_eq!(judge(&|parts| *parts.siblings.last_mut().unwrap() ^= 1), Err(BadProof::WrongStart));
    let last = honest.contents.len() - 1;
    assert_eq!(judge(&|parts| parts.contents[last] ^= 1), Err(BadProof::WrongStart));
    // A page said to be blank, or to have never been written to.
    let filled = honest.shown.iter().rposition(|page| !page.blank()).unwrap();
    assert_eq!(
        judge(&|parts| {
            parts.shown[filled] = Shown::new(parts.shown[filled].page(), parts.shown[filled].written(), true);
            parts.contents.truncate(parts.contents.len() - PAGE_SIZE);
        }),
        Err(BadProof::WrongStart)
    );
    assert_eq!(
        judge(&|parts| {
            let page = parts.shown[filled];
            parts.shown[filled] = Shown::new(page.page(), !page.written(), page.blank());
        }),
        Err(BadProof::WrongStart)
    );
    // Too few or too many neighbours, pages out of order, pages of code, no page at all.
    let malformed: [&dyn Fn(&mut Parts); 6] = [
        &|parts| parts.siblings.truncate(parts.siblings.len() - 32),
        &|parts| parts.siblings.extend([0; 32]),
        &|parts| parts.shown.swap(0, 1),
        &|parts| parts.shown[0] = Shown::new(0, false, true),
        &|parts| parts.shown.clear(),
        &|parts| parts.from.state.pc = u32::MAX,
    ];
    for change in malformed {
        assert_eq!(judge(change), Err(BadProof::Malformed));
    }
    assert_eq!(judge(&|parts| parts.from.state.output_len = u32::MAX - 5 - (u32::MAX - 5) % 1024), Err(BadProof::Malformed));
}

/// Shown twice, a page would be counted twice, or would hide what the slice does to it.
#[test]
fn a_page_cannot_be_shown_twice() {
    let file = image_file(&words(&EXIT), 0x4000, &[]);
    let (run, _) = trace(&file, &[], 1);
    let mut parts = Parts::of(&run.proofs[0]);
    assert_eq!((parts.shown.len(), parts.replay(&run, &run.list[0])), (1, Ok(run.list[1])));
    parts.shown.push(parts.shown[0]);
    parts.contents.extend(parts.contents.clone());
    parts.siblings = parts.siblings.chunks(32).flat_map(|one| [one, one].concat()).collect();
    assert_eq!(parts.replay(&run, &run.list[0]), Err(BadProof::Malformed));
}

/// Hiding a page must not turn an honest list into a false one: the slice cannot be judged without it.
#[test]
fn a_hidden_page_is_noticed() {
    let mut random = Random::new(5);
    let file = wanderer(&mut random);
    let (run, _) = trace(&file, &[7; 50_000], 1);
    let whole = Parts::of(&run.proofs[0]);
    assert!(whole.shown.len() > 3 && whole.shown.len() <= SLICE_PAGES);
    for hidden in 0..whole.shown.len() {
        // The proof an honest tool would make for the other pages only.
        let mut parts = whole.clone();
        let page = parts.shown.remove(hidden);
        if !page.blank() {
            let at = whole.shown[..hidden].iter().filter(|page| !page.blank()).count() * PAGE_SIZE;
            parts.contents.drain(at..at + PAGE_SIZE);
        }
        assert_eq!(parts.replay(&run, &run.list[0]), Err(BadProof::PageMissing), "page {}", page.page());
    }
}
