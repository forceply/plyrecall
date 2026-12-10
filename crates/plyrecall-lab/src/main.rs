use plyrecall_lab::simulation::{Baseline, Config, SyntheticCost, SyntheticLearner, simulate};
use std::io::{self, Write};

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() == 3 && args[1] == "oracle" {
        let instance: plyrecall_lab::oracle::Instance =
            serde_json::from_str(&std::fs::read_to_string(&args[2])?)?;
        println!("{}", serde_json::to_string(&instance.solve(4_000_000)?)?);
        return Ok(());
    }
    if args.len() == 5 && args[1] == "external-smoke" {
        use plyrecall_lab::external::{Bridge, ExternalLearner, ExternalPolicy};
        let config: Config = serde_json::from_str(&std::fs::read_to_string(&args[2])?)?;
        config.validate()?;
        let mut learner = ExternalLearner::new(
            Bridge::launch(&args[3], &[&args[4], "learner"])?,
            "external-fixture".into(),
            config.items,
        )?;
        let mut policy = ExternalPolicy::new(
            Bridge::launch(&args[3], &[&args[4], "policy"])?,
            "external-fixture-policy".into(),
        );
        let external = simulate(&config, 42, &mut learner, &mut policy, &SyntheticCost)?;
        let native = simulate(
            &config,
            42,
            &mut SyntheticLearner::new(config.items, 0),
            &mut Baseline(true),
            &SyntheticCost,
        )?;
        if external.observations != native.observations
            || external.probe_successes != native.probe_successes
            || external.expected_recall_sum != native.expected_recall_sum
        {
            return Err("external/native fixture mismatch".into());
        }
        println!("External fixture matched native observations and probes");
        return Ok(());
    }
    if args.len() != 5 {
        return Err("usage: plyrecall-lab CONFIG FIRST_SEED COUNT FAMILY".into());
    }
    let c: Config = serde_json::from_str(&std::fs::read_to_string(&args[1])?)?;
    c.validate()?;
    let first: u64 = args[2].parse()?;
    let count: u64 = args[3].parse()?;
    let family: u32 = args[4].parse()?;
    if count == 0 || count > 10_000 || family > 2 {
        return Err("invalid run bounds".into());
    }
    let end = first.checked_add(count).ok_or("seed overflow")?;
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());
    for seed in first..end {
        for rr in [false, true] {
            let r = simulate(
                &c,
                seed,
                &mut SyntheticLearner::new(c.items, family),
                &mut Baseline(rr),
                &SyntheticCost,
            )?;
            serde_json::to_writer(&mut out, &r)?;
            writeln!(out)?;
        }
    }
    out.flush()?;
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
