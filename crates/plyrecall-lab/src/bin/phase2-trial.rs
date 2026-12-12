#![recursion_limit = "512"]
//! Single-trial engine. The separate launcher owns reviewer authorization and resource limits.
use plyrecall::research::{Cost, KnowledgeId};
use plyrecall_lab::phase2::{
    self,
    fixtures::Variable,
    matrix::{self, Candidate, Cell},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    io::{self, Read},
    time::Instant,
};
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    cell: Cell,
    candidate: Candidate,
    seed: u64,
    policy_seed: u64,
    python: String,
    linux: bool,
}
fn costs(c: Cost) -> [u32; 5] {
    [
        c.retrieval_or_exposure,
        c.navigation,
        c.entry,
        c.feedback,
        c.accessibility,
    ]
}
fn trial(q: &Request) -> Result<Value, String> {
    let wall = Instant::now();
    let (s, o, opponent) = matrix::build(&q.cell)?;
    if !q.candidate.eligible(&s, q.linux) {
        return Ok(
            json!({"status":"unsupported","reason":"frozen capability/platform eligibility"}),
        );
    }
    let mut policy = matrix::policy(&q.candidate, &s, &o, q.policy_seed, &q.python)?;
    if policy.identity().version != q.candidate.policy_version {
        return Err("candidate policy version mismatch".into());
    }
    let mut learner = matrix::learner(&q.cell, q.seed)?;
    let transfer = matrix::transfer(&q.cell)?;
    let init = wall.elapsed().as_nanos();
    let (out, t) = phase2::run_with_options(
        &s,
        &o,
        policy.as_mut(),
        phase2::Environment {
            learner: learner.as_mut(),
            transfer: &transfer,
            opponent: &opponent,
            cost: &Variable,
        },
        q.seed,
    )?;
    let required = &out.required_knowledge;
    let r = &s.repertoire;
    let goals: Vec<_> = r
        .goals
        .iter()
        .map(|id| &r.paths[id.index()].knowledge)
        .collect();
    let unique = |p: &[bool]| required.iter().filter(|k| p[k.index()]).count();
    let mut recall_by_day = vec![(7, unique(&out.final_recall))];
    for a in &out.secondary_assessments {
        recall_by_day.push(((a.horizon - o.study_window_end) / 86400, unique(&a.recall)));
    }
    recall_by_day.sort_unstable();
    let wsum: u64 = out.weights.iter().map(|&x| u64::from(x)).sum();
    let weighted_full: u64 = out
        .weights
        .iter()
        .zip(out.goal_recalled.iter().zip(&out.goal_sizes))
        .filter(|(_, (a, b))| a == b)
        .map(|(&w, _)| u64::from(w))
        .sum();
    let mut kw = vec![0u64; r.knowledge_count as usize];
    for (&w, g) in o.public_goal_weights.iter().zip(&goals) {
        for k in *g {
            kw[k.index()] += u64::from(w);
        }
    }
    let weighted_recalled: u64 = required
        .iter()
        .filter(|k| out.final_recall[k.index()])
        .map(|k| kw[k.index()])
        .sum();
    let weighted_denominator: u64 = required.iter().map(|k| kw[k.index()]).sum();
    let mut rare: Vec<_> = (0..goals.len()).collect();
    rare.sort_by_key(|&i| (out.weights[i], i));
    rare.truncate(goals.len().div_ceil(4));
    let rare_full = rare
        .iter()
        .filter(|&&i| out.goal_recalled[i] == out.goal_sizes[i])
        .count();
    let rare_partial: u32 = rare.iter().map(|&i| out.goal_recalled[i]).sum();
    let rare_size: u32 = rare.iter().map(|&i| out.goal_sizes[i]).sum();
    let covered: BTreeSet<_> = out
        .observations
        .iter()
        .flat_map(|x| x.answers.iter().map(|a| a.knowledge))
        .collect();
    let mut replay = matrix::learner(&q.cell, q.seed)?;
    let mut cursor = 0;
    let mut trajectory = vec![];
    // Private, non-mutating probes; no input to policy. Probe only completed feedback.
    for i in 1..=8 {
        let at = o.study_window_end * i / 8;
        while cursor < out.observations.len() && out.observations[cursor].completed <= at {
            let obs = &out.observations[cursor];
            replay.practice_batch(&obs.answers, obs.completed)?;
            for (k, effect) in phase2::Transfer::effects(&transfer, &obs.answers)? {
                replay.transfer(k, effect, obs.completed)?;
            }
            cursor += 1;
        }
        let mut count = 0;
        for &k in required {
            let p = replay.probability(k, at)?;
            if p > 1_000_000 {
                return Err("bad trajectory probability".into());
            }
            if plyrecall_lab::simulation::sample(q.seed, 26, k.0, at, p) {
                count += 1;
            }
        }
        trajectory.push(json!({"at":at,"recalled":count,"denominator":required.len()}));
    }
    if cursor != out.observations.len() {
        return Err("trajectory replay omitted feedback".into());
    }
    for (i, &actual) in out.final_recall.iter().enumerate() {
        let p = replay.probability(KnowledgeId(i as u32), s.horizon)?;
        if plyrecall_lab::simulation::sample(q.seed, 23, i as u32, 0, p) != actual {
            return Err("trajectory replay terminal mismatch".into());
        }
    }
    let obs:Vec<_>=out.observations.iter().map(|x|json!({"action":x.action.0,"start":x.started,"end":x.completed,"cost":costs(x.cost),"answers":x.answers.iter().map(|a|json!([a.knowledge.0,a.recalled])).collect::<Vec<_>>() })).collect();
    let terminal_interruption: u32 = s
        .interruptions
        .iter()
        .map(|&(a, b)| b.saturating_sub(a.max(out.finished_at)))
        .sum();
    Ok(json!({
        "status":"ok","policy_id":out.policy.id,"policy_version":out.policy.version,
        "learner":out.learner.id,"learner_version":out.learner.version,"transfer_version":out.transfer.version,"opponent_version":out.opponent.version,"cost_version":out.cost_model.version,
        "allocated":out.allocated,"cost":costs(out.actual),"unused":out.unused,"waited":out.waited,"interrupted":out.interrupted,
        "finished_at":out.finished_at,"idle_after_study":out.idle_after_study,"terminal_interruption":terminal_interruption,"terminal_available_idle":out.idle_after_study-terminal_interruption,
        "study_end":o.study_window_end,"stop_reason":format!("{:?}",out.stop_reason),"horizon":out.horizon,
        "required_ids":required.iter().map(|k|k.0).collect::<Vec<_>>(),"required_count":required.len(),"recall_by_day":recall_by_day,
        "primary_recall":out.required_recalled,"final_recall":out.final_recall,
        "secondary_assessments":out.secondary_assessments.iter().map(|a|json!({"horizon":a.horizon,"recall":a.recall})).collect::<Vec<_>>(),
        "goal_ids":goals.iter().map(|g|g.iter().map(|k|k.0).collect::<Vec<_>>()).collect::<Vec<_>>(),
        "goal_recalled":out.goal_recalled,"goal_sizes":out.goal_sizes,"private_route_weights":out.weights,"public_goal_weights":o.public_goal_weights,"sampled_route":out.route,
        "weighted_full_numerator":weighted_full,"weighted_full_denominator":wsum,
        "weighted_unique_numerator":weighted_recalled,"weighted_unique_denominator":weighted_denominator,
        "rare_goal_ids":rare,"rare_full":rare_full,"rare_recalled":rare_partial,"rare_size":rare_size,
        "covered_required":required.iter().filter(|k|covered.contains(k)).count(),"trajectory":trajectory,
        "wrong_branch_errors":null,"wrong_branch_unavailable":"binary recall cannot identify an actual wrong move",
        "observations":obs,"timing":{"initialization_ns":init,"evaluator_ns":t.total_ns,"decision_ns":t.decision_ns,"decision_p50_ns":t.p50_decision_ns,"decision_p95_ns":t.p95_decision_ns,"decision_max_ns":t.max_decision_ns,"decisions":t.decisions,"total_ns":wall.elapsed().as_nanos()}
    }))
}
fn main() {
    let result = (|| -> Result<Value, String> {
        let mut input = String::new();
        io::stdin()
            .read_to_string(&mut input)
            .map_err(|e| e.to_string())?;
        let q: Request = serde_json::from_str(&input).map_err(|e| e.to_string())?;
        if std::env::args().nth(1).as_deref() == Some("describe") {
            let (s, o, _) = matrix::build(&q.cell)?;
            return Ok(
                json!({"status":"ok","eligible":q.candidate.eligible(&s,q.linux),"items":s.repertoire.knowledge_count,"goals":s.repertoire.goals.len(),"actions":s.repertoire.actions.len(),"opportunity_total":o.study_window_end-s.interruptions.iter().map(|&(a,b)|b-a).sum::<u32>(),"public_goal_weights":o.public_goal_weights}),
            );
        }
        trial(&q)
    })();
    let row = result.unwrap_or_else(|e| json!({"status":"failed","error":e}));
    println!("{row}");
}
