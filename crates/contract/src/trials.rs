//! Trials: duels spread over several transactions, for inputs one transaction cannot judge.
//!
//! The simulated computer is put away in temporary storage between two steps, one entry per memory
//! page it has written to. The set of pages is written down as well, so a page that expired is noticed:
//! a trial can be lost, it can never end with a wrong verdict.
//!
//! # Fairness
//!
//! Opening a trial shows its input to everybody, long before the verdict. A copycat could open a trial
//! with the same input and finish it first. So trials are numbered, and a proven difference is only
//! paid once no trial opened before it can still succeed. That wait cannot be prolonged by anyone:
//! every trial has the same limited time, set in the terms.

use faux_jumeaux_machine::{
    rewrite_allowance, rule_on_original, rule_on_rewrite, uses_too_much_memory, Machine, Memory, State,
    Stop, Verdict, MAX_OUTPUT, PAGE_SIZE, RAM_PAGES,
};
use soroban_sdk::{Address, Bytes, BytesN, Env, IntoVal, TryFromVal, Val};

use crate::arena::with_arena;
use crate::events::{TrialAdvanced, TrialOpened};
use crate::types::{Answer, Key, Report, SavedRun, Side, Stage, Status, Terms, Trial};
use crate::{claims, pacts, programs, Error, DAY};

/// Output is put away in larger pages than memory: it is only ever appended to.
const OUTPUT_PAGE: usize = 4096;
const REGISTERS_LEN: usize = 32 * 4;

/// A set of memory pages, one bit for each.
type PageSet = [u8; RAM_PAGES / 8];

/// The temporary entries of one trial. They all live as long as the trial may last.
struct Shelf<'e> {
    env: &'e Env,
    pact: u64,
    number: u32,
    life: u32,
}

impl Shelf<'_> {
    fn put(&self, key: &Key, value: &impl IntoVal<Env, Val>) {
        let storage = self.env.storage().temporary();
        storage.set(key, value);
        storage.extend_ttl(key, self.life, self.life);
    }

    fn take<V: TryFromVal<Env, Val>>(&self, key: &Key) -> Result<V, Error> {
        self.env.storage().temporary().get(key).ok_or(Error::TrialExpired)
    }

    fn take_page(&self, key: &Key, page: &mut [u8]) -> Result<(), Error> {
        let bytes: Bytes = self.take(key)?;
        // Pages are written whole, except the last one of an output.
        let page = page.get_mut(..bytes.len() as usize).ok_or(Error::TrialExpired)?;
        bytes.copy_into_slice(page);
        Ok(())
    }

    fn run_key(&self, side: Side) -> Key {
        Key::TrialRun(self.pact, self.number, side)
    }

    fn page_key(&self, page: usize) -> Key {
        Key::TrialPage(self.pact, self.number, page as u32)
    }

    fn output_key(&self, side: Side, page: usize) -> Key {
        Key::TrialOutput(self.pact, self.number, side, page as u32)
    }

    /// Brings back some pages of an output.
    fn take_output(
        &self,
        side: Side,
        output: &mut [u8],
        pages: core::ops::Range<usize>,
    ) -> Result<(), Error> {
        for page in pages {
            let start = page * OUTPUT_PAGE;
            let end = (start + OUTPUT_PAGE).min(MAX_OUTPUT);
            self.take_page(&self.output_key(side, page), &mut output[start..end])?;
        }
        Ok(())
    }

    /// Puts away the output written between two lengths.
    fn put_output(&self, side: Side, memory: &Memory, from: usize, to: usize) {
        for page in from / OUTPUT_PAGE..to.div_ceil(OUTPUT_PAGE) {
            let end = ((page + 1) * OUTPUT_PAGE).min(to);
            let bytes = Bytes::from_slice(self.env, &memory.output(end)[page * OUTPUT_PAGE..]);
            self.put(&self.output_key(side, page), &bytes);
        }
    }
}

pub fn load(env: &Env, pact: u64, number: u32) -> Result<Trial, Error> {
    env.storage().temporary().get(&Key::Trial(pact, number)).ok_or(Error::TrialNotFound)
}

