//! F-only bounded experiments; use E's public/private evaluator.
use plyrecall::{
    reference::{GraphGreedy, Kind, Reference, Review},
    research::{Cost, Policy},
};
use plyrecall_lab::{
    phase2::{
        self,
        fixtures::{Adjacent, Reach, Variable, scenario},
    },
    reference_environments::{Environment, Family},
    reference_external::ModelReference,
};
use serde_json::{Value, json};
use std::{
    env, fs,
    io::{self, Write},
    time::Instant,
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
// one factor at a time: scale, signed transfer, heterogeneity, additional cost, horizon.
const PROFILES: [(f64, i32, f64, u32, u32); 8] = [
    (1., 0, 0., 0, 604800),
    (0.55, 0, 0., 0, 604800),
    (1.6, 0, 0., 0, 604800),
    (1., -500000, 0., 0, 604800),
    (1., 500000, 0., 0, 604800),
    (1., 0, 0.8, 0, 604800),
    (1., 0, 0., 4, 604800),
    (1., 0, 0., 0, 604800),
];
const TRAIN: [u64; 4] = [81001, 81002, 81003, 81004];
const EVAL: [u64; 8] = [82001, 82002, 82003, 82004, 82005, 82006, 82007, 82008];
const TRAIN_POLICY: [u64; 4] = [938596357, 849382094, 199281023, 486986701];
const EVAL_POLICY: [u64; 8] = [
    715512093, 333800712, 100103902, 957194770, 649391556, 590509405, 830257173, 126741772,
];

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
        "fixed" | "leitner" | "random" | "round-robin" => vec![0.5, 0.125, 0.875],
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
    if let Some(k) = native(name) {
        Ok(Box::new(Reference::new(k, items, p, seed)?))
    } else {
        Ok(Box::new(ModelReference::new(name, items, p, python)?))
    }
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
fn outcome(o: phase2::Outcome, t: phase2::Timing) -> Value {
    let observations:Vec<_>=o.observations.iter().map(|x|json!({"action":x.action.0,"started":x.started,"completed":x.completed,"cost":cost(x.cost),"answers":x.answers.iter().map(|a|json!([a.knowledge.0,a.recalled])).collect::<Vec<_>>()})).collect();
    let successes = o.final_recall.iter().filter(|&&b| b).count();
    json!({"policy":o.policy.id,"learner":o.learner.id,"transfer":o.transfer.id,"opponent":o.opponent.id,"allocated":o.allocated,"study_time":o.actual.total().unwrap(),"actual_cost":cost(o.actual),"unused_budget":o.unused,"wait_time":o.waited,"interruption_time":o.interrupted,"elapsed_time":o.finished_at,"horizon":o.horizon,"probe_successes":successes,"probe_total":o.final_recall.len(),"final_recall":o.final_recall,"goal_recalled":o.goal_recalled,"goal_sizes":o.goal_sizes,"sampled_route":o.route,"weights":o.weights,"observations":observations,"decision_ns":t.decision_ns,"max_decision_ns":t.max_decision_ns,"decisions":t.decisions,"evaluator_ns":t.total_ns})
}
fn one(
    name: &str,
    p: f64,
    f: Family,
    profile: usize,
    seeds: (u64, u64),
    phase: &str,
    python: &str,
) -> Result<Value, String> {
    let (seed, policy_seed) = seeds;
    let (scale, transfer, heterogeneity, extra, horizon) = PROFILES[profile];
    let mut s = scenario("independent", 12, 240, horizon, true, false, true)?;
    for (i, a) in s.repertoire.actions.iter_mut().enumerate() {
        a.cost.minimum.accessibility += extra + (i as u32 % 3) * extra;
        a.cost.maximum.accessibility = a.cost.minimum.accessibility;
    }
    let start = Instant::now();
    let mut policy = create(name, s.repertoire.knowledge_count, p, policy_seed, python)?;
    let init = start.elapsed().as_nanos();
    let mut learner = Environment::new(
        f,
        s.repertoire.knowledge_count,
        scale,
        0.,
        heterogeneity,
        seed,
        false,
    )?
    .with_initial_recall(if profile == 7 { 0.2 } else { 1. })?;
    let (o, t) = phase2::run(
        &s,
        &mut *policy,
        phase2::Environment {
            learner: &mut learner,
            transfer: &Adjacent {
                items: s.repertoire.knowledge_count,
                effect: transfer,
            },
            opponent: &Reach(0),
            cost: &Variable,
        },
        seed,
    )?;
    if o.actual.total().unwrap() + o.unused != s.budget
        || o.final_recall.len() != s.repertoire.knowledge_count as usize
    {
        return Err("accounting invariant".into());
    }
    Ok(
        json!({"phase":phase,"algorithm":name,"parameter":p,"family":f.name(),"profile":profile,"seed":seed,"policy_seed":policy_seed,"initialization_ns":init,"result":outcome(o,t)}),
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
                for (seed, ps) in TRAIN.into_iter().zip(TRAIN_POLICY) {
                    match one(name, p, f, 0, (seed, ps), "development", python) {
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
                    for (seed, ps) in EVAL.into_iter().zip(EVAL_POLICY) {
                        match one(name, p, f, profile, (seed, ps), label, python) {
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
// Linux process-tree RSS. Shared pages may be counted more than once.
fn rss(pid: u32) -> u64 {
    let own = fs::read_to_string(format!("/proc/{pid}/status"))
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|x| x.starts_with("VmRSS:"))
                .and_then(|x| x.split_whitespace().nth(1))
                .and_then(|x| x.parse::<u64>().ok())
        })
        .unwrap_or(0);
    let children =
        fs::read_to_string(format!("/proc/{pid}/task/{pid}/children")).unwrap_or_default();
    own + children
        .split_whitespace()
        .filter_map(|x| x.parse::<u32>().ok())
        .map(rss)
        .sum::<u64>()
}
fn bench(name: &str, python: &str, n: u32) -> Result<(), String> {
    let p = candidates(name)[0];
    let ids: Vec<u32> = (0..n).collect();
    let available: Vec<_> = ids.iter().map(|&i| (i, 10)).collect();
    let mut update = vec![];
    let mut select = vec![];
    let before = rss(std::process::id());
    let start = Instant::now();
    let (init, state, serialize, restore, bytes, current) = if let Some(k) = native(name) {
        let mut r = Reference::new(k, n, p, 123)?;
        let init = start.elapsed().as_nanos();
        for j in 0..100u32 {
            let o = Review {
                item: j % n,
                at: j * 86400,
                duration: 8,
                recalled: j % 3 != 0,
            };
            let t = Instant::now();
            r.update(o)?;
            update.push(t.elapsed().as_nanos());
            let t = Instant::now();
            std::hint::black_box(r.select(o.at + 8, &available)?);
            select.push(t.elapsed().as_nanos());
        }
        let current = rss(std::process::id());
        let state = r.state_bytes();
        let t = Instant::now();
        let data = serde_json::to_vec(&r).map_err(|e| e.to_string())?;
        let serialize = t.elapsed().as_nanos();
        let t = Instant::now();
        let restored: Reference = serde_json::from_slice(&data).map_err(|e| e.to_string())?;
        let restore = t.elapsed().as_nanos();
        if r.select(100 * 86400, &available)? != restored.select(100 * 86400, &available)? {
            return Err("restored decision mismatch".into());
        }
        (init, state, serialize, restore, data.len(), current)
    } else {
        let mut r = ModelReference::new(name, n, p, python)?;
        let init = start.elapsed().as_nanos();
        for j in 0..100u32 {
            let at = j * 86400;
            let t = Instant::now();
            r.update(j % n, at, at + 8, j % 3 != 0)?;
            update.push(t.elapsed().as_nanos());
            let t = Instant::now();
            std::hint::black_box(r.select(at + 8, &ids)?);
            select.push(t.elapsed().as_nanos());
        }
        let current = rss(std::process::id());
        let state = r.nominal_state_bytes();
        let t = Instant::now();
        let data = r.serialize()?;
        let serialize = t.elapsed().as_nanos();
        let t = Instant::now();
        let mut restored = ModelReference::restore(&data, python)?;
        let restore = t.elapsed().as_nanos();
        if r.select(100 * 86400, &ids)? != restored.select(100 * 86400, &ids)? {
            return Err("restored decision mismatch".into());
        }
        r.update(0, 100 * 86400, 100 * 86400 + 8, true)?;
        restored.update(0, 100 * 86400, 100 * 86400 + 8, true)?;
        if r.serialize()? != restored.serialize()? {
            return Err("restored model update mismatch".into());
        }
        (init, state, serialize, restore, data.len(), current)
    };
    emit(
        json!({"algorithm":name,"items":n,"initialization_ns":init,"selection_ns":select,"update_ns":update,"nominal_state_bytes":state,"nominal_bytes_per_item":state as f64/f64::from(n),"serialized_bytes":bytes,"serialization_ns":serialize,"restoration_ns":restore,"process_tree_rss_before_kib":before,"process_tree_rss_after_updates_kib":current,"note":"native nominal allocation exact for Vec; external nominal excludes dynamic JSON heaps; RSS includes harness and interpreter, shared pages can be double counted"}),
    );
    Ok(())
}
fn graphs() -> Result<(), String> {
    for topology in ["linear", "branching", "transposed"] {
        let s = scenario(topology, 8, 240, 604800, true, false, true)?;
        for f in FAMILIES {
            for seed in EVAL {
                for effect in [-500000, 0, 500000] {
                    for aware in [false, true] {
                        for reach in [0, 2] {
                            let mut learner = Environment::new(
                                f,
                                s.repertoire.knowledge_count,
                                1.,
                                0.,
                                0.5,
                                seed,
                                false,
                            )?;
                            let (o, t) = phase2::run(
                                &s,
                                &mut GraphGreedy(aware),
                                phase2::Environment {
                                    learner: &mut learner,
                                    transfer: &Adjacent {
                                        items: s.repertoire.knowledge_count,
                                        effect,
                                    },
                                    opponent: &Reach(reach),
                                    cost: &Variable,
                                },
                                seed,
                            )?;
                            if o.actual.total().unwrap() + o.unused != s.budget {
                                return Err("graph cost mismatch".into());
                            }
                            emit(
                                json!({"topology":topology,"family":f.name(),"seed":seed,"effect":effect,"graph_aware":aware,"reach":reach,"result":outcome(o,t)}),
                            );
                        }
                    }
                }
            }
        }
    }
    Ok(())
}
fn main() -> Result<(), String> {
    let a: Vec<String> = env::args().skip(1).collect();
    match a.first().map(String::as_str) {
        Some("matrix") if a.len() >= 3 => matrix(&a[2..], &a[1]),
        Some("bench") if a.len() == 4 => {
            bench(&a[2], &a[1], a[3].parse().map_err(|_| "bad extent")?)
        }
        Some("graph") => graphs(),
        _ => Err(
            "usage: reference-study matrix PYTHON POLICY... | bench PYTHON POLICY N | graph".into(),
        ),
    }
}
