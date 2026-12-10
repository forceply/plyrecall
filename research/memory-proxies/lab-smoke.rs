//! B/D trusted bridge test only, fixed policy, no human-model qualification.
use plyrecall_lab::external::{Bridge, ExternalLearner};
use plyrecall_lab::simulation::{Baseline, Config, SyntheticCost, simulate};
use serde_json::json;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let c: Config = serde_json::from_str(&std::fs::read_to_string(&args[1])?)?;
    let mut results = Vec::new();
    for family in ["half_life_growth", "dual_trace", "null", "reverse"] {
        let run = || -> Result<_, String> {
            let mut learner = ExternalLearner::new(
                Bridge::launch("python3", &[&args[2], family])?, family.into(), c.items)?;
            simulate(&c, 42, &mut learner, &mut Baseline(true), &SyntheticCost)
                .map_err(str::to_string)
        };
        let a = run()?;
        let b = run()?;
        if a != b || a.study_time > c.budget || a.elapsed_time > c.horizon || a.review_count == 0 {
            return Err("external learner deterministic replay or budget failure".into());
        }
        results.push(json!({"family":family,"replay_equal":true,"study_time":a.study_time,
            "elapsed_time":a.elapsed_time,"review_count":a.review_count,
            "expected_recall_sum":a.expected_recall_sum,"probe_total":a.probe_total,
            "qualification":"trusted interoperability only"}));
    }
    println!("{}", serde_json::to_string_pretty(&results)?);
    Ok(())
}
