//! F resource extension: repeat updates and full graph decisions, no outcome tuning.
use plyrecall::{
    reference::{GraphGreedy, Kind, Reference, Review},
    research::{ActionId, Answer, Observation, Policy, PublicView},
};
use plyrecall_lab::{phase2::fixtures::scenario, reference_external::ModelReference};
use serde_json::json;
use std::{env, time::Instant};

fn graph(n: u32, topology: &str, aware: bool) -> Result<(), String> {
    let fixture = scenario(topology, n, 10000, 604800, true, false, false)?;
    let r = &fixture.repertoire;
    let ids: Vec<_> = (0..r.actions.len()).map(|i| ActionId(i as u32)).collect();
    let mut history = Vec::new();
    let t = Instant::now();
    let mut policy = GraphGreedy(aware);
    let init = t.elapsed().as_nanos();
    let mut choice_ns = vec![];
    let mut reconstruction_ns = vec![];
    for j in 0..100u32 {
        let now = j * 300;
        let view = || PublicView {
            repertoire: r,
            available: &ids,
            history: &history,
            now,
            remaining_budget: 10000 - j * 8,
            horizon: 604800,
            session_remaining: 604800 - now,
        };
        let t = Instant::now();
        let d = policy.choose(view())?;
        choice_ns.push(t.elapsed().as_nanos());
        // Stateless policy: restore from its configuration and the identical public history.
        let t = Instant::now();
        let snapshot = serde_json::to_vec(&aware).map_err(|e| e.to_string())?;
        let mut restored =
            GraphGreedy(serde_json::from_slice(&snapshot).map_err(|e| e.to_string())?);
        let other = restored.choose(view())?;
        reconstruction_ns.push(t.elapsed().as_nanos());
        if d != other {
            return Err("graph restored decision mismatch".into());
        }
        let action = ids[j as usize % ids.len()];
        let a = &r.actions[action.index()];
        history.push(Observation {
            action,
            started: now,
            completed: now + 8,
            cost: a.cost.maximum,
            answers: r.paths[a.path.index()]
                .knowledge
                .iter()
                .map(|&knowledge| Answer {
                    knowledge,
                    recalled: Some(j % 3 != 0),
                })
                .collect(),
        });
    }
    // Vec payload allocated per choose, excluding allocator overhead and borrowed view.
    let scratch = n as usize
        * (std::mem::size_of::<Option<u32>>()
            + std::mem::size_of::<bool>()
            + std::mem::size_of::<f64>())
        + ids.len() * std::mem::size_of::<Option<u32>>();
    println!(
        "{}",
        json!({"kind":"graph","aware":aware,"topology":topology,"items":n,"actions":ids.len(),"initialization_ns":init,"decision_ns":choice_ns,"restore_and_decide_ns":reconstruction_ns,"persistent_policy_bytes":std::mem::size_of::<GraphGreedy>(),"nominal_scratch_bytes":scratch,"snapshot_bytes":serde_json::to_vec(&aware).unwrap().len(),"note":"history replay integrated in decision; history/repertoire borrowed, not included; /usr/bin/time peak RSS includes fixture and harness"})
    );
    Ok(())
}

fn warm(name: &str, python: &str, n: u32) -> Result<(), String> {
    let kind = match name {
        "random" => Some(Kind::Random),
        "sequential" => Some(Kind::Sequential),
        "round-robin" => Some(Kind::RoundRobin),
        "fixed" => Some(Kind::Fixed),
        "leitner" => Some(Kind::Leitner),
        "sm2" => Some(Kind::Sm2),
        "hlr" => Some(Kind::Hlr),
        "bayesian" => Some(Kind::Bayesian),
        "greedy" => Some(Kind::Greedy),
        _ => None,
    };
    let mut timings = vec![];
    if let Some(k) = kind {
        let mut r = Reference::new(
            k,
            n,
            if matches!(k, Kind::Hlr | Kind::Bayesian | Kind::Greedy) {
                0.9
            } else {
                0.5
            },
            123,
        )?;
        for j in 0..110u32 {
            let t = Instant::now();
            r.update(Review {
                item: j % 10,
                at: j * 86400,
                duration: 8,
                recalled: j % 3 != 0,
            })?;
            if j >= 10 {
                timings.push(t.elapsed().as_nanos())
            }
        }
    } else {
        let mut r = ModelReference::new(name, n, 0.9, python)?;
        for j in 0..110u32 {
            let at = j * 86400;
            let t = Instant::now();
            r.update(j % 10, at, at + 8, j % 3 != 0)?;
            if j >= 10 {
                timings.push(t.elapsed().as_nanos())
            }
        }
    }
    println!(
        "{}",
        json!({"kind":"warm-update","algorithm":name,"items":n,"update_ns":timings,"note":"100 repeat observations on ten initialized items, including failures; upstream process IPC included; no claim of dense-state memory"})
    );
    Ok(())
}
fn main() -> Result<(), String> {
    let a: Vec<_> = env::args().skip(1).collect();
    match a.first().map(String::as_str) {
        Some("graph") if a.len() == 4 => graph(
            a[1].parse().map_err(|_| "extent")?,
            &a[2],
            a[3].parse().map_err(|_| "aware")?,
        ),
        Some("warm") if a.len() == 4 => warm(&a[1], &a[2], a[3].parse().map_err(|_| "extent")?),
        _ => Err("usage: graph N TOPOLOGY BOOL | warm POLICY PYTHON N".into()),
    }
}
