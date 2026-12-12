//! External Phase 2 bridge smoke, using same private evaluator as native policies.
use plyrecall::research::{Capabilities, Version};
use plyrecall_lab::{
    external::Bridge,
    phase2::{
        Environment, ExperimentOptions,
        fixtures::{Adjacent, First, Reach, Synthetic, Variable, scenario},
        run_with_options,
        wire::ExternalPolicy,
    },
};
fn smoke() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        return Err("usage: phase2-external PROGRAM SCRIPT [ARGS]".into());
    }
    let s = scenario("transposed", 6, 30, 70, true, true, true)?;
    let mut o = ExperimentOptions::for_scenario(&s);
    o.study_window_end = 50;
    o.secondary_horizons = vec![60, 100];
    let mut l = Synthetic::new(6, 1);
    let transfer = Adjacent {
        items: 6,
        effect: -50_000,
    };
    let reach = Reach(2);
    let cost = Variable;
    let native = run_with_options(
        &s,
        &o,
        &mut First(true),
        Environment {
            learner: &mut l,
            transfer: &transfer,
            opponent: &reach,
            cost: &cost,
        },
        9,
    )?
    .0;
    let refs: Vec<_> = args[2..].iter().map(String::as_str).collect();
    let bridge =
        Bridge::launch_with_initial_timeout(&args[1], &refs, std::time::Duration::from_secs(60))?;
    let mut external = ExternalPolicy::new(
        bridge,
        Version {
            id: "fixture-cycle",
            version: "1",
        },
        Capabilities::ALL,
    )?;
    let mut l = Synthetic::new(6, 1);
    let actual = run_with_options(
        &s,
        &o,
        &mut external,
        Environment {
            learner: &mut l,
            transfer: &transfer,
            opponent: &reach,
            cost: &cost,
        },
        9,
    )?
    .0;
    if actual != native {
        return Err("external/native mismatch".into());
    }
    println!("phase2 external/native parity");
    Ok(())
}
fn main() {
    if let Err(e) = smoke() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
