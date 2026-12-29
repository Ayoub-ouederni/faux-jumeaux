//! Programs: published once, known by the SHA-256 of their file, never changed.

use faux_jumeaux_machine::{
    duel, first_difference, Image, Limits, Machine, Memory, State, Verdict, HEADER_LEN,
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
    let file: Bytes = env
        .storage()
        .persistent()
        .get(&Key::Program(program.clone()))
        .ok_or(Error::ProgramNotFound)?;
    let image = read_header(&file)?;
    let data_start = (HEADER_LEN + image.code_len()) as u32;
    file.slice(HEADER_LEN as u32..data_start).copy_into_slice(memory.code_mut(&image));
    if image.data_len() > 0 {
        file.slice(data_start..).copy_into_slice(memory.data_mut(&image));
    }
    Ok(image)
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
) -> Result<Report, Error> {
    with_arena(|arena| {
        let Arena { original: original_memory, rewrite: rewrite_memory, input: space } = arena;
        let original_image = load(env, original, original_memory)?;
        let rewrite_image = load(env, rewrite, rewrite_memory)?;
        let bytes = load_input(input, space)?;

        let mut original = Machine::start(original_memory, &original_image, bytes);
        let mut rewrite = Machine::start(rewrite_memory, &rewrite_image, bytes);
        let limits = Limits { original: max_steps, total: STEPS_PER_TRANSACTION };
        let verdict =
            duel(&mut original, &mut rewrite, limits).map_err(|_| Error::NeedsTrial)?;

        Ok(Report {
            verdict: verdict.into(),
            difference: verdict.is_difference(),
            input: env.crypto().sha256(input).into(),
            original: answer(env, &original.state(), original.output()),
            rewrite: answer(env, &rewrite.state(), rewrite.output()),
            first_difference: locate(verdict, original.output(), rewrite.output()),
        })
    })
}

/// What a program answered, from its final state and its whole output.
pub fn answer(env: &Env, state: &State, output: &[u8]) -> Answer {
    let output = Bytes::from_slice(env, output);
    Answer {
        steps: state.steps,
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
