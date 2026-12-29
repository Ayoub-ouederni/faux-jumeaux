//! The machine against Sail, the model of RISC-V that RISC-V International has adopted as the official one.
//!
//! `node tests/sail.mjs` gets the model, compiles the referee of `tests/sail`, and runs these tests.
//!
//! The same programs run on both, in user mode on the model, where `tests/sail/referee.c` answers their calls.

mod common;
mod wild;

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::{env, fs, thread};

use common::{open_image, zeroed_memory, Random};
use faux_jumeaux_machine::{call, Image, Machine, Memory, State, Stop, PAGE_SIZE, RAM_PAGES, RAM_SIZE};

/// Where tests/sail/link.ld puts the task and the input.
const TASK: u32 = 0x8008_0000;
const INPUT: u32 = TASK + 0x100;
/// The model protects memory by blocks of this size.
const BLOCK: usize = 4 << 10;

const A7: usize = 17;

/// A trap, by its number in the RISC-V manual.
mod cause {
    pub const JUMP_TO_ODD_PLACE: u32 = 0;
    pub const JUMP_OUTSIDE: u32 = 1;
    pub const UNKNOWN: u32 = 2;
    pub const BREAKPOINT: u32 = 3;
    pub const LOAD: u32 = 5;
    pub const STORE: u32 = 7;
    pub const CALL: u32 = 8;
}

/// The model, set up for one thread.
struct Official {
    simulator: PathBuf,
    referee: PathBuf,
    config: PathBuf,
    /// For the files of this thread.
    desk: PathBuf,
}

impl Official {
    fn new(name: &str) -> Self {
        let path = |variable: &str| {
            PathBuf::from(env::var(variable).unwrap_or_else(|_| panic!("run node tests/sail.mjs, which sets {variable}")))
        };
        let desk = path("FJ_SAIL_DESK").join(name);
        fs::create_dir_all(&desk).unwrap();
        Official { simulator: path("FJ_SAIL"), referee: path("FJ_SAIL_REFEREE"), config: path("FJ_SAIL_CONFIG"), desk }
    }

    /// A command that runs a program on an input. The first `protected` bytes of memory are code: they cannot
    /// be written, and nothing else can be executed.
    fn command(&self, file: &[u8], input: &[u8], protected: usize) -> Command {
        let (image, body) = open_image(file);
        let (code, data) = body.split_at(image.code_len());
        let words = [image.code_len(), image.data_addr(), input.len()];
        let task: Vec<u8> = words.iter().flat_map(|&word| (word as u32).to_le_bytes()).collect();
        let program = self.desk.join("program.elf");
        let segments = [(0, code), (image.data_addr() as u32, data), (TASK, &task), (INPUT, input)];
        fs::write(&program, elf(&segments)).unwrap();

        let regions = match protected {
            0 => vec![region(0, RAM_SIZE, true, true)],
            _ => vec![region(0, protected, false, true), region(protected, RAM_SIZE - protected, true, false)],
        };
        let referee = region(0x8000_0000, 1 << 20, true, true);
        let layout = self.desk.join("memory.json");
        fs::write(&layout, format!(r#"{{ "memory": {{ "regions": [{}, {referee}] }} }}"#, regions.join(", "))).unwrap();

        let mut command = Command::new(&self.simulator);
        command.arg("--rv32").arg("--config-override").arg(&self.config).arg("--config-override").arg(&layout);
        command.arg(&self.referee).arg(&program);
        command
    }

    /// Runs a program to its end. For `protected`, see [`Official::command`].
    fn run(&self, file: &[u8], input: &[u8], protected: usize) -> Ending {
        let signature = self.desk.join("signature");
        let mut command = self.command(file, input, protected);
        // More than any run compared here needs: a program must not run for ever on one of the two only.
        command.args(["--inst-limit", "100000000"]).arg("--test-signature").arg(&signature);
        let done = command.output().unwrap();
        assert!(done.status.success(), "{}{}", String::from_utf8_lossy(&done.stdout), String::from_utf8_lossy(&done.stderr));
        let text = fs::read_to_string(&signature).unwrap();
        let mut words = text.lines().map(|line| u32::from_str_radix(line, 16).unwrap());
        let registers = std::array::from_fn(|_| words.next().unwrap());
        let [cause, pc, steps, output_len] = std::array::from_fn(|_| words.next().unwrap());
        let mut output: Vec<u8> = words.flat_map(u32::to_le_bytes).collect();
        output.truncate(output_len as usize);
        Ending { registers, cause, pc, steps, output }
    }
}

/// How a program ended on the model.
struct Ending {
    registers: [u32; 32],
    cause: u32,
    pc: u32,
    /// Not counting the call that ended it.
    steps: u32,
    output: Vec<u8>,
}

fn region(base: usize, size: usize, writable: bool, executable: bool) -> String {
    // The model wants main memory to be writable.
    let kind = if writable { "MainMemory" } else { "IOMemory" };
    format!(
        r#"{{ "base": {{ "len": 64, "value": "{base:#x}" }}, "size": {{ "len": 64, "value": "{size:#x}" }},
        "include_in_device_tree": false, "attributes": {{ "mem_type": "{kind}", "cacheable": true, "coherent": true,
        "readable": true, "writable": {writable}, "executable": {executable}, "read_idempotent": true,
        "write_idempotent": true, "misaligned_exceptions": {{ "load_store": {{ "None": null }},
        "vector": {{ "None": null }}, "amo": "AccessFault", "lrsc": "AccessFault" }}, "atomic_support": "AMONone",
        "misaligned_atomicity_granule_size_exp": 4, "vector_misaligned_atomicity_granule_size_exp": 4,
        "reservability": "RsrvNone", "supports_cbo_zero": false, "supports_pte_read": false,
        "supports_pte_write": false }} }}"#
    )
}