pub fn open(
    env: &Env,
    id: u64,
    hunter: Address,
    salt: BytesN<32>,
    input: Bytes,
) -> Result<u32, Error> {
    // Without this signature, a stranger could turn somebody's reveal into a trial.
    hunter.require_auth();
    let mut pact = pacts::load_open(env, id)?;
    claims::use_commitment(env, id, &pact, &hunter, &salt, &input)?;

    let now = env.ledger().sequence();
    let expires = now + pact.terms.trial_window;
    let (number, waits_until) = pact.trials.open(now, expires);
    pacts::save(env, id, &pact);

    let hash: BytesN<32> = env.crypto().sha256(&input).into();
    let life = pact.terms.trial_window + 1;
    let shelf = Shelf { env, pact: id, number, life };
    shelf.put(&Key::TrialInput(id, number), &input);
    let trial = Trial {
        hunter: hunter.clone(),
        input: hash.clone(),
        expires,
        waits_until,
        stage: Stage::Original(0),
    };
    save(env, id, number, &trial, life + DAY);
    TrialOpened { pact: id, trial: number, hunter, input: hash, expires }.publish(env);
    Ok(number)
}

fn save(env: &Env, id: u64, number: u32, trial: &Trial, life: u32) {
    let key = Key::Trial(id, number);
    env.storage().temporary().set(&key, trial);
    env.storage().temporary().extend_ttl(&key, life, life);
}

pub fn advance(env: &Env, id: u64, number: u32, steps: u32) -> Result<Trial, Error> {
    let mut pact = pacts::load_unpaid(env, id)?;
    let mut trial = load(env, id, number)?;
    // Without this signature, a stranger could make the hunter's next step fail by taking a tiny one
    // just before it.
    trial.hunter.require_auth();
    if matches!(trial.stage, Stage::Ruled(_)) {
        return Err(Error::TrialOver);
    }
    if matches!(&pact.status, Status::Found(winner) if winner.turn < number) {
        return Err(Error::DifferenceFound);
    }
    let now = env.ledger().sequence();
    if now > trial.expires {
        return Err(Error::TrialExpired);
    }

    let life = trial.expires - now + 1;
    let shelf = Shelf { env, pact: id, number, life };
    trial.stage = run(&shelf, &pact.terms, &trial, steps)?;
    save(env, id, number, &trial, life + DAY);
    if let Stage::Ruled(report) = &trial.stage {
        pact.trials.close(now, trial.expires);
        let hunter = trial.hunter.clone();
        claims::conclude(env, id, pact, hunter, number, trial.waits_until, report.clone());
    }
    Ok(trial)
}

