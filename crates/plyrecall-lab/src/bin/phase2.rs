//! Reproducible public engineering runner; no holdout or human claims.
use plyrecall::research::Cost;
use plyrecall_lab::phase2::{
    ExperimentOptions,
    fixtures::{scenario, trial_with_options},
};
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
    #[serde(default)]
    study_window_end: Option<u32>,
    #[serde(default)]
    secondary_horizons: Vec<u32>,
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
    if manifest.version != "phase2-fixture-v2" {
        return Err("manifest version".into());
    }
    let out = Path::new(&args[2]);
    fs::create_dir_all(out)?;
    let mut rows = BufWriter::new(fs::File::create(out.join("canonical.jsonl"))?);
    let mut timings = BufWriter::new(fs::File::create(out.join("timing.jsonl"))?);
    let mut failures = 0u64;
    for p in manifest.profiles {
        if p.count == 0 || p.count > 512 || p.family > 3 || p.reach > 2 {
            return Err("profile extent".into());
        }
        let init = Instant::now();
        let window = p.study_window_end.unwrap_or(p.horizon);
        let mut s = scenario(
            &p.topology,
            p.size,
            p.budget,
            window,
            p.variable,
            p.exposure,
            p.sessions,
        )?;
        s.horizon = p.horizon;
        let mut options = ExperimentOptions::for_scenario(&s);
        options.study_window_end = window;
        options.secondary_horizons = p.secondary_horizons.clone();
        options.policy_wall_limit = Some(std::time::Duration::from_secs(if p.size > 500 {
            300
        } else {
            60
        }));
        let scenario_init = init.elapsed().as_nanos();
        for seed in p.seed_start
            ..p.seed_start
                .checked_add(u64::from(p.count))
                .ok_or("seed overflow")?
        {
            for cycle in [false, true] {
                let init = Instant::now();
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    trial_with_options(&s, &options, cycle, p.family, p.transfer, p.reach, seed)
                }))
                .unwrap_or_else(|_| Err("native policy/evaluator panic".into()));
                let (r, t) = match result {
                    Ok(x) => x,
                    Err(error) => {
                        failures += 1;
                        let policy = if cycle {
                            "fixture-cycle"
                        } else {
                            "fixture-first"
                        };
                        let status = if error.contains("unsupported") {
                            "unsupported"
                        } else if error.contains("limit exceeded") {
                            "resource_limit"
                        } else {
                            "invalid_or_failed"
                        };
                        let row = json!({"profile":p.id,"seed":seed,"policy":policy,"status":status,"error":error});
                        writeln!(rows, "{row}")?;
                        writeln!(timings, "{row}")?;
                        continue;
                    }
                };
                let full = init.elapsed().as_nanos();
                let obs: Vec<_>=r.observations.iter().map(|o| json!({
                    "action":o.action.0,"start":o.started,"end":o.completed,"cost":cost(o.cost),
                    "answers":o.answers.iter().map(|a| json!([a.knowledge.0,a.recalled])).collect::<Vec<_>>()
                })).collect();
                let row = json!({"status":"ok","profile":p.id,"seed":seed,"policy":r.policy.id,"policy_version":r.policy.version,
                    "learner":r.learner.id,"learner_version":r.learner.version,"transfer":r.transfer.id,
                    "transfer_version":r.transfer.version,"opponent":r.opponent.id,"opponent_version":r.opponent.version,
                    "cost_model":r.cost_model.id,"cost_version":r.cost_model.version,
                    "allocated":r.allocated,"cost":cost(r.actual),"unused":r.unused,"waited":r.waited,
                    "interrupted":r.interrupted,"finished_at":r.finished_at,"horizon":r.horizon,
                    "study_window_end":r.study_window_end,"idle_after_study":r.idle_after_study,"stop_reason":format!("{:?}",r.stop_reason),
                    "secondary_assessments":r.secondary_assessments.iter().map(|a|json!({"horizon":a.horizon,"recall":a.recall})).collect::<Vec<_>>(),
                    "observations":obs,"final_recall":r.final_recall,
                    "required_knowledge":r.required_knowledge.iter().map(|k|k.0).collect::<Vec<_>>(),"required_recalled":r.required_recalled,
                    "goal_recalled":r.goal_recalled,
                    "goal_sizes":r.goal_sizes,"route":r.route,"weights":r.weights});
                writeln!(rows, "{row}")?;
                writeln!(
                    timings,
                    "{}",
                    json!({"profile":p.id,"seed":seed,"policy":r.policy.id,
                    "scenario_init_ns":scenario_init,"full_ns":full,"evaluator_ns":t.total_ns,
                    "evaluator_init_ns":t.initialization_ns,"decision_ns":t.decision_ns,
                    "max_decision_ns":t.max_decision_ns,"p50_decision_ns":t.p50_decision_ns,"p95_decision_ns":t.p95_decision_ns,"decisions":t.decisions})
                )?;
            }
        }
    }
    rows.flush()?;
    timings.flush()?;
    if failures > 0 {
        return Err(format!("{failures} explicit failed rows").into());
    }
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
