use plyrecall_lab::{
    external::{Bridge, ExternalPolicy},
    graph,
    reference::{Environment, Family, GraphGreedy, Kind, Reference},
    simulation::{self, Config, CostBounds, Observation, Policy, PublicView, ReviewCost},
};
use serde_json::{Value, json};
use std::{
    env,
    io::{self, Write},
    time::{Duration, Instant},
};

const POLICIES: [&str; 13] = [
    "random",
    "sequential",
    "round-robin",
    "fixed",
    "leitner",
    "sm2",
    "hlr",
    "bayesian",
    "greedy",
    "fsrs6-floor",
    "fsrs6-round",
    "fsrs7",
    "ebisu",
];
const FAMILIES: [Family; 8] = [
    Family::Exponential,
    Family::Power,
    Family::Dual,
    Family::FsrsInspired,
    Family::Mastery,
    Family::Retrieval,
    Family::Recovery,
    Family::Null,
];
const PROFILES: [(f64, f64, f64, u32); 3] =
    [(1., 0., 0., 0), (0.55, -0.25, 0.8, 2), (1.6, 0.25, 0.8, 1)];
const TRAIN: [u64; 4] = [81001, 81002, 81003, 81004];
const EVAL: [u64; 8] = [82001, 82002, 82003, 82004, 82005, 82006, 82007, 82008];