/// Runs one of the two programs for at most about `steps` more steps, puts it away again and returns
/// the new stage of the trial.
fn run(shelf: &Shelf, terms: &Terms, trial: &Trial, steps: u32) -> Result<Stage, Error> {
    let env = shelf.env;
    let (side, program, limit, done) = match &trial.stage {
        Stage::Original(done) => (Side::Original, &terms.original, terms.max_steps, *done),
        Stage::Rewrite(original, done) => {
            (Side::Rewrite, &terms.rewrite, rewrite_allowance(original.steps), *done)
        }
        Stage::Ruled(_) => return Err(Error::TrialOver),
    };
    with_arena(|arena| {
        let memory = &mut arena.memory;
        let image = programs::load(env, program, memory)?;
        let input: Bytes = shelf.take(&Key::TrialInput(shelf.pact, shelf.number))?;
        let input = programs::load_input(&input, &mut arena.input)?;

        // Take the computer out. The first step of each program starts from nothing.
        let mut kept: PageSet = [0; RAM_PAGES / 8];
        let mut touched: PageSet = [0; RAM_PAGES / 8];
        let mut written = 0;
        let mut machine = if done == 0 {
            Machine::start(memory, &image, input)
        } else {
            let saved: SavedRun = shelf.take(&shelf.run_key(side))?;
            saved.pages.copy_into_slice(&mut kept);
            saved.written.copy_into_slice(&mut touched);
            for page in pages_in(&kept) {
                shelf.take_page(&shelf.page_key(page), memory.page_mut(page))?;
            }
            written = saved.output_len as usize;
            if written % OUTPUT_PAGE != 0 {
                let last = written / OUTPUT_PAGE;
                shelf.take_output(side, memory.output_mut(), last..last + 1)?;
            }
            Machine::resume(memory, &image, input, &unpack(&saved)).ok_or(Error::TrialExpired)?
        };

        let stop = machine.run(steps.min(limit.saturating_sub(machine.steps())));
        let state = machine.state();
        let output_len = state.output_len as usize;
        TrialAdvanced { pact: shelf.pact, trial: shelf.number, side, steps: state.steps }
            .publish(env);
        for page in memory.touched_pages() {
            touched[page / 8] |= 1 << (page % 8);
        }

        // Not finished: put it away.
        if stop == Stop::Paused && state.steps <= limit {
            for page in memory.touched_pages() {
                let known = kept[page / 8] >> (page % 8) & 1 != 0;
                if !known && image.is_blank(page) && is_zero(memory.page(page)) {
                    // Filled with zeroes, as it was: programs do that to large buffers.
                    continue;
                }
                kept[page / 8] |= 1 << (page % 8);
                shelf.put(&shelf.page_key(page), &Bytes::from_slice(env, memory.page(page)));
            }
            shelf.put_output(side, memory, written, output_len);
            shelf.put(&shelf.run_key(side), &pack(env, &state, &kept, &touched));
            return Ok(match &trial.stage {
                Stage::Rewrite(original, _) => Stage::Rewrite(original.clone(), state.steps),
                _ => Stage::Original(state.steps),
            });
        }

        // Finished: bring back the rest of its output, to weigh all of it.
        shelf.take_output(side, memory.output_mut(), 0..written / OUTPUT_PAGE)?;
        let pages = touched.iter().map(|byte| byte.count_ones()).sum();
        let answer = programs::answer(env, &state, pages, memory.output(output_len));
        let (verdict, original, rewrite) = match &trial.stage {
            Stage::Rewrite(original, _) => {
                let same =
                    original.exit_code == answer.exit_code && original.output == answer.output;
                let too_hungry =
                    uses_too_much_memory(terms.memory_factor, original.pages, stop, pages);
                (rule_on_rewrite(stop, same, too_hungry), original.clone(), answer)
            }
            _ => match rule_on_original(stop) {
                Ok(()) => {
                    shelf.put_output(side, memory, written, output_len);
                    return Ok(Stage::Rewrite(answer, 0));
                }
                Err(no_verdict) => (no_verdict, answer, Answer::nothing(env)),
            },
        };
        let mut first_difference = None;
        if verdict == Verdict::DifferentOutput {
            let expected = &mut arena.expected;
            let expected_len = original.output_len as usize;
            shelf.take_output(Side::Original, expected, 0..expected_len.div_ceil(OUTPUT_PAGE))?;
            first_difference =
                programs::locate(verdict, &expected[..expected_len], memory.output(output_len));
        }
        Ok(Stage::Ruled(Report {
            verdict: verdict.into(),
            difference: verdict.is_difference(),
            input: trial.input.clone(),
            original,
            rewrite,
            first_difference,
        }))
    })
}

fn pages_in(set: &PageSet) -> impl Iterator<Item = usize> + '_ {
    let bytes = set.iter().enumerate().filter(|(_, byte)| **byte != 0);
    bytes.flat_map(|(i, byte)| (0..8).filter(move |bit| byte >> bit & 1 != 0).map(move |bit| 8 * i + bit))
}

fn is_zero(page: &[u8]) -> bool {
    page.chunks_exact(8).all(|word| word == [0; 8])
}

fn pack(env: &Env, state: &State, pages: &PageSet, written: &PageSet) -> SavedRun {
    let mut registers = [0; REGISTERS_LEN];
    for (bytes, register) in registers.chunks_exact_mut(4).zip(state.registers) {
        bytes.copy_from_slice(&register.to_le_bytes());
    }
    SavedRun {
        registers: Bytes::from_array(env, &registers),
        pc: state.pc,
        steps: state.steps,
        input_pos: state.input_pos,
        output_len: state.output_len,
        pages: Bytes::from_array(env, pages),
        written: Bytes::from_array(env, written),
    }
}

fn unpack(saved: &SavedRun) -> State {
    let mut bytes = [0; REGISTERS_LEN];
    saved.registers.copy_into_slice(&mut bytes);
    let mut registers = [0; 32];
    for (register, bytes) in registers.iter_mut().zip(bytes.chunks_exact(4)) {
        *register = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    }
    State {
        registers,
        pc: saved.pc,
        steps: saved.steps,
        input_pos: saved.input_pos,
        output_len: saved.output_len,
    }
}

const _: () = assert!(PAGE_SIZE <= OUTPUT_PAGE && MAX_OUTPUT % OUTPUT_PAGE == 0);
