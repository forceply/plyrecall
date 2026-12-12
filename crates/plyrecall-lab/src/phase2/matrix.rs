//! Frozen exploratory graph generators and candidate factory. No evaluator seed is policy input.
use super::*;
use crate::{
    opponents::{self, RouteDistribution, RouteLaw},
    reference_environments::{Environment as Memory, Family},
    reference_external::ModelReference,
};
use plyrecall::{
    adaptive::{Config, Family as HFamily},
    adaptive_temporal::{TemporalFamily, TemporalScheduler},
    reference::{GraphGreedy, Kind, Reference},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Cell {
    pub id: String,
    pub law: String,
    pub transfer: String,
    pub route: String,
    pub graph: String,
    pub budget: u32,
    pub study_end: u32,
    pub probe_offsets: Vec<u32>,
    pub stress_clusters: u32,
    pub core_clusters: u32,
    #[serde(default)]
    pub sessions: Vec<[u32; 2]>,
    #[serde(default = "default_size")]
    pub size: u32,
    #[serde(default)]
    pub exposure: bool,
}
fn default_size() -> u32 {
    100
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Candidate {
    pub id: String,
    pub algorithm: String,
    pub policy_version: String,
    pub parameter: f64,
    pub due_or_fill: bool,
    pub reference: bool,
    pub flat_only: bool,
    pub linux_only: bool,
}
impl Candidate {
    pub fn eligible(&self, s: &Scenario, linux: bool) -> bool {
        (!self.linux_only || linux)
            && (!self.flat_only || (!s.capabilities().graph && !s.capabilities().exposure))
    }
}
fn push_edge(r: &mut Repertoire, from: u32, to: u32, k: Option<u32>) -> u32 {
    let i = r.edges.len() as u32;
    r.edges.push(Edge {
        from,
        to,
        knowledge: k.map(KnowledgeId),
    });
    i
}
fn node(r: &mut Repertoire) -> u32 {
    let n = r.nodes;
    r.nodes += 1;
    n
}
fn path(r: &mut Repertoire, edges: Vec<u32>) -> PathId {
    let mut seen = BTreeSet::new();
    let knowledge = edges
        .iter()
        .filter_map(|&i| r.edges[i as usize].knowledge)
        .filter(|&k| seen.insert(k))
        .collect();
    let id = PathId(r.paths.len() as u32);
    r.paths.push(Path { edges, knowledge });
    id
}
fn action(r: &mut Repertoire, p: PathId, prerequisites: Vec<KnowledgeId>, exposure: bool) {
    let n = r.paths[p.index()].knowledge.len() as u32;
    let min = Cost {
        retrieval_or_exposure: 2 * n,
        navigation: 1,
        entry: 1,
        feedback: 1,
        accessibility: 1,
    };
    let max = Cost {
        retrieval_or_exposure: 3 * n,
        ..min
    };
    r.actions.push(Action {
        path: p,
        kind: PracticeKind::Retrieval,
        prerequisites: prerequisites.clone(),
        cost: CostBounds {
            minimum: min,
            maximum: max,
        },
    });
    if exposure {
        r.actions.push(Action {
            path: p,
            kind: PracticeKind::Exposure,
            prerequisites,
            cost: CostBounds {
                minimum: min,
                maximum: max,
            },
        });
    }
}
pub fn build(c: &Cell) -> Result<(Scenario, ExperimentOptions, RouteLaw), String> {
    let n = c.size;
    if !(2..=10000).contains(&n) || c.probe_offsets != [86400, 604800, 2592000] {
        return Err("cell extent or probe protocol".into());
    }
    let mut r = Repertoire {
        nodes: 1,
        root: 0,
        knowledge_count: n,
        edges: vec![],
        paths: vec![],
        actions: vec![],
        goals: vec![],
    };
    match c.graph.as_str() {
        "disconnected" => {
            // Disjoint knowledge components joined only by a synthetic root.
            for k in 0..n {
                let b = node(&mut r);
                let e = push_edge(&mut r, 0, b, Some(k));
                let p = path(&mut r, vec![e]);
                action(&mut r, p, vec![], c.exposure);
                r.goals.push(p);
            }
        }
        "chain" => {
            let mut at = 0;
            let mut prefix = vec![];
            for k in 0..n {
                let b = node(&mut r);
                prefix.push(push_edge(&mut r, at, b, Some(k)));
                at = b;
                let p = path(&mut r, prefix.clone());
                action(&mut r, p, vec![], c.exposure);
                // Explicit stop edges make route endpoints prefix-free.
                if (k + 1) % (n / 4).max(1) == 0 || k + 1 == n {
                    let end = node(&mut r);
                    let e = push_edge(&mut r, at, end, None);
                    let mut goal = prefix.clone();
                    goal.push(e);
                    let g = path(&mut r, goal);
                    r.goals.push(g);
                }
            }
        }
        "branching" => {
            let mut k = 0;
            while k < n {
                let stem = node(&mut r);
                let e = push_edge(&mut r, 0, stem, Some(k));
                let p = path(&mut r, vec![e]);
                action(&mut r, p, vec![], c.exposure);
                k += 1;
                if k == n {
                    r.goals.push(p);
                }
                for _ in 0..9 {
                    if k == n {
                        break;
                    }
                    let end = node(&mut r);
                    let f = push_edge(&mut r, stem, end, Some(k));
                    let p = path(&mut r, vec![e, f]);
                    action(&mut r, p, vec![], c.exposure);
                    r.goals.push(p);
                    k += 1;
                }
            }
        }
        "convergent" => {
            let a = node(&mut r);
            let end = node(&mut r);
            let e = push_edge(&mut r, 0, a, Some(0));
            for k in 1..n {
                let b = node(&mut r);
                let f = push_edge(&mut r, a, b, Some(k));
                let g = push_edge(&mut r, b, end, Some(0));
                let p = path(&mut r, vec![e, f, g]);
                action(&mut r, p, vec![], c.exposure);
                r.goals.push(p);
            }
        }
        "complementary" => {
            let mut k = 0;
            while k < n {
                let a = node(&mut r);
                let e = push_edge(&mut r, 0, a, Some(k));
                let p = path(&mut r, vec![e]);
                action(&mut r, p, vec![], c.exposure);
                if k + 1 == n {
                    r.goals.push(p);
                    break;
                }
                let b = node(&mut r);
                let f = push_edge(&mut r, 0, b, Some(k + 1));
                let q = path(&mut r, vec![f]);
                action(&mut r, q, vec![KnowledgeId(k)], c.exposure);
                let end = node(&mut r);
                let g = push_edge(&mut r, a, end, Some(k + 1));
                let goal = path(&mut r, vec![e, g]);
                r.goals.push(goal);
                k += 2;
            }
        }
        _ => return Err("unknown topology".into()),
    }
    let gaps = if c.sessions.is_empty() {
        vec![(900, 960), (2100, 2160)]
    } else {
        let mut gaps = vec![];
        let mut at = 0;
        for &[a, b] in &c.sessions {
            if a < at || b <= a || b > c.study_end {
                return Err("invalid session list".into());
            }
            if at < a {
                gaps.push((at, a));
            }
            at = b;
        }
        if at < c.study_end {
            gaps.push((at, c.study_end));
        }
        gaps
    };
    let s = Scenario {
        repertoire: r,
        budget: c.budget,
        horizon: c.study_end + 604800,
        interruptions: gaps,
    };
    s.validate()?;
    let mut options = ExperimentOptions::for_scenario(&s);
    options.study_window_end = c.study_end;
    options.secondary_horizons = vec![c.study_end + 86400, c.study_end + 2592000];
    options.max_decisions = u64::from(c.study_end);
    options.policy_wall_limit = Some(Duration::from_secs(if n > 500 { 300 } else { 60 }));
    // Some action deadlines on the complementary graph are explicit public limits.
    if c.graph == "complementary" {
        for (i, d) in options.action_deadlines.iter_mut().enumerate() {
            if i % 7 == 1 {
                *d = Some(c.study_end / 2);
            }
        }
    }
    let r = &s.repertoire;
    // Public estimate from a frozen nonuniform edge law. Independent of true route.
    let mut totals = vec![0u64; r.nodes as usize];
    let masses: Vec<_> = r
        .edges
        .iter()
        .enumerate()
        .map(|(i, e)| {
            let w = 1 + (i % 7) as u64;
            totals[e.from as usize] += w;
            w
        })
        .collect();
    let probs: Vec<_> = r
        .edges
        .iter()
        .zip(masses)
        .map(|(e, w)| w as f64 / totals[e.from as usize] as f64)
        .collect();
    let public = opponents::goal_routes(r, &probs)?;
    options.public_goal_weights = public.weights().to_vec();
    let _ = opponents::public_relevance(
        r,
        &probs,
        r.paths.iter().map(|p| p.edges.len()).max().unwrap_or(1),
    )?;
    let g = r.goals.len();
    let denom = (g as f64) * (g as f64 + 1.) / 2.;
    let stable = RouteDistribution::from_disjoint_probabilities(
        &(0..g).map(|i| (g - i) as f64 / denom).collect::<Vec<_>>(),
    )?;
    let shift = match c.route.as_str() {
        "stable" => None,
        "shifted" => Some((
            c.study_end + 1,
            RouteDistribution::from_disjoint_probabilities(
                &(0..g).map(|i| (i + 1) as f64 / denom).collect::<Vec<_>>(),
            )?,
        )),
        _ => return Err("invalid route regime".into()),
    };
    Ok((s, options, RouteLaw { stable, shift }))
}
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
pub fn policy(
    c: &Candidate,
    s: &Scenario,
    o: &ExperimentOptions,
    policy_seed: u64,
    python: &str,
) -> Result<Box<dyn Policy>, String> {
    let n = s.repertoire.knowledge_count;
    if let Some(k) = native(&c.algorithm) {
        let p = Reference::new(k, n, c.parameter, policy_seed)?;
        return Ok(Box::new(if c.due_or_fill {
            p.with_due_or_fill()
        } else {
            p
        }));
    }
    Ok(match c.algorithm.as_str() {
        "fsrs6-floor" | "fsrs6-round" | "fsrs7" | "ebisu" => {
            let p = ModelReference::new(&c.algorithm, n, c.parameter, python)?;
            Box::new(if c.due_or_fill {
                p.with_due_or_fill()
            } else {
                p
            })
        }
        "graph-weighted" => Box::new(GraphGreedy(true)),
        "graph-oblivious" => Box::new(GraphGreedy(false)),
        "h3-item" | "h3-graph" | "h3-opponent" | "h3-robust" => {
            let f = match c.algorithm.as_str() {
                "h3-item" => TemporalFamily::Item,
                "h3-graph" => TemporalFamily::Graph,
                "h3-opponent" => TemporalFamily::Opponent,
                _ => TemporalFamily::Robust,
            };
            let mut config = Config::new(HFamily::ItemGain);
            config.time_unit_seconds = 3600;
            Box::new(TemporalScheduler::new(
                f,
                config,
                Some(o.public_goal_weights.clone()),
            ))
        }
        _ => return Err("unknown candidate".into()),
    })
}
pub fn learner(c: &Cell, seed: u64) -> Result<Box<dyn Learner>, String> {
    let f = match c.law.as_str() {
        "exponential" => Family::Exponential,
        "nonexponential-history-sensitive" => Family::FsrsInspired,
        "null" => Family::Null,
        "adversarial" => return Ok(Box::new(fixtures::Synthetic::new(c.size, 3))),
        _ => return Err("invalid law".into()),
    };
    Ok(Box::new(
        Memory::new(f, c.size, 1., 0., 0.2, seed, false)?.with_initial_recall(0.2)?,
    ))
}
pub fn transfer(c: &Cell) -> Result<fixtures::Adjacent, String> {
    Ok(fixtures::Adjacent {
        items: c.size,
        effect: match c.transfer.as_str() {
            "negative" => -500000,
            "zero" => 0,
            "positive" => 500000,
            _ => return Err("invalid transfer".into()),
        },
    })
}
