#![allow(dead_code)]

pub mod claims;

use std::cell::Cell;

use faux_jumeaux::{FauxJumeaux, FauxJumeauxClient, Terms};
use faux_jumeaux_machine::{call, HEADER_LEN, MAGIC};
use soroban_sdk::testutils::{Address as _, Ledger as _};
use soroban_sdk::token::{StellarAssetClient, TokenClient};
use soroban_sdk::xdr::ToXdr;
use soroban_sdk::{Address, Bytes, BytesN, Env, String};

pub const AMOUNT: i128 = 1_000_0000000;
pub const HUNTER_SHARE: u32 = 6_000;
/// Ledger at which the tests start.
pub const START: u32 = 100;
pub const CLAIM_WINDOW: u32 = 900;
/// Last ledger for claims in a pact accepted at once.
pub const DEADLINE: u32 = START + CLAIM_WINDOW;
pub const DELAY: u32 = 2;
pub const MAX_STEPS: u32 = 50_000_000;
pub const WINDOW: u32 = 1_000;

/// Everything a test needs: a contract, a funded client, an author, a hunter and a token.
pub struct World {
    pub env: Env,
    pub contract: FauxJumeauxClient<'static>,
    pub token: TokenClient<'static>,
    pub client: Address,
    pub author: Address,
    pub hunter: Address,
    pacts: Cell<u64>,
}

impl World {
    pub fn new() -> Self {
        Self::with(|env| env.register(FauxJumeaux, ()))
    }

    /// The same, with the compiled contract of this repository, which is also the one on the network:
    /// slower, but the costs are real. `node tools/build.mjs` checks that it matches the sources.
    pub fn compiled() -> Self {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../js/contract.wasm");
        let wasm = std::fs::read(path).expect("js/contract.wasm is part of the repository");
        Self::with(|env| env.register(wasm.as_slice(), ()))
    }

    fn with(register: impl FnOnce(&Env) -> Address) -> Self {
        let env = Env::default();
        env.mock_all_auths();
        env.ledger().set_sequence_number(START);
        let contract = FauxJumeauxClient::new(&env, &register(&env));
        let asset = env.register_stellar_asset_contract_v2(Address::generate(&env)).address();
        let client = Address::generate(&env);
        StellarAssetClient::new(&env, &asset).mint(&client, &(10 * AMOUNT));
        World {
            token: TokenClient::new(&env, &asset),
            author: Address::generate(&env),
            hunter: Address::generate(&env),
            contract,
            client,
            env,
            pacts: Cell::new(0),
        }
    }

    pub fn publish(&self, file: &[u8]) -> BytesN<32> {
        self.contract.publish(&Bytes::from_slice(&self.env, file))
    }

    pub fn terms(&self, original: &[u8], rewrite: &[u8]) -> Terms {
        Terms {
            client: self.client.clone(),
            author: self.author.clone(),
            token: self.token.address.clone(),
            amount: AMOUNT,
            hunter_share: HUNTER_SHARE,
            original: self.publish(original),
            rewrite: self.publish(rewrite),
            max_steps: MAX_STEPS,
            memory_factor: 0,
            claim_window: CLAIM_WINDOW,
            reveal_delay: DELAY,
            trial_window: WINDOW,
            bond: 0,
            contest_window: 0,
            about: String::from_str(&self.env, "test"),
        }
    }

    /// Proposes a pact under the next number, and returns this number.
    pub fn propose(&self, terms: &Terms) -> u64 {
        self.pacts.set(self.pacts.get() + 1);
        self.contract.propose(&self.pacts.get(), terms);
        self.pacts.get()
    }

    /// Proposes and accepts a pact.
    pub fn open(&self, original: &[u8], rewrite: &[u8]) -> u64 {
        let id = self.propose(&self.terms(original, rewrite));
        self.contract.accept(&id);
        id
    }

    pub fn salt(&self) -> BytesN<32> {
        BytesN::from_array(&self.env, &[7; 32])
    }

    pub fn bytes(&self, bytes: &[u8]) -> Bytes {
        Bytes::from_slice(&self.env, bytes)
    }

    /// Computes a commitment independently from the contract.
    pub fn commitment(&self, pact: u64, hunter: &Address, input: &[u8]) -> BytesN<32> {
        let mut preimage = self.bytes(b"faux-jumeaux/claim/1");
        preimage.append(&self.contract.address.clone().to_xdr(&self.env));
        preimage.extend_from_array(&pact.to_be_bytes());
        preimage.append(&hunter.clone().to_xdr(&self.env));
        preimage.extend_from_array(&[7; 32]);
        let hash = self.env.crypto().sha256(&self.bytes(input)).to_array();
        preimage.extend_from_array(&hash);
        self.env.crypto().sha256(&preimage).into()
    }

    pub fn commit(&self, pact: u64, hunter: &Address, input: &[u8]) {
        self.contract.commit(&pact, &self.commitment(pact, hunter, input));
    }