/// An ELF file for a 32-bit RISC-V, with these bytes at these addresses.
fn elf(segments: &[(u32, &[u8])]) -> Vec<u8> {
    let (header, entry) = (52, 32);
    let mut file = b"\x7fELF\x01\x01\x01\0\0\0\0\0\0\0\0\0".to_vec();
    [2u16, 243].iter().for_each(|half| file.extend(half.to_le_bytes()));
    [1u32, 0, header, 0, 0].iter().for_each(|word| file.extend(word.to_le_bytes()));
    [header as u16, entry as u16, segments.len() as u16, 0, 0, 0].iter().for_each(|half| file.extend(half.to_le_bytes()));
    let mut offset = header + entry * segments.len() as u32;
    for (address, bytes) in segments {
        let len = bytes.len() as u32;
        [1, offset, *address, *address, len, len, 7, 4].iter().for_each(|word| file.extend(word.to_le_bytes()));
        offset += len;
    }
    segments.iter().for_each(|(_, bytes)| file.extend(*bytes));
    file
}

/// Is this trap what our machine means by `stop`?
fn same_reason(stop: Stop, cause: u32, call: u32) -> bool {
    let called = |numbers: &[u32]| cause == cause::CALL && numbers.contains(&call);
    match stop {
        Stop::Exit => called(&[call::EXIT, call::EXIT_LINUX]),
        Stop::HeapFull => called(&[call::OUT_OF_MEMORY]),
        Stop::OutOfScope => called(&[call::OUT_OF_SCOPE]),
        Stop::OutputFull => called(&[call::WRITE]),
        Stop::BadAccess | Stop::StackFull => {
            matches!(cause, cause::LOAD | cause::STORE) || called(&[call::READ, call::WRITE])
        }
        Stop::BadJump => matches!(cause, cause::JUMP_TO_ODD_PLACE | cause::JUMP_OUTSIDE),
        Stop::BadInstruction => matches!(cause, cause::UNKNOWN | cause::BREAKPOINT) || cause == cause::CALL && call > 4,
        Stop::Paused => false,
    }
}

