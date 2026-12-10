use plyrecall_lab::simulation::{Baseline, Config, SyntheticCost, SyntheticLearner, simulate};
use std::io::{self, Write};

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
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