fn native(name: &str) -> Option<Kind> {
    Some(match name {
        "random" => Kind::Random,
        "sequential" => Kind::Sequential,
        "round-robin" => Kind::RoundRobin,
        "fixed" => Kind::Fixed,
        "leitner" => Kind::Leitner,
        "sm2" => Kind::Sm2,
        "hlr" => Kind::Hlr,
        "bayesian" => Kind::Bayesian,
        "greedy" => Kind::Greedy,
        _ => return None,
    })
}
fn candidates(name: &str) -> Vec<f64> {
    match name {
        "fixed" | "leitner" => vec![0.5, 0.125, 0.875],
        "hlr" | "bayesian" | "greedy" | "fsrs6-floor" | "fsrs6-round" | "fsrs7" | "ebisu" => {
            vec![0.9, 0.75, 0.97]
        }
        _ => vec![0.5],
    }
}
fn create(
    name: &str,
    items: u32,
    p: f64,
    seed: u64,
    python: &str,
) -> Result<Box<dyn Policy>, String> {
    if let Some(kind) = native(name) {
        return Ok(Box::new(Reference::new(kind, items, p, seed)?));
    }
    let parameter = p.to_string();
    let (program, args) = if name == "ebisu" {
        (
            python,
            vec!["research/baselines/ebisu_policy.py", parameter.as_str()],
        )
    } else {
        let mode = match name {
            "fsrs6-floor" => "6-floor",
            "fsrs6-round" => "6-round",
            "fsrs7" => "7",
            _ => return Err("unknown policy".into()),
        };
        (
            "node",
            vec!["research/baselines/fsrs.mjs", mode, parameter.as_str()],
        )
    };
    let bridge = Bridge::launch_with_initial_timeout(program, &args, Duration::from_secs(30))?;
    Ok(Box::new(ExternalPolicy::new(bridge, name.into())))
}
struct VariableCost(u32);
impl ReviewCost for VariableCost {
    fn bounds(&self, c: &Config, item: u32) -> CostBounds {
        let base = c.navigation + c.entry + c.feedback + c.accessibility + 1 + (item % 3) * self.0;
        CostBounds {
            minimum: base,
            maximum: base + 2 + 2 * self.0,
        }
    }
    fn duration(&self, c: &Config, seed: u64, item: u32, attempt: u32) -> u32 {
        let b = self.bounds(c, item);
        b.minimum
            + (simulation::draw(seed, 2, item, attempt) % u64::from(b.maximum - b.minimum + 1))
                as u32
    }
}
fn one(
    name: &str,
    p: f64,
    f: Family,
    profile: usize,
    seed: u64,
    phase: &str,
    python: &str,
) -> Result<Value, String> {
    let (scale, transfer, heterogeneity, cost) = PROFILES[profile];
    let c = Config {
        items: 12,
        horizon: 7 * 86400,
        budget: 240,
        navigation: 2,
        entry: 2,
        feedback: 2,
        accessibility: cost,
        interruption_every: 5,
        interruption_duration: 120,
    };
    let start = Instant::now();
    let mut policy = create(name, c.items, p, seed + 1_000_000, python)?;
    let init = start.elapsed().as_nanos();
    let mut learner = Environment::new(f, c.items, scale, transfer, heterogeneity, seed, true)?;
    let start = Instant::now();
    let row = simulation::simulate(&c, seed, &mut learner, &mut *policy, &VariableCost(cost))
        .map_err(str::to_string)?;
    let time = start.elapsed().as_nanos();
    if row.study_time + row.unused_budget != c.budget
        || row.probe_total != c.items
        || row.elapsed_time > c.horizon
    {
        return Err("accounting invariant".into());
    }
    Ok(
        json!({"phase":phase,"algorithm":name,"parameter":p,"family":f.name(),"profile":profile,"seed":seed,"policy_seed":seed+1_000_000,"initialization_ns":init,"simulation_ns":time,"result":row}),
    )
}
fn emit(row: Value) {
    println!("{}", row);
    io::stdout().flush().unwrap();
}
fn matrix(names: &[String], python: &str) -> Result<(), String> {
    let mut errors = 0;
    for name in names {
        if !POLICIES.contains(&name.as_str()) {
            return Err("unknown policy".into());
        }
        let params = candidates(name);
        let mut scores = vec![0u64; params.len()];
        let mut valid = vec![true; params.len()];
        for (j, &p) in params.iter().enumerate() {
            for f in [Family::Exponential, Family::Mastery, Family::Recovery] {
                for seed in TRAIN {
                    match one(name, p, f, 0, seed, "development", python) {
                        Ok(row) => {
                            scores[j] += row["result"]["probe_successes"].as_u64().unwrap();
                            emit(row);
                        }
                        Err(e) => {
                            errors += 1;
                            valid[j] = false;
                            emit(
                                json!({"phase":"development","algorithm":name,"parameter":p,"family":f.name(),"profile":0,"seed":seed,"error":e}),
                            );
                        }
                    }
                }
            }
        }
        let best = (0..params.len())
            .filter(|&i| valid[i])
            .max_by_key(|&i| (scores[i], std::cmp::Reverse(i)))
            .unwrap_or(0);
        emit(
            json!({"phase":"selection","algorithm":name,"parameters":params,"scores":scores,"valid":valid,"default":params[0],"selected":params[best],"training_budget_trials":3,"actual_trials":params.len(),"selection_metric":"sum of sampled delayed recalls; first parameter breaks ties"}),
        );
        for (label, p) in [("default", params[0]), ("tuned", params[best])] {
            for f in FAMILIES {
                for profile in 0..PROFILES.len() {
                    for seed in EVAL {
                        match one(name, p, f, profile, seed, label, python) {
                            Ok(row) => emit(row),
                            Err(e) => {
                                errors += 1;
                                emit(
                                    json!({"phase":label,"algorithm":name,"parameter":p,"family":f.name(),"profile":profile,"seed":seed,"error":e}),
                                );
                            }
                        }
                    }
                }
            }
        }
    }
    if errors > 0 {
        Err(format!("{errors} failed rows"))
    } else {
        Ok(())
    }
}
fn bench(name: &str, python: &str) -> Result<(), String> {
    let p = candidates(name)[0];
    for n in if native(name).is_some() {
        vec![1000, 10000, 100000]
    } else {
        vec![1000, 10000]
    } {
        let ids: Vec<u32> = (0..n).collect();
        let bounds = vec![
            CostBounds {
                minimum: 8,
                maximum: 10
            };
            n as usize
        ];
        let mut history = vec![];
        let mut update = vec![];
        let mut select = vec![];
        let start = Instant::now();
        let mut policy = create(name, n, p, 123, python)?;
        let init = start.elapsed().as_nanos();
        for j in 0..100u32 {
            let now = j * 86400;
            let t = Instant::now();
            policy.choose(PublicView {
                now,
                horizon: 10_000_000,
                remaining_budget: 2000,
                items: n,
                history: &history,
                review_cost_bounds: &bounds,
                available_items: &ids,
            })?;
            select.push(t.elapsed().as_nanos());
            history.push(Observation {
                item: j % n,
                at: now,
                duration: 8,
                recalled: j % 3 != 0,
            });
            let t = Instant::now();
            policy.choose(PublicView {
                now,
                horizon: 10_000_000,
                remaining_budget: 2000,
                items: n,
                history: &history,
                review_cost_bounds: &bounds,
                available_items: &ids,
            })?;
            update.push(t.elapsed().as_nanos());
        }
        let mut native_state = None;
        if let Some(k) = native(name) {
            let mut r = Reference::new(k, n, p, 123)?;
            for &o in &history {
                r.update(o)?;
            }
            let state_bytes = r.state_bytes();
            let t = Instant::now();
            let data = serde_json::to_vec(&r).map_err(|e| e.to_string())?;
            let serialize = t.elapsed().as_nanos();
            let t = Instant::now();
            let restored: Reference = serde_json::from_slice(&data).map_err(|e| e.to_string())?;
            let restore = t.elapsed().as_nanos();
            let mut r2 = restored;
            let view = || PublicView {
                now: 100 * 86400,
                horizon: 10_000_000,
                remaining_budget: 2000,
                items: n,
                history: &history,
                review_cost_bounds: &bounds,
                available_items: &ids,
            };
            if r.choose(view())? != r2.choose(view())? {
                return Err("restored decision mismatch".into());
            }
            let t = Instant::now();
            for &o in &history {
                let mut new = Reference::new(k, 1, p, 123)?;
                new.update(Observation { item: 0, ..o })?;
            }
            let isolated_with_init = t.elapsed().as_nanos();
            native_state = Some(
                json!({"state_bytes":state_bytes,"bytes_per_item":state_bytes as f64/f64::from(n),"serialized_bytes":data.len(),"serialize_ns":serialize,"restore_ns":restore,"100_single_item_updates_including_init_ns":isolated_with_init}),
            );
        }
        emit(
            json!({"algorithm":name,"items":n,"initialization_ns":init,"selection_ns":select,"update_and_selection_ns":update,"native_state":native_state,"external_state":"external adapters replay history; no internal snapshot; 1MiB bridge limit"}),
        );
    }
    Ok(())
}
fn graphs() -> Result<(), String> {
    let mut s: graph::Scenario =
        serde_json::from_str(include_str!("../../../../research/lab/graph-smoke.json"))
            .map_err(|e| e.to_string())?;
    s.horizon = 7 * 86400;
    s.budget = 50;
    for f in FAMILIES {
        for seed in EVAL {
            for transfer in [-0.25, 0., 0.25] {
                for aware in [false, true] {
                    let mut e = Environment::new(f, s.credits, 1., transfer, 0.5, seed, false)?;
                    let mut policy = GraphGreedy(aware);
                    let adjacent = graph::AdjacentTransfer(s.credits);
                    let none = graph::NoTransfer;
                    let t: &dyn graph::Transfer = if transfer == 0. { &none } else { &adjacent };
                    let row = graph::simulate(&s, seed, &mut e, &mut policy, t)?;
                    if row.study_time + row.unused_budget != s.budget {
                        return Err("graph cost mismatch".into());
                    }
                    emit(
                        json!({"family":f.name(),"transfer_strength":transfer,"graph_aware":aware,"result":row}),
                    );
                }
            }
        }
    }
    Ok(())
}
fn main() -> Result<(), String> {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("matrix") if args.len() >= 3 => matrix(&args[2..], &args[1]),
        Some("bench") if args.len() == 3 => bench(&args[2], &args[1]),
        Some("graph") => graphs(),
        _ => Err(
            "usage: reference-study matrix PYTHON POLICY... | bench PYTHON POLICY | graph".into(),
        ),
    }
}
