//! Programs: published once, known by the SHA-256 of their file, never changed.

use faux_jumeaux_machine::{
    first_difference, run_original, run_rewrite, Image, Limits, Machine, Memory, Original, State, Verdict,
    HEADER_LEN,
};
use soroban_sdk::{Bytes, BytesN, Env};

use crate::arena::{with_arena, Arena};
use crate::events::ProgramPublished;
use crate::types::{Answer, Key, Report};
use crate::{Error, DAY, MAX_INPUT, MAX_PROGRAM, PROGRAM_LIFE, STEPS_PER_TRANSACTION};

pub fn publish(env: &Env, program: Bytes) -> Result<BytesN<32>, Error> {
    if program.len() as usize > MAX_PROGRAM {
        return Err(Error::ProgramTooLarge);
    }
    read_header(&program)?;
    let hash: BytesN<32> = env.crypto().sha256(&program).into();
    let key = Key::Program(hash.clone());
    if !env.storage().persistent().has(&key) {
        env.storage().persistent().set(&key, &program);
        ProgramPublished { program: hash.clone(), size: program.len() }.publish(env);
    }
    let life = PROGRAM_LIFE.min(env.storage().max_ttl());
    env.storage().persistent().extend_ttl(&key, life - DAY, life);
    env.storage().instance().extend_ttl(life - DAY, life);
    Ok(hash)
}

pub fn exists(env: &Env, program: &BytesN<32>) -> bool {
    env.storage().persistent().has(&Key::Program(program.clone()))
}

fn read_header(program: &Bytes) -> Result<Image, Error> {
    let mut header = [0; HEADER_LEN];
    if program.len() < HEADER_LEN as u32 {
        return Err(Error::NotAProgram);
    }
    program.slice(..HEADER_LEN as u32).copy_into_slice(&mut header);
    Image::parse(&header, program.len() as usize).map_err(|_| Error::NotAProgram)
}

/// Copies a published program into a blank memory.
pub fn load(env: &Env, program: &BytesN<32>, memory: &mut Memory) -> Result<Image, Error> {
    let (image, data) = load_parts(env, program, memory)?;
    if image.data_len() > 0 {
        data.copy_into_slice(memory.data_mut(&image));
    }
    Ok(image)
}

/// The same, without its data.
pub fn load_code(env: &Env, program: &BytesN<32>, memory: &mut Memory) -> Result<Image, Error> {
    load_parts(env, program, memory).map(|(image, _)| image)
}

/// Copies the code of a program, and returns its data.
fn load_parts(env: &Env, program: &BytesN<32>, memory: &mut Memory) -> Result<(Image, Bytes), Error> {
    let file: Bytes = env
        .storage()
        .persistent()
        .get(&Key::Program(program.clone()))
        .ok_or(Error::ProgramNotFound)?;
    let image = read_header(&file)?;
    let data_start = (HEADER_LEN + image.code_len()) as u32;
    file.slice(HEADER_LEN as u32..data_start).copy_into_slice(memory.code_mut(&image));
    Ok((image, file.slice(data_start..)))
}

/// Copies an input into the arena and returns it as a slice.
pub fn load_input<'a>(input: &Bytes, space: &'a mut [u8; MAX_INPUT]) -> Result<&'a [u8], Error> {
    let space = space.get_mut(..input.len() as usize).ok_or(Error::InputTooLong)?;
    if !space.is_empty() {
        input.copy_into_slice(space);
    }
    Ok(space)
}

/// Runs both programs on `input`, entirely in this transaction.
pub fn compare(
    env: &Env,
    original: &BytesN<32>,
    rewrite: &BytesN<32>,
    input: &Bytes,
    max_steps: u32,
    memory_factor: u32,
) -> Result<Report, Error> {
    with_arena(|arena| {
        let Arena { memory, expected, input: space, .. } = arena;
        let bytes = load_input(input, space)?;
        let limits = Limits { original: max_steps, total: STEPS_PER_TRANSACTION, memory_factor };
        let report = |verdict: Verdict, original, rewrite, first_difference| Report {
            verdict: verdict.into(),
            difference: verdict.is_difference(),
            input: env.crypto().sha256(input).into(),
            original,
            rewrite,
            first_difference,
        };

        let image = load(env, original, memory)?;
        let mut machine = Machine::start(memory, &image, bytes);
        let no_answer = run_original(&mut machine, limits).map_err(|_| Error::NeedsTrial)?;
        let (state, pages) = (machine.state(), machine.pages_written());
        let original_answer = answer(env, &state, pages, machine.output());
        if let Some(verdict) = no_answer {
            return Ok(report(verdict, original_answer, Answer::nothing(env), None));
        }

        // The rewrite takes the place of the original, whose answer is put aside.
        let output = &mut expected[..machine.output_len()];
        output.copy_from_slice(machine.output());
        memory.unload(&image);
        let image = load(env, rewrite, memory)?;
        let mut machine = Machine::start(memory, &image, bytes);
        let original = Original { steps: state.steps, pages, exit_code: state.exit_code(), output };
        let verdict = run_rewrite(&mut machine, original, limits).map_err(|_| Error::NeedsTrial)?;
        let rewrite_answer = answer(env, &machine.state(), machine.pages_written(), machine.output());
        let first_difference = locate(verdict, output, machine.output());
        Ok(report(verdict, original_answer, rewrite_answer, first_difference))
    })
}

/// What a program answered, from its final state and its whole output.
pub fn answer(env: &Env, state: &State, pages: u32, output: &[u8]) -> Answer {
    let output = Bytes::from_slice(env, output);
    Answer {
        steps: state.steps,
        pages,
        exit_code: state.exit_code(),
        output_len: output.len(),
        output: env.crypto().sha256(&output).into(),
    }
}

/// Position of the first output byte that differs, for the verdicts where that means something.
pub fn locate(verdict: Verdict, original: &[u8], rewrite: &[u8]) -> Option<u32> {
    if verdict != Verdict::DifferentOutput {
        return None;
    }
    first_difference(original, rewrite).map(|position| position as u32)
}