/// Every program of this repository, on every input of this repository, and on some text.
#[test]
#[ignore = "needs the official model: node tests/sail.mjs"]
fn our_programs_end_the_same_way_on_the_official_model() {
    const LONGEST: u32 = 3_000_000;
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let read = |folder: &str| -> Vec<(String, Vec<u8>)> {
        let mut files: Vec<_> = fs::read_dir(root.join(folder))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.is_file())
            .map(|path| (path.file_name().unwrap().to_string_lossy().into_owned(), fs::read(&path).unwrap()))
            .collect();
        files.sort();
        files
    };
    let programs: Vec<_> =
        read("programs/built").into_iter().chain(read("programs/built/riscv-tests")).filter(|(name, _)| name.ends_with(".fj")).collect();
    let mut inputs = read("tests/inputs");
    for text in [
        "", "0", "1e400", "\"中\"", "{\"a\":[1,-2.5e-3,true,null,\"x\\u00e9\"],\"b\":{}}", "[0.1,1e21,123456789012345678]",
        "GET /a?b=c HTTP/1.1\r\nHost: a\r\nX: y\r\n\r\n", "HTTP/1.1 200 OK\r\nA: b\r\n\r\n", "1h30m", "\r\n5\r\nhello\r\n0\r\n\r\n",
    ] {
        inputs.push((format!("{text:?}"), text.as_bytes().to_vec()));
    }

    let threads = 4;
    let tallies: Vec<[u64; 3]> = thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|turn| {
                let (programs, inputs) = (&programs, &inputs);
                scope.spawn(move || {
                    let official = Official::new(&format!("programs-{turn}"));
                    let mut memory = zeroed_memory();
                    let (mut same, mut steps, mut left_out) = (0, 0, 0);
                    for (name, file) in programs.iter().skip(turn).step_by(threads) {
                        for (input_name, input) in inputs {
                            let (image, body) = open_image(file);
                            memory.load(&image, body);
                            let mut ours = Machine::start(&mut memory, &image, input);
                            let stop = ours.run(LONGEST);
                            let (state, output) = (ours.state(), ours.output().to_vec());
                            memory.unload(&image);
                            // Without blocks to protect, a program that breaks our own rules is not stopped there.
                            if matches!(stop, Stop::Paused | Stop::BadAccess | Stop::StackFull | Stop::BadJump) {
                                left_out += 1;
                                continue;
                            }
                            let theirs = official.run(file, input, 0);
                            let context = format!("{name} on {input_name}: {stop:?}, cause {}", theirs.cause);
                            assert!(same_reason(stop, theirs.cause, theirs.registers[A7]), "{context}");
                            assert_eq!(state.registers[1..], theirs.registers[1..], "registers, {context}");
                            assert_eq!(state.steps, theirs.steps + (stop == Stop::Exit) as u32, "steps, {context}");
                            assert_eq!(state.pc, theirs.pc, "pc, {context}");
                            assert!(output == theirs.output, "output, {context}");
                            same += 1;
                            steps += state.steps as u64;
                        }
                    }
                    [same, steps, left_out]
                })
            })
            .collect();
        workers.into_iter().map(|worker| worker.join().unwrap()).collect()
    });
    let total = |which: usize| tallies.iter().map(|tally| tally[which]).sum::<u64>();
    println!(
        "{} runs of {} programs ended with the same registers, output and number of steps ({} steps in all); \
         {} left out, too long or stopped by a rule of ours",
        total(0), programs.len(), total(1), total(2),
    );
    assert!(total(0) > 1_000);
}

/// What the model has written about a run, step by step.
struct Trace {
    /// State before each instruction of the program, as far as it was asked for.
    registers: [u32; 32],
    pc: u32,
    memory: Vec<(u32, u8)>,
    /// The instruction it was about to do.
    next: u32,
}

