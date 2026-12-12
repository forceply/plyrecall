//! Agent G exact static/dynamic comparisons. Private world never enters the policy view.
use plyrecall::{
    adaptive::{Config, Family, Scheduler},
    optimization::{
        self as g,
        dynamic::{DynamicProblem, Mode, World},
    },
    research::*,
};
use plyrecall_lab::{oracle as d, phase2::fixtures, simulation::draw};
use serde_json::json;
const FAMILIES: [Family; 11] = [
    Family::RoundRobin,
    Family::ItemGain,
    Family::GraphGain,
    Family::OpponentGain,
    Family::Uncertainty,
    Family::RobustRegret,
    Family::RobustTransfer,
    Family::Rolling,
    Family::Paced,
    Family::Hierarchy,
    Family::Interference,
];

fn bits(m: u64) -> Vec<u32> {
    (0..64).filter(|i| m & (1u64 << i) != 0).collect()
}
fn value(p: &g::Problem, credit: u64) -> u64 {
    p.goals
        .iter()
        .filter(|x| x.requires.iter().all(|&i| credit & (1u64 << i) != 0))
        .map(|x| x.value)
        .sum()
}
fn static_plan(p: &g::Problem, lookahead: bool) -> g::Plan {
    let mut credit = 0u64;
    let mut used = 0u64;
    let mut cost = 0;
    let mut order = vec![];
    let feasible = |i: usize, credit: u64, cost: u32, used: u64| {
        let a = &p.actions[i];
        let end = cost + a.cost;
        used & (1 << i) == 0
            && end <= p.budget
            && a.deadline.is_none_or(|d| end <= d)
            && a.prerequisites.iter().all(|&c| credit & (1 << c) != 0)
    };
    let mask = |v: &[u32]| v.iter().fold(0u64, |m, &i| m | (1u64 << i));
    loop {
        let mut best = None;
        for (i, a) in p.actions.iter().enumerate() {
            if !feasible(i, credit, cost, used) {
                continue;
            }
            let next = credit | mask(&a.credits);
            let initial = value(p, credit);
            let mut score = (value(p, next) - initial) as f64 / f64::from(a.cost);
            if lookahead {
                for (j, b) in p.actions.iter().enumerate() {
                    if feasible(j, next, cost + a.cost, used | (1 << i)) {
                        score = score.max(
                            (value(p, next | mask(&b.credits)) - initial) as f64
                                / f64::from(a.cost + b.cost),
                        );
                    }
                }
            }
            let rank = (score, (next & !credit).count_ones());
            if best.is_none_or(|(_, r)| rank > r) {
                best = Some((i, rank));
            }
        }
        let Some((i, _)) = best else {
            break;
        };
        let a = &p.actions[i];
        credit |= mask(&a.credits);
        cost += a.cost;
        used |= 1 << i;
        order.push(i);
    }
    p.score(&order).unwrap()
}
fn static_cases() {
    for seed in 0..128u64 {
        let mut actions = vec![];
        let mut d_actions = vec![];
        let n = 6;
        let budget = 3 + (draw(seed, 71, 0, 0) % 12) as u32;
        for i in 0..7u32 {
            let x = draw(seed, 72, i, 0);
            let credit = 1 + ((x >> 8) % 63);
            let prerequisite = if i >= 2 && x.is_multiple_of(3) {
                1u64 << (i % 6)
            } else {
                0
            };
            let cost = 1 + (x % 5) as u32;
            let deadline = if x.is_multiple_of(4) {
                Some(2 + ((x >> 17) % 10) as u32)
            } else {
                None
            };
            actions.push(g::Action {
                credits: bits(credit),
                prerequisites: bits(prerequisite),
                cost,
                deadline,
            });
            d_actions.push(d::Action {
                credit,
                prerequisites: prerequisite,
                cost,
                deadline,
            });
        }
        let mut goals = vec![];
        let mut d_goals = vec![];
        for i in 0..5u32 {
            let x = draw(seed, 73, i, 0);
            let requires = 1 + (x % 63);
            let v = 1 + ((x >> 9) % 100);
            goals.push(g::Goal {
                requires: bits(requires),
                value: v,
            });
            d_goals.push(d::Goal {
                requires,
                value: vec![v as u32],
            });
        }
        let p = g::Problem {
            knowledge: n,
            initial: vec![],
            actions,
            goals,
            budget,
        };
        let exact = p.exact(1_000_000).unwrap();
        let independent = d::Instance {
            budget,
            initial_credit: 0,
            actions: d_actions,
            goals: d_goals,
        }
        .solve(1_000_000)
        .unwrap();
        assert_eq!(
            exact.value,
            independent
                .outcomes
                .iter()
                .map(|x| x.value[0])
                .max()
                .unwrap()
        );
        for lookahead in [false, true] {
            let actual = static_plan(&p, lookahead);
            assert!(actual.value <= exact.value);
            println!(
                "{}",
                json!({"kind":"static-g","case":seed,"lookahead":lookahead,"optimum":exact.value,"actual":actual.value,"regret":exact.value-actual.value,"budget":budget,"cost":actual.cost,"order":actual.order,"g_nodes":exact.visited,"d_nodes":independent.visited})
            );
        }
    }
}
struct PolicyTree<'a> {
    p: &'a DynamicProblem,
    r: &'a Repertoire,
    family: Family,
    visited: u64,
}
impl PolicyTree<'_> {
    fn terminal(&self, strength: &[u8], now: u32) -> f64 {
        let gap = self.p.horizon - now;
        self.p
            .static_problem
            .goals
            .iter()
            .filter(|g| {
                g.requires.iter().all(|&i| {
                    u32::from(strength[i as usize]) >= u32::from(self.p.retention_threshold) + gap
                })
            })
            .map(|g| g.value)
            .sum::<u64>() as f64
    }
    fn visit(
        &mut self,
        strength: &[u8],
        now: u32,
        spent: u32,
        history: &mut Vec<Observation>,
    ) -> f64 {
        self.visited += 1;
        assert!(self.visited < 1_000_000);
        if now == self.p.horizon || spent == self.p.static_problem.budget {
            return self.terminal(strength, now);
        }
        let mut practiced = vec![false; strength.len()];
        for o in history.iter() {
            for a in &o.answers {
                practiced[a.knowledge.index()] = true;
            }
        }
        let available: Vec<_> = self
            .p
            .static_problem
            .actions
            .iter()
            .enumerate()
            .filter(|(_, a)| {
                a.cost <= self.p.static_problem.budget - spent
                    && now + a.cost <= self.p.horizon
                    && a.prerequisites.iter().all(|&i| practiced[i as usize])
            })
            .map(|(i, _)| ActionId(i as u32))
            .collect();
        // Replaying the same public observations is independent of private strength.
        let mut policy = Scheduler::new(Config::new(self.family), None);
        let choice = policy
            .choose(PublicView {
                repertoire: self.r,
                available: &available,
                history,
                now,
                remaining_budget: self.p.static_problem.budget - spent,
                horizon: self.p.horizon,
                session_remaining: self.p.horizon - now,
            })
            .unwrap();
        let decay = |v: &[u8], dt: u32| {
            v.iter()
                .map(|x| x.saturating_sub(dt as u8))
                .collect::<Vec<_>>()
        };
        match choice {
            Decision::Stop => self.terminal(strength, now),
            Decision::Wait(t) => {
                assert!(t > 0 && now + t <= self.p.horizon);
                self.visit(&decay(strength, t), now + t, spent, history)
            }
            Decision::Practice(id) => {
                assert!(available.contains(&id));
                let a = &self.p.static_problem.actions[id.index()];
                let cost = a.cost;
                let credit = a.credits.clone();
                let prob = match self.p.mode {
                    Mode::Deterministic => 1.0,
                    Mode::Stochastic => f64::from(strength[credit[0] as usize].min(2)) / 2.0,
                };
                let mut total = 0.0;
                for ok in [false, true] {
                    let p = if ok { prob } else { 1.0 - prob };
                    if p == 0.0 {
                        continue;
                    }
                    let mut after = decay(strength, cost);
                    for &i in &credit {
                        let x = &mut after[i as usize];
                        *x = x
                            .saturating_add(if ok {
                                self.p.success_gain
                            } else {
                                self.p.failure_gain
                            })
                            .min(self.p.strength_cap);
                    }
                    history.push(Observation {
                        action: id,
                        started: now,
                        completed: now + cost,
                        cost: Cost {
                            retrieval_or_exposure: cost,
                            ..Cost::default()
                        },
                        answers: credit
                            .iter()
                            .map(|&i| Answer {
                                knowledge: KnowledgeId(i),
                                recalled: Some(ok),
                            })
                            .collect(),
                    });
                    total += p * self.visit(&after, now + cost, spent + cost, history);
                    history.pop();
                }
                total
            }
        }
    }
}
fn dynamic_cases() {
    for case in 0..24u32 {
        let mode = if case % 2 == 0 {
            Mode::Deterministic
        } else {
            Mode::Stochastic
        };
        let topology = if mode == Mode::Deterministic && case % 4 == 0 {
            "transposed"
        } else {
            "independent"
        };
        let n = 3 + case % 2;
        let budget = 3 + case % 3;
        let horizon = budget + 3 + case % 4;
        let mut s = fixtures::scenario(topology, n, budget, horizon, false, false, false).unwrap();
        for (i, a) in s.repertoire.actions.iter_mut().enumerate() {
            let cost = Cost {
                retrieval_or_exposure: 1 + (i as u32 % 2),
                ..Cost::default()
            };
            a.cost = CostBounds {
                minimum: cost,
                maximum: cost,
            };
            if i == 1 && case % 3 == 0 {
                a.prerequisites = vec![KnowledgeId(0)];
            }
        }
        let r = &s.repertoire;
        let actions = r
            .actions
            .iter()
            .map(|a| g::Action {
                credits: r.paths[a.path.index()]
                    .knowledge
                    .iter()
                    .map(|x| x.0)
                    .collect(),
                prerequisites: a.prerequisites.iter().map(|x| x.0).collect(),
                cost: a.cost.maximum.total().unwrap(),
                deadline: None,
            })
            .collect();
        let goals = r
            .goals
            .iter()
            .enumerate()
            .map(|(i, x)| g::Goal {
                requires: r.paths[x.index()].knowledge.iter().map(|k| k.0).collect(),
                value: 1 + (i as u64 % 3),
            })
            .collect();
        let worlds = vec![
            World {
                strength: (0..n).map(|i| ((i + case) % 5) as u8).collect(),
                prior: 1,
            },
            World {
                strength: (0..n).map(|i| ((i + case + 3) % 5) as u8).collect(),
                prior: 2,
            },
        ];
        let problem = DynamicProblem {
            static_problem: g::Problem {
                knowledge: n,
                initial: vec![],
                actions,
                goals,
                budget,
            },
            horizon,
            interruption_every: 0,
            interruption_duration: 0,
            strength_cap: 12,
            success_gain: 3 + (case % 3) as u8,
            failure_gain: 2,
            retention_threshold: 1 + ((case / 3) % 3) as u8,
            mode,
            worlds,
        };
        let exact = problem.solve(1_000_000).unwrap();
        let upper = problem.initially_omniscient(1_000_000).unwrap();
        let optimal = exact.numerator as f64 / exact.denominator as f64;
        let bound = upper.numerator as f64 / upper.denominator as f64;
        assert!(optimal <= bound + 1e-10);
        for family in FAMILIES {
            let mut tree = PolicyTree {
                p: &problem,
                r,
                family,
                visited: 0,
            };
            let mass = problem.worlds.iter().map(|w| w.prior).sum::<u32>();
            let actual = problem
                .worlds
                .iter()
                .map(|w| f64::from(w.prior) * tree.visit(&w.strength, 0, 0, &mut vec![]))
                .sum::<f64>()
                / f64::from(mass);
            assert!(
                actual <= optimal + 1e-10,
                "policy exceeded exact public-history optimum"
            );
            println!(
                "{}",
                json!({"kind":"dynamic-g","case":case,"family":family.id(),"mode":format!("{mode:?}"),"actual":actual,"optimum":optimal,"omniscient_upper":bound,"regret":optimal-actual,"g_nodes":exact.visited,"policy_tree_nodes":tree.visited,"budget":budget,"horizon":horizon,"topology":topology})
            );
        }
    }
}
fn main() {
    static_cases();
    dynamic_cases();
}
