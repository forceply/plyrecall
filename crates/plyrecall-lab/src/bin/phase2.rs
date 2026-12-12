//! Reproducible public engineering runner; no holdout or human claims.
use plyrecall::research::Cost;
use plyrecall_lab::phase2::fixtures::{scenario, trial};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    fs,
    io::{BufWriter, Write},
    path::Path,
    time::Instant,
};
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Profile {
    id: String,
    topology: String,
    size: u32,
    budget: u32,
    horizon: u32,
    variable: bool,
    exposure: bool,
    sessions: bool,
    family: u8,
    transfer: i32,
    reach: u8,
    seed_start: u64,
    count: u32,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    version: String,
    profiles: Vec<Profile>,
}
fn cost(c: Cost) -> Value {
    json!([
        c.retrieval_or_exposure,
        c.navigation,
        c.entry,
        c.feedback,
        c.accessibility
    ])
}
fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 3 {
        return Err("usage: phase2 MANIFEST OUTPUT-DIR".into());
    }
    let manifest: Manifest = serde_json::from_str(&fs::read_to_string(&args[1])?)?;
    if manifest.version != "phase2-fixture-v1" {
        return Err("manifest version".into());
    }
    let out = Path::new(&args[2]);
    fs::create_dir_all(out)?;
    let mut rows = BufWriter::new(fs::File::create(out.join("canonical.jsonl"))?);
    let mut timings = BufWriter::new(fs::File::create(out.join("timing.jsonl"))?);
    for p in manifest.profiles {
        if p.count == 0 || p.count > 256 || p.family > 3 || p.reach > 2 {
            return Err("profile extent".into());
        }
        let init = Instant::now();
        let s = scenario(
            &p.topology,
            p.size,
            p.budget,
            p.horizon,
            p.variable,
            p.exposure,
            p.sessions,
        )?;
        let scenario_init = init.elapsed().as_nanos();
        for seed in p.seed_start
            ..p.seed_start
                .checked_add(u64::from(p.count))
                .ok_or("seed overflow")?
        {
            for cycle in [false, true] {
                let init = Instant::now();
                let (r, t) = trial(&s, cycle, p.family, p.transfer, p.reach, seed)?;
                let full = init.elapsed().as_nanos();
                let obs: Vec<_>=r.observations.iter().map(|o| json!({
                    "action":o.action.0,"start":o.started,"end":o.completed,"cost":cost(o.cost),
                    "answers":o.answers.iter().map(|a| json!([a.knowledge.0,a.recalled])).collect::<Vec<_>>()
                })).collect();
                let row = json!({"profile":p.id,"seed":seed,"policy":r.policy.id,"policy_version":r.policy.version,
                    "learner":r.learner.id,"learner_version":r.learner.version,"transfer":r.transfer.id,
                    "transfer_version":r.transfer.version,"opponent":r.opponent.id,"opponent_version":r.opponent.version,
                    "cost_model":r.cost_model.id,"cost_version":r.cost_model.version,
                    "allocated":r.allocated,"cost":cost(r.actual),"unused":r.unused,"waited":r.waited,
                    "interrupted":r.interrupted,"finished_at":r.finished_at,"horizon":r.horizon,
                    "observations":obs,"final_recall":r.final_recall,"goal_recalled":r.goal_recalled,
                    "goal_sizes":r.goal_sizes,"route":r.route,"weights":r.weights});
                writeln!(rows, "{row}")?;
                writeln!(
                    timings,
                    "{}",
                    json!({"profile":p.id,"seed":seed,"policy":r.policy.id,
                    "scenario_init_ns":scenario_init,"full_ns":full,"evaluator_ns":t.total_ns,
                    "evaluator_init_ns":t.initialization_ns,"decision_ns":t.decision_ns,
                    "max_decision_ns":t.max_decision_ns,"decisions":t.decisions})
                )?;
            }
        }
    }
    rows.flush()?;
    timings.flush()?;
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
