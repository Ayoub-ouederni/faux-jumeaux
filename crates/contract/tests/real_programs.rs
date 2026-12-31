//! The real giflib and its real Rust port, inside the compiled contract, at the real price.

mod common;

use common::{built, input, World, DELAY};
use faux_jumeaux::{Stage, Verdict, STEPS_PER_TRANSACTION};

/// Limit of the network for one transaction.
const NETWORK_LIMIT: u64 = 400_000_000;

struct Cost {
    instructions: u64,
    steps: u32,
}

/// Runs a duel in the compiled contract, checks the verdict and returns what it cost.
fn duel(world: &World, original: &str, rewrite: &str, bytes: &[u8], expected: Verdict) -> Cost {
    let (a, b) = (world.publish(&built(original)), world.publish(&built(rewrite)));
    let mut budget = world.env.cost_estimate().budget();
    budget.reset_unlimited();
    let report = world.contract.duel(&a, &b, &world.bytes(bytes), &STEPS_PER_TRANSACTION, &0);
    assert_eq!(report.verdict, expected, "{original} against {rewrite}");
    let instructions = budget.cpu_instruction_cost();
    let steps = report.original.steps + report.rewrite.steps;
    println!(
        "{original:>17} / {rewrite:<17} {steps:>8} steps {:>6.1} M instructions, {:>4} per step, {:.1} MB  {:?}",
        instructions as f64 / 1e6,
        instructions / steps.max(1) as u64,
        budget.memory_bytes_cost() as f64 / 1e6,
        report.verdict,
    );
    Cost { instructions, steps }
}

#[test]
fn official_riscv_tests() {
    let world = World::compiled();
    world.env.cost_estimate().disable_resource_limits();
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../programs/built/riscv-tests");
    let mut names: Vec<_> = std::fs::read_dir(folder)
        .expect("programs/built/riscv-tests")
        .map(|entry| entry.unwrap().file_name().into_string().unwrap().replace(".fj", ""))
        .collect();
    names.sort();
    let mut passed = 0;
    for name in &names {
        let program = world.publish(&built(&format!("riscv-tests/{name}")));
        let report = world.contract.duel(&program, &program, &world.bytes(&[]), &1_000_000, &0);
        if name == "rv32ui-fence_i" {
            // This one rewrites its own code, which this machine forbids on purpose.
            assert_eq!(report.verdict, Verdict::OriginalCrashed);
        } else {
            assert_eq!((report.verdict, report.original.exit_code), (Verdict::Same, 0), "{name}");
            passed += 1;
        }
    }
    println!("{passed} of {} passed", names.len());
    assert_eq!((passed, names.len()), (50, 51));
}

#[test]
fn rectangles() {
    let world = World::compiled();
    let (inside, overhang) = (input("rectangle-inside.bin"), input("rectangle-overhang.bin"));
    duel(&world, "drawing-original", "drawing-published", &inside, Verdict::Same);
    duel(&world, "drawing-original", "drawing-published", &overhang, Verdict::DifferentOutput);
    let cost = duel(&world, "drawing-original", "drawing-fixed", &overhang, Verdict::Same);
    assert!(cost.instructions < 10_000_000);
}

#[test]
fn images() {
    let world = World::compiled();
    world.env.cost_estimate().disable_resource_limits();
    for name in ["treescap.gif", "gifgrid.gif", "x-trans.gif"] {
        for rewrite in ["gif-published", "gif-fixed"] {
            let cost = duel(&world, "gif-original", rewrite, &input(name), Verdict::Same);
            assert!(cost.instructions < NETWORK_LIMIT * 9 / 10);
            assert!(cost.instructions / (cost.steps as u64) < 340, "the machine became expensive");
        }
    }
    let strange = input("strange-version.gif");
    duel(&world, "gif-original", "gif-published", &strange, Verdict::DifferentOutput);
    duel(&world, "gif-original", "gif-fixed", &strange, Verdict::Same);
}

/// Prints prices without judging them, to compare two ways of writing the core.
#[test]
#[ignore = "a measurement, not a check"]
fn price() {
    let world = World::compiled();
    world.env.cost_estimate().disable_resource_limits();
    for name in ["treescap.gif", "gifgrid.gif", "x-trans.gif"] {
        duel(&world, "gif-original", "gif-fixed", &input(name), Verdict::Same);
    }
}

#[test]
fn deliberate_differences_are_out_of_the_comparison() {
    let world = World::compiled();
    duel(&world, "gif-original", "gif-fixed", &input("zero-width.gif"), Verdict::OutOfScope);
    duel(&world, "gif-original", "gif-fixed", &input("too-many-pixels.gif"), Verdict::OutOfScope);
    duel(&world, "gif-original", "gif-fixed", &input("background-outside-palette.gif"), Verdict::Same);
}

#[test]
fn a_whole_claim_fits_in_a_transaction() {
    let world = World::compiled();
    let pact = world.open(&built("gif-original"), &built("gif-published"));
    let bytes = input("x-trans.gif");
    world.commit(pact, &world.hunter, &bytes);
    world.wait(DELAY);
    let report = world.contract.reveal(&pact, &world.hunter, &world.salt(), &world.bytes(&bytes));
    assert_eq!(report.verdict, Verdict::Same);
    let used = world.env.cost_estimate().resources();
    println!("{used:?}");
    assert!((used.instructions as u64) < NETWORK_LIMIT * 9 / 10);
}

/// A 320x200 picture, 2.6 times too large for one transaction, step by step within the real limits.
#[test]
fn a_large_picture_fits_in_a_trial() {
    let world = World::compiled();
    let pact = world.open(&built("gif-original"), &built("gif-published"));
    let bytes = input("porsche.gif");
    world.commit(pact, &world.hunter, &bytes);
    world.wait(DELAY);
    let trial = world.contract.trial_open(&pact, &world.hunter, &world.salt(), &world.bytes(&bytes));
    print_resources(&world, "open");
    loop {
        let stage = world.contract.trial_step(&pact, &trial, &STEPS_PER_TRANSACTION).stage;
        print_resources(&world, "step");
        if let Stage::Ruled(report) = stage {
            println!("{report:?}");
            assert_eq!(report.verdict, Verdict::Same);
            break;
        }
    }
}

fn print_resources(world: &World, what: &str) {
    let used = world.env.cost_estimate().resources();
    println!(
        "{what}: {:.1} M instructions, {:.1} MB, {} entries read, {} written, {} bytes written, fee {:.4} XLM",
        used.instructions as f64 / 1e6,
        used.mem_bytes as f64 / 1e6,
        used.memory_read_entries + used.disk_read_entries,
        used.write_entries,
        used.write_bytes,
        world.env.cost_estimate().fee().total as f64 / 1e7,
    );
}