/// Follows a program on the model until it is about to do the instruction number `steps`, from 0.
fn follow(mut command: Command, start: &State, steps: u32) -> Trace {
    let mut child = command
        .args(["--trace-instr", "--trace-gpr", "--trace-mem"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut trace = Trace { registers: start.registers, pc: 0, memory: vec![], next: 0 };
    let hex = |text: &str| u32::from_str_radix(text.trim_start_matches("0x"), 16).unwrap();
    let mut left = steps as i64;
    let mut started = false;
    for line in BufReader::new(child.stdout.take().unwrap()).lines().map(Result::unwrap) {
        if let Some((_, instruction)) = line.split_once("[U]: ") {
            started = true;
            let mut words = instruction.split([' ', '(', ')']).filter(|word| !word.is_empty());
            (trace.pc, trace.next) = (hex(words.next().unwrap()), hex(words.next().unwrap()));
            left -= 1;
            if left < 0 {
                let _ = child.kill();
                child.wait().unwrap();
                return trace;
            }
        } else if !started {
        } else if let Some(write) = line.strip_prefix("mem[W,") {
            let (address, value) = write.split_once("] <- ").unwrap();
            let (address, digits) = (hex(address), value.trim_start_matches("0x"));
            let value = hex(digits);
            if (address as usize) < RAM_SIZE {
                trace.memory.extend((0..digits.len() as u32 / 2).map(|i| (address + i, (value >> (8 * i)) as u8)));
            }
        } else if let Some((register, value)) = line.strip_prefix('x').and_then(|line| line.split_once(" <- ")) {
            trace.registers[register.parse::<usize>().unwrap()] = hex(value);
        }
    }
    panic!("the model stopped {} instructions too early", left + 1);
}

/// Random programs, instruction by instruction: registers, memory, and why they stop.
#[test]
#[ignore = "needs the official model: node tests/sail.mjs"]
fn random_programs_do_the_same_on_the_official_model() {
    let threads = 4;
    let endings: Vec<String> = thread::scope(|scope| {
        let workers: Vec<_> = (0..threads).map(|turn| scope.spawn(move || wild_runs(turn))).collect();
        workers.into_iter().flat_map(|worker| worker.join().unwrap()).collect()
    });
    let mut tally = std::collections::BTreeMap::new();
    endings.iter().for_each(|ending| *tally.entry(ending).or_insert(0) += 1);
    println!("{} random programs did the same, and ended with {tally:?}", endings.len());
}

fn wild_runs(turn: u64) -> Vec<String> {
    let official = Official::new(&format!("random-{turn}"));
    let mut random = Random::new(1_000 + turn);
    let mut memory = zeroed_memory();
    let mut endings = vec![];
    for round in 0..common::rounds(1_000) {
        let file = wild::random_program(&mut random, BLOCK);
        let input: Vec<u8> = (0..random.below(300)).map(|_| random.next() as u8).collect();
        let (image, body) = open_image(&file);
        assert_eq!(image.code_len(), BLOCK);
        memory.load(&image, body);
        let mut ours = Machine::start(&mut memory, &image, &input);
        let start = ours.state();
        let stop = ours.run(random.below(2_000) as u32);
        let state = ours.state();

        // `exit` is a step for us, and an instruction the model has not done yet when it is called.
        let done = state.steps - (stop == Stop::Exit) as u32;
        let theirs = follow(official.command(&file, &input, BLOCK), &start, done);
        let context = format!("thread {turn}, round {round}: {stop:?} after {done} steps, then {:#010x}", theirs.next);
        assert_eq!(state.registers[1..], theirs.registers[1..], "registers, {context}");
        assert_eq!(state.pc, theirs.pc, "pc, {context}");
        same_memory(&memory, &image, body, &theirs.memory, &context);
        memory.unload(&image);

        let ending = if stop == Stop::Paused {
            "Paused".into()
        } else if uses_the_last_bytes(theirs.next, &state) {
            "BadAccess in the last three bytes, a rule of ours".into()
        } else {
            let theirs = official.run(&file, &input, BLOCK);
            assert!(same_reason(stop, theirs.cause, theirs.registers[A7]), "cause {}, {context}", theirs.cause);
            format!("{stop:?}")
        };
        endings.push(ending);
    }
    endings
}

/// Compares every byte that one of the two machines has written.
fn same_memory(ours: &Memory, image: &Image, body: &[u8], theirs: &[(u32, u8)], context: &str) {
    let (code, data) = body.split_at(image.code_len());
    let mut pages = std::collections::BTreeMap::new();
    let mut blank = |page: usize| {
        let loaded = |at: usize| code.get(at).or_else(|| data.get(at.wrapping_sub(image.data_addr()))).copied();
        pages.entry(page).or_insert_with(|| Vec::from_iter((0..PAGE_SIZE).map(|i| loaded(page * PAGE_SIZE + i).unwrap_or(0))));
    };
    (0..RAM_PAGES).filter(|&page| ours.is_touched(page)).for_each(&mut blank);
    theirs.iter().for_each(|(address, _)| blank(*address as usize / PAGE_SIZE));
    for (address, byte) in theirs {
        pages.get_mut(&(*address as usize / PAGE_SIZE)).unwrap()[*address as usize % PAGE_SIZE] = *byte;
    }
    for (page, bytes) in pages {
        assert!(ours.page(page) == &bytes[..], "page {page}, {context}");
    }
}

/// Our machine refuses the last three addresses of memory whatever the size of the access, to check only once.
fn uses_the_last_bytes(instruction: u32, state: &State) -> bool {
    let base = state.registers[(instruction >> 15 & 31) as usize];
    let offset = match instruction & 0x7f {
        0x03 => instruction as i32 >> 20,
        0x23 => (instruction as i32 >> 25) << 5 | (instruction >> 7 & 31) as i32,
        _ => return false,
    };
    (RAM_SIZE as u32 - 3..RAM_SIZE as u32).contains(&base.wrapping_add_signed(offset))
}
