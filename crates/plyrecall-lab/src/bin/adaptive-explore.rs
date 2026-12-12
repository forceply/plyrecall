//! Frozen model-conditional grid. No external data or private evaluator keys.
use plyrecall_lab::{
    adaptive::{Config, Family, Scheduler},
    graph::{self, Environment, OpponentReach, Transfer},
    simulation::{self, Learner, SCALE},
};
use serde_json::json;
use std::time::Instant;
const FAMILIES: [Family; 10] = [
    Family::RoundRobin,
    Family::LeastReviewed,
    Family::ItemGain,
    Family::GraphGain,
    Family::OpponentGain,
    Family::Uncertainty,
    Family::RobustRegret,
    Family::Rolling,
    Family::Hierarchy,
    Family::Interference,
];

struct Memory {
    kind: usize,
    transfer: i32,
    last: Vec<u32>,
    strength: Vec<f64>,
}
impl Memory {
    fn new(kind: usize, transfer: i32, n: usize, experienced: bool) -> Self {
        Self {
            kind,
            transfer,
            last: vec![0; n],
            strength: vec![if experienced { 30.0 } else { 7.0 }; n],
        }
    }
}
impl Learner for Memory {
    fn id(&self) -> &str {
        ["rational", "exponential", "power-slip", "null"][self.kind]
    }
    fn probability(&self, i: u32, now: u32) -> u32 {
        let i = i as usize;
        let age = f64::from(now.saturating_sub(self.last[i]));
        let s = self.strength[i];
        let p = match self.kind {
            0 => s / (s + age),
            1 => (-age / s).exp(),
            2 => 0.88 * (1.0 + age / s).powf(-0.65),
            _ => 0.5,
        };
        (p.clamp(0.0, 1.0) * f64::from(SCALE)).round() as u32
    }
    fn review(&mut self, i: u32, now: u32, ok: bool) -> Result<(), String> {
        let i = i as usize;
        let age = now.saturating_sub(self.last[i]);
        let gain = match self.kind {
            0 => {
                if ok {
                    12.0
                } else {
                    7.0
                }
            }
            1 => {
                if ok {
                    5.0 + f64::from(age).min(60.0) * 0.3
                } else {
                    9.0
                }
            }
            2 => {
                if ok {
                    5.0
                } else {
                    2.0
                }
            }
            _ => 0.0,
        };
        self.strength[i] = (self.strength[i] + gain).min(500.0);
        self.last[i] = now;
        Ok(())
    }
}
impl Environment for Memory {
    fn transfer(&mut self, i: u32, at: u32) -> Result<(), String> {
        let i = i as usize;
        // Positive weak refresh or adverse strength loss; negative transfer never refreshes.
        if self.transfer > 0 {
            self.strength[i] += 2.0;
            self.last[i] = at;
        }
        if self.transfer < 0 {
            self.strength[i] = (self.strength[i] * 0.8).max(1.0);
        }
        Ok(())
    }
}
struct Adj {
    sign: i32,
    n: u32,
}
impl Transfer for Adj {
    fn id(&self) -> &str {
        match self.sign {
            -1 => "negative",
            0 => "none",
            _ => "positive",
        }
    }
    fn targets(&self, i: u32) -> Vec<u32> {
        if self.sign == 0 {
            vec![]
        } else {
            vec![(i + 1) % self.n]
        }
    }
}
struct Shift(usize);
impl OpponentReach for Shift {
    fn id(&self) -> &str {
        ["declared", "uniform", "reversed"][self.0]
    }
    fn weights(&self, s: &graph::Scenario) -> Vec<u32> {
        let w: Vec<_> = s.goals.iter().map(|g| g.reach_weight).collect();
        match self.0 {
            0 => w,
            1 => vec![1; w.len()],
            _ => w.into_iter().rev().collect(),
        }
    }
}
fn scenario(
    shape: usize,
    horizon: u32,
    experienced: bool,
    expensive: bool,
    interrupted: bool,
) -> graph::Scenario {
    let mut s: graph::Scenario =
        serde_json::from_str(include_str!("../../../../research/lab/graph-smoke.json")).unwrap();
    if shape > 0 {
        // Parallel independent root paths, or shared-credit transpositions.
        let n = if shape == 1 { 8 } else { 24 };
        s.nodes = 1 + 2 * n;
        s.credits = if shape == 1 { 2 * n } else { n + 1 };
        s.edges.clear();
        s.actions.clear();
        s.goals.clear();
        for i in 0..n {
            let first = 2 * i as usize;
            s.edges.push(graph::Edge {
                from: 0,
                to: 1 + 2 * i,
                credit: Some(i),
            });
            s.edges.push(graph::Edge {
                from: 1 + 2 * i,
                to: 2 + 2 * i,
                credit: Some(if shape == 1 { n + i } else { n }),
            });
            let cost = 2 + i % 4;
            s.actions.push(graph::Action {
                path: graph::Path { edges: vec![first] },
                cost,
                prerequisites: 0,
                deadline: None,
            });
            s.actions.push(graph::Action {
                path: graph::Path {
                    edges: vec![first, first + 1],
                },
                cost: cost + 2,
                prerequisites: 1u64 << i,
                deadline: None,
            });
            s.goals.push(graph::Goal {
                path: graph::Path {
                    edges: vec![first, first + 1],
                },
                value: vec![1],
                reach_weight: 1 + (n - i) * (n - i),
            });
        }
    }
    if expensive {
        for (i, a) in s.actions.iter_mut().enumerate() {
            a.cost += 1 + (i as u32 % 3) * 2;
        }
    }
    s.initial_practiced = if experienced { 1 } else { 0 };
    s.budget = if shape == 0 {
        24
    } else if shape == 1 {
        48
    } else {
        90
    };
    s.horizon = horizon.max(s.budget);
    s.interruption_every = if interrupted { 3 } else { 0 };
    s.interruption_duration = if interrupted { 5 } else { 0 };
    s.validate().unwrap();
    s
}
fn static_oracle() {
    // Explicit single-use static objective, not the memory simulator.
    let mut s = scenario(0, 100, false, false, false);
    for budget in 1..=24 {
        s.budget = budget;
        let instance = s.exact_instance().unwrap();
        let frontier = instance.solve(1_000_000).unwrap();
        let optimum = frontier.outcomes.iter().map(|x| x.value[0]).max().unwrap();
        for lookahead in [false, true] {
            let mut credit = instance.initial_credit;
            let mut cost = 0;
            let mut used = 0u64;
            let mut order = Vec::new();
            let value = |mask: u64| {
                instance
                    .goals
                    .iter()
                    .filter(|g| mask & g.requires == g.requires)
                    .map(|g| u64::from(g.value[0]))
                    .sum::<u64>()
            };
            let feasible = |i: usize, credit: u64, cost: u32, used: u64| {
                let a = &instance.actions[i];
                let end = cost + a.cost;
                used & (1 << i) == 0
                    && credit & a.prerequisites == a.prerequisites
                    && end <= budget
                    && a.deadline.is_none_or(|d| end <= d)
            };
            loop {
                let mut best = None;
                for (i, a) in instance.actions.iter().enumerate() {
                    if !feasible(i, credit, cost, used) {
                        continue;
                    }
                    let c = credit | a.credit;
                    let mut score = (value(c) - value(credit)) as f64 / f64::from(a.cost);
                    if lookahead {
                        for (j, b) in instance.actions.iter().enumerate() {
                            if feasible(j, c, cost + a.cost, used | (1 << i)) {
                                score = score.max(
                                    (value(c | b.credit) - value(credit)) as f64
                                        / f64::from(a.cost + b.cost),
                                );
                            }
                        }
                    }
                    // deterministic tie: novel credit then smaller ID.
                    let rank = (score, (a.credit & !credit).count_ones());
                    if best.is_none_or(|(_, r)| rank > r) {
                        best = Some((i, rank));
                    }
                }
                let Some((i, _)) = best else {
                    break;
                };
                let a = &instance.actions[i];
                credit |= a.credit;
                cost += a.cost;
                used |= 1 << i;
                order.push(i);
            }
            let actual = value(credit);
            assert!(actual <= optimum);
            println!(
                "{}",
                json!({"kind":"static","budget":budget,"lookahead":lookahead,"actual":actual,"optimum":optimum,"regret":optimum-actual,"cost":cost,"order":order,"oracle_nodes":frontier.visited})
            );
        }
    }
}
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let shard: usize = args.get(1).map_or(0, |x| x.parse().unwrap());
    let shards: usize = args.get(2).map_or(1, |x| x.parse().unwrap());
    let seeds: u64 = args.get(3).map_or(16, |x| x.parse().unwrap());
    assert!(shards > 0 && shard < shards && seeds > 0 && seeds <= 256);
    if shard == 0 {
        static_oracle();
    }
    // Full crossing memory, transfer, shape; nuisance factors rotated in four declared profiles.
    let mut cell = 0usize;
    for kind in 0..4 {
        for sign in [-1, 0, 1] {
            for shape in 0..3 {
                for profile in 0..4 {
                    let id = cell;
                    cell += 1;
                    if id % shards != shard {
                        continue;
                    }
                    let horizon = [100, 250, 600, 250][profile];
                    let experienced = profile == 1 || profile == 3;
                    let expensive = profile == 2 || profile == 3;
                    let interrupted = profile == 1 || profile == 2;
                    let shift = [0, 1, 2, 2][profile];
                    let s = scenario(shape, horizon, experienced, expensive, interrupted);
                    for rep in 0..seeds {
                        // Unique per scenario/rep; same seed for every policy within this cell.
                        let seed = simulation::draw(0x484144415054, 81, id as u32, rep as u32);
                        for family in FAMILIES {
                            let mut env = Memory::new(kind, sign, s.credits as usize, experienced);
                            let mut policy = Scheduler::new(Config { family, beam: 4 });
                            let start = Instant::now();
                            let r = graph::simulate_with_opponent(
                                &s,
                                seed,
                                &mut env,
                                &mut policy,
                                &Adj { sign, n: s.credits },
                                &Shift(shift),
                            )
                            .unwrap();
                            let nanos = start.elapsed().as_nanos() as u64;
                            println!(
                                "{}",
                                json!({"kind":"dynamic","cell":id,"rep":rep,"seed":seed,"family":family.id(),"memory":kind,"transfer":sign,"shape":shape,"profile":profile,"horizon":s.horizon,"experienced":experienced,"expensive":expensive,"interrupted":interrupted,"shift":shift,"allocated":s.budget,"spent":r.study_time,"unused":r.unused_budget,"wait":r.wait_time,"interruption":r.interruption_time,"credits":s.credits,"recalled":r.recalled.count_ones(),"practiced":r.practiced.count_ones(),"weighted_complete":r.complete_reach_weight,"weight_total":r.total_reach_weight,"complete_goals":r.goals.iter().filter(|g|g.complete).count(),"goals":r.goals.len(),"reviews":r.direct_history.len(),"elapsed":r.elapsed_time,"runtime_ns":nanos})
                            );
                        }
                    }
                }
            }
        }
    }
}