    pub fn wait(&self, ledgers: u32) {
        let now = self.env.ledger().sequence();
        self.env.ledger().set_sequence_number(now + ledgers);
    }

    pub fn give(&self, who: &Address, amount: i128) {
        self.token.transfer(&self.client, who, &amount);
    }

    /// Money held by the client, the author, the hunter and the contract.
    pub fn balances(&self) -> [i128; 4] {
        [&self.client, &self.author, &self.hunter, &self.contract.address]
            .map(|who| self.token.balance(who))
    }
}

/// Reads a program of `programs/built`.
pub fn built(name: &str) -> Vec<u8> {
    let path = format!("{}/../../programs/built/{name}.fj", env!("CARGO_MANIFEST_DIR"));
    std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

pub fn input(name: &str) -> Vec<u8> {
    let path = format!("{}/../../tests/inputs/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// A tiny assembler, enough for the programs of the tests.
pub mod asm {
    pub const A0: u32 = 10;
    pub const A1: u32 = 11;
    pub const T0: u32 = 5;
    pub const T1: u32 = 6;
    pub const T2: u32 = 7;
    pub const SP: u32 = 2;
    pub const A7: u32 = 17;

    pub fn addi(rd: u32, rs: u32, value: i32) -> u32 {
        (value as u32 & 0xfff) << 20 | rs << 15 | rd << 7 | 0x13
    }
    pub fn lui(rd: u32, value: u32) -> u32 {
        value & 0xffff_f000 | rd << 7 | 0x37
    }
    pub fn lbu(rd: u32, base: u32, offset: i32) -> u32 {
        (offset as u32 & 0xfff) << 20 | base << 15 | 4 << 12 | rd << 7 | 0x03
    }
    pub fn sw(value: u32, base: u32, offset: i32) -> u32 {
        let o = offset as u32;
        (o >> 5 & 0x7f) << 25 | value << 20 | base << 15 | 2 << 12 | (o & 31) << 7 | 0x23
    }
    /// Branch if not equal, `skip` instructions further (may be negative).
    pub fn bne(a: u32, b: u32, skip: i32) -> u32 {
        let o = (skip * 4) as u32;
        (o >> 12 & 1) << 31 | (o >> 5 & 63) << 25 | b << 20 | a << 15 | 1 << 12
            | (o >> 1 & 15) << 8 | (o >> 11 & 1) << 7 | 0x63
    }
    pub fn jump(skip: i32) -> u32 {
        let o = (skip * 4) as u32;
        (o >> 20 & 1) << 31 | (o >> 1 & 1023) << 21 | (o >> 11 & 1) << 20 | (o >> 12 & 255) << 12 | 0x6f
    }
    pub const ECALL: u32 = 0x73;
    pub const EBREAK: u32 = 0x10_0073;
}

pub fn program(code: &[u32]) -> Vec<u8> {
    program_with_data(code, &[])
}

/// The data goes to address `DATA`.
pub fn program_with_data(code: &[u32], data: &[u8]) -> Vec<u8> {
    let mut file = MAGIC.to_vec();
    for word in [code.len() as u32 * 4, DATA, data.len() as u32] {
        file.extend(word.to_le_bytes());
    }
    assert_eq!(file.len(), HEADER_LEN);
    file.extend(code.iter().flat_map(|word| word.to_le_bytes()));
    file.extend(data);
    file
}

/// Where the test programs keep the byte they read.
pub const DATA: u32 = 0x1000;

/// Reads one byte of input into memory, then runs `body` with that byte in `t0`; then writes the
/// byte found in memory and exits with code 0. Without a body, it is a one-byte echo.
pub fn echo_with(body: &[u32]) -> Vec<u8> {
    use asm::*;
    let mut code = vec![
        lui(A0, DATA),
        addi(A1, 0, 1),
        addi(A7, 0, call::READ as i32),
        ECALL,
        lui(A0, DATA),
        lbu(T0, A0, 0),
    ];
    code.extend(body);
    code.extend([
        lui(A0, DATA),
        sw(T0, A0, 0),
        addi(A1, 0, 1),
        addi(A7, 0, call::WRITE as i32),
        ECALL,
        addi(A0, 0, 0),
        addi(A7, 0, call::EXIT as i32),
        ECALL,
    ]);
    program(&code)
}

/// Where [`fill`] starts to write.
pub const FAR: u32 = 0x10_0000;

/// Writes to this many pages of 1 KB, a multiple of 4.
pub fn fill(pages: u32) -> [u32; 5] {
    use asm::*;
    assert_eq!(pages % 4, 0);
    [lui(T1, FAR), lui(T2, FAR + (pages << 10)), sw(T1, T1, 0), addi(T1, T1, 1024), bne(T1, T2, -2)]
}

/// The echo, except that on input 42 it does `then` first.
pub fn echo_but_on_42(then: &[u32]) -> Vec<u8> {
    use asm::*;
    let mut body = vec![addi(T1, 0, 42), bne(T0, T1, then.len() as i32 + 1)];
    body.extend(then);
    echo_with(&body)
}
