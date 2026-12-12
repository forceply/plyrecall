use plyrecall::optimization::dynamic::{Decision, DynamicProblem, Mode, World};
use plyrecall::optimization::{Action, Goal, Problem};
use plyrecall_lab::oracle;

fn action(c: Vec<u32>, p: Vec<u32>, cost: u32, deadline: Option<u32>) -> Action {
    Action {
        credits: c,
        prerequisites: p,
        cost,
        deadline,
    }
}
fn goal(r: Vec<u32>, value: u64) -> Goal {
    Goal { requires: r, value }
}
fn mask(c: &[u32]) -> u64 {
    c.iter().map(|&x| 1u64 << x).fold(0, |a, b| a | b)
}
fn ids(m: u64) -> Vec<u32> {
    (0..8).filter(|i| m & (1 << i) != 0).collect()
}
fn reference(p: &Problem) -> u64 {
    let x = oracle::Instance {
        budget: p.budget,
        initial_credit: mask(&p.initial),
        actions: p
            .actions
            .iter()
            .map(|a| oracle::Action {
                cost: a.cost,
                prerequisites: mask(&a.prerequisites),
                credit: mask(&a.credits),
                deadline: a.deadline,
            })
            .collect(),
        goals: p
            .goals
            .iter()
            .map(|g| oracle::Goal {
                requires: mask(&g.requires),
                value: vec![u32::try_from(g.value).unwrap()],
            })
            .collect(),
    };
    x.solve(2_000_000)
        .unwrap()
        .outcomes
        .iter()
        .map(|o| o.value[0])
        .max()
        .unwrap()
}
fn rng(s: &mut u64) -> u64 {
    *s = s
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    *s >> 32
}

#[test]
fn independently_ordered_static_parity() {
    let mut s = 482371u64;
    for case in 0..192 {
        let pure = case % 3 == 0;
        let p = Problem {
            knowledge: 8,
            initial: ids(rng(&mut s) & 3),
            budget: 5 + (rng(&mut s) % 6) as u32,
            actions: (0..8)
                .map(|i| {
                    action(
                        ids((rng(&mut s) & 255) | 1),
                        if pure {
                            vec![]
                        } else {
                            ids(rng(&mut s) & (1 << i))
                        },
                        1 + (rng(&mut s) % 4) as u32,
                        if pure || rng(&mut s).is_multiple_of(2) {
                            None
                        } else {
                            Some(1 + (rng(&mut s) % 10) as u32)
                        },
                    )
                })
                .collect(),
            goals: (0..8)
                .map(|i| {
                    goal(
                        if pure {
                            vec![i]
                        } else {
                            ids((rng(&mut s) & 255) | 1)
                        },
                        1 + rng(&mut s) % 29,
                    )
                })
                .collect(),
        };
        let optimum = reference(&p);
        assert_eq!(p.branch_bound(200_000).unwrap().value, optimum);
        let scan = p.potential_greedy(100).unwrap();
        let indexed = p.indexed_potential(100).unwrap().plan;
        assert_eq!(
            (scan.order, scan.cost, scan.value),
            (indexed.order, indexed.cost, indexed.value),
            "index case {case}"
        );
        let exact = p.exact(200_000).unwrap();
        assert_eq!(exact.value, optimum, "case {case}");
        assert_eq!(p.score(&exact.order).unwrap().value, optimum);
        for candidate in [p.beam(8, 10_000).unwrap(), p.potential_greedy(100).unwrap()] {
            assert_eq!(p.score(&candidate.order).unwrap().value, candidate.value);
            assert!(candidate.value <= optimum);
        }
        if pure {
            let candidate = p.coverage_greedy().unwrap();
            assert_eq!(p.score(&candidate.order).unwrap().value, candidate.value);
            assert!(candidate.value <= optimum);
        } else {
            assert!(p.coverage_greedy().is_err());
        }
    }
}

#[test]
fn complementarity_deadlines_duplicate_credit_and_rare_branch() {
    let p = Problem {
        knowledge: 4,
        initial: vec![],
        budget: 3,
        actions: vec![
            action(vec![0], vec![], 1, Some(1)),
            action(vec![1], vec![0], 2, None),
            action(vec![0], vec![], 1, None),
            action(vec![2], vec![], 1, None),
            action(vec![3], vec![], 2, None),
        ],
        goals: vec![goal(vec![0, 1], 100), goal(vec![2], 2), goal(vec![3], 25)],
    };
    let x = p.exact(1000).unwrap();
    assert_eq!(x.value, 100);
    assert_eq!(x.order, vec![0, 1]);
    assert_eq!(p.score(&[0, 2]).unwrap().value, 0);
    assert!(p.score(&[3, 0, 1]).is_err());
    assert_eq!(p.beam(8, 1000).unwrap().value, 100);
    assert!(p.exact(1).is_err());
    // Increasing marginal return disproves submodularity for AND goals.
    assert_eq!(p.score(&[0]).unwrap().value, 0);
    assert_eq!(p.score(&[0, 1]).unwrap().value, 100);
}
#[test]
fn maximin_is_not_average() {
    let p = Problem {
        knowledge: 3,
        initial: vec![],
        budget: 1,
        actions: (0..3).map(|i| action(vec![i], vec![], 1, None)).collect(),
        goals: (0..3).map(|i| goal(vec![i], 1)).collect(),
    };
    let x = p
        .robust_exact(&[vec![100, 0, 45], vec![0, 100, 45]], 100)
        .unwrap();
    assert_eq!(x.order, vec![2]);
    assert_eq!(x.value, 45);
    assert!(p.robust_exact(&[vec![1]], 100).is_err());
}

fn dynamic() -> DynamicProblem {
    DynamicProblem {
        static_problem: Problem {
            knowledge: 2,
            initial: vec![],
            budget: 2,
            actions: vec![
                action(vec![0], vec![], 1, None),
                action(vec![1], vec![], 1, None),
            ],
            goals: vec![goal(vec![0], 3), goal(vec![1], 2), goal(vec![0, 1], 5)],
        },
        horizon: 3,
        interruption_every: 0,
        interruption_duration: 0,
        strength_cap: 4,
        success_gain: 3,
        failure_gain: 1,
        retention_threshold: 2,
        mode: Mode::Stochastic,
        worlds: vec![
            World {
                strength: vec![2, 0],
                prior: 1,
            },
            World {
                strength: vec![0, 2],
                prior: 1,
            },
        ],
    }
}

// Independent nonmemoized policy-tree enumeration. Explicit worlds with
// unnormalized f64 dyadic masses; no bit masks or fixed-horizon integer scaling.
fn brute(
    p: &DynamicProblem,
    worlds: &[(Vec<u8>, f64)],
    practiced: &[bool],
    now: u32,
    spent: u32,
    reviews: u32,
) -> f64 {
    let terminal = worlds
        .iter()
        .map(|(s, m)| {
            m * p
                .static_problem
                .goals
                .iter()
                .filter(|g| {
                    g.requires.iter().all(|&c| {
                        u32::from(s[c as usize])
                            >= u32::from(p.retention_threshold) + p.horizon - now
                    })
                })
                .map(|g| g.value as f64)
                .sum::<f64>()
        })
        .sum::<f64>();
    if now == p.horizon || spent == p.static_problem.budget {
        return terminal;
    }
    let decay = |s: &[u8], dt: u32| {
        s.iter()
            .map(|&x| x.saturating_sub(dt as u8))
            .collect::<Vec<_>>()
    };
    let w: Vec<_> = worlds.iter().map(|(s, m)| (decay(s, 1), *m)).collect();
    let mut best = terminal.max(brute(p, &w, practiced, now + 1, spent, reviews));
    for a in &p.static_problem.actions {
        let end = now + a.cost;
        if end > p.horizon
            || spent + a.cost > p.static_problem.budget
            || a.deadline.is_some_and(|d| end > d)
            || !a.prerequisites.iter().all(|&c| practiced[c as usize])
        {
            continue;
        }
        let post = if p.interruption_every > 0 && (reviews + 1).is_multiple_of(p.interruption_every)
        {
            (end + p.interruption_duration).min(p.horizon)
        } else {
            end
        };
        let mut next_practiced = practiced.to_vec();
        for &c in &a.credits {
            next_practiced[c as usize] = true;
        }
        let mut total = 0.;
        let outcome_count = 1usize << a.credits.len();
        for outcome in 0..outcome_count {
            let answers: Vec<_> = (0..a.credits.len())
                .map(|j| outcome & (1 << j) != 0)
                .collect();
            let branch: Vec<_> = worlds
                .iter()
                .filter_map(|(s, m)| {
                    let prob = a
                        .credits
                        .iter()
                        .zip(&answers)
                        .map(|(&c, &ok)| {
                            let q = if p.mode == Mode::Deterministic {
                                1.
                            } else {
                                f64::from(s[c as usize].min(2)) / 2.
                            };
                            if ok { q } else { 1. - q }
                        })
                        .product::<f64>();
                    if prob == 0. {
                        return None;
                    }
                    let mut n = decay(s, a.cost);
                    for (&c, &ok) in a.credits.iter().zip(&answers) {
                        n[c as usize] = n[c as usize]
                            .saturating_add(if ok { p.success_gain } else { p.failure_gain })
                            .min(p.strength_cap);
                    }
                    Some((decay(&n, post - end), m * prob))
                })
                .collect();
            if !branch.is_empty() {
                total += brute(
                    p,
                    &branch,
                    &next_practiced,
                    post,
                    spent + a.cost,
                    reviews + 1,
                );
            }
        }
        best = best.max(total);
    }
    best
}
#[test]
fn independent_dynamic_belief_tree_parity() {
    let mut s = 91827u64;
    for i in 0..144 {
        let mut p = dynamic();
        p.horizon = 2 + (rng(&mut s) % 4) as u32;
        p.static_problem.budget = 1 + (rng(&mut s) % u64::from(p.horizon)) as u32;
        p.interruption_every = (rng(&mut s) % 3) as u32;
        p.interruption_duration = (rng(&mut s) % 3) as u32;
        p.mode = if i % 2 == 0 {
            Mode::Deterministic
        } else {
            Mode::Stochastic
        };
        if i >= 96 {
            p.static_problem.actions[0].credits = vec![0, 1];
        }
        p.static_problem.actions[0].deadline = if i % 3 == 0 { Some(2) } else { None };
        p.static_problem.actions[1].prerequisites = if i % 4 == 0 { vec![0] } else { vec![] };
        p.worlds[0].strength = vec![(rng(&mut s) % 5) as u8, (rng(&mut s) % 5) as u8];
        p.worlds[1].strength = vec![(rng(&mut s) % 5) as u8, (rng(&mut s) % 5) as u8];
        p.worlds[0].prior = 1 + (rng(&mut s) % 3) as u32;
        let worlds: Vec<_> = p
            .worlds
            .iter()
            .map(|w| (w.strength.clone(), f64::from(w.prior)))
            .collect();
        let expected = brute(&p, &worlds, &[false, false], 0, 0, 0)
            / worlds.iter().map(|(_, m)| m).sum::<f64>();
        let actual = p.solve(1_000_000).unwrap();
        assert!(
            (actual.numerator as f64 / actual.denominator as f64 - expected).abs() < 1e-10,
            "case {i}"
        );
        let bound = p.initially_omniscient(1_000_000).unwrap();
        assert!(bound.numerator >= actual.numerator);
        assert_eq!(bound.denominator, actual.denominator);
    }
}
#[test]
fn waiting_can_be_optimal_and_unknown_state_has_value() {
    let mut p = dynamic();
    p.mode = Mode::Deterministic;
    p.worlds = vec![World {
        strength: vec![0, 0],
        prior: 1,
    }];
    p.static_problem.budget = 1;
    p.static_problem.actions.truncate(1);
    p.horizon = 4;
    p.retention_threshold = 3;
    p.success_gain = 3;
    let v = p.solve(1000).unwrap();
    assert_eq!(v.first, Decision::Wait);
    assert_eq!(v.numerator, 3 * v.denominator);
    assert!(p.solve(1).is_err());
}

#[test]
fn independent_knapsack_matches_ordered_oracle() {
    let mut s = 871;
    for _ in 0..64 {
        let p = Problem {
            knowledge: 8,
            initial: vec![0],
            budget: 8,
            actions: (0..8)
                .map(|i| action(vec![i], vec![], 1 + (rng(&mut s) % 5) as u32, None))
                .collect(),
            goals: (0..8).map(|i| goal(vec![i], rng(&mut s) % 40)).collect(),
        };
        let exact = p.independent_knapsack(1000).unwrap();
        assert_eq!(exact.value, reference(&p));
        assert!(p.independent_knapsack(1).is_err());
    }
}

#[test]
fn conditional_adaptive_history_and_multicredit() {
    use plyrecall::optimization::dynamic::ObservedStep;
    let mut p = dynamic();
    p.mode = Mode::Stochastic;
    p.static_problem.actions[0].credits = vec![0, 1];
    p.worlds = vec![
        World {
            strength: vec![2, 0],
            prior: 1,
        },
        World {
            strength: vec![0, 2],
            prior: 1,
        },
    ];
    // Observing success for both is impossible in either world.
    assert!(
        p.solve_after(
            &[ObservedStep::Review {
                action: 0,
                successes: 3
            }],
            1000
        )
        .is_err()
    );
    let a = p
        .solve_after(
            &[ObservedStep::Review {
                action: 0,
                successes: 1,
            }],
            1000,
        )
        .unwrap();
    let b = p
        .solve_after(
            &[ObservedStep::Review {
                action: 0,
                successes: 2,
            }],
            1000,
        )
        .unwrap();
    let mut known = p.clone();
    known.worlds.truncate(1);
    let v = known
        .solve_after(
            &[ObservedStep::Review {
                action: 0,
                successes: 1,
            }],
            1000,
        )
        .unwrap();
    assert_eq!(a.numerator * v.denominator, v.numerator * a.denominator);
    assert!(b.denominator > 0);
    assert!(
        p.solve_after(
            &[ObservedStep::Review {
                action: 20,
                successes: 0
            }],
            1000
        )
        .is_err()
    );
    // Refuse unsupported arithmetic width instead of truncating.
    p.horizon = 24;
    p.static_problem.knowledge = 12;
    p.static_problem.actions[0].credits = (0..12).collect();
    for w in &mut p.worlds {
        w.strength.resize(12, 1);
    }
    assert!(p.solve(1000).is_err());
}

#[test]
fn exact_pareto_and_maximin_independent_ordered_oracle() {
    let mut s = 9181;
    for _ in 0..64 {
        let p = Problem {
            knowledge: 6,
            initial: vec![],
            budget: 5,
            actions: (0..6)
                .map(|i| {
                    action(
                        vec![i],
                        if i > 0 && rng(&mut s).is_multiple_of(2) {
                            vec![i - 1]
                        } else {
                            vec![]
                        },
                        1 + (rng(&mut s) % 3) as u32,
                        None,
                    )
                })
                .collect(),
            goals: (0..6).map(|i| goal(vec![i], rng(&mut s) % 30)).collect(),
        };
        let weights = vec![
            p.goals.iter().map(|g| g.value).collect::<Vec<_>>(),
            (0..6).map(|_| rng(&mut s) % 40).collect::<Vec<_>>(),
        ];
        let d = oracle::Instance {
            budget: p.budget,
            initial_credit: 0,
            actions: p
                .actions
                .iter()
                .map(|a| oracle::Action {
                    cost: a.cost,
                    prerequisites: mask(&a.prerequisites),
                    credit: mask(&a.credits),
                    deadline: a.deadline,
                })
                .collect(),
            goals: p
                .goals
                .iter()
                .enumerate()
                .map(|(i, g)| oracle::Goal {
                    requires: mask(&g.requires),
                    value: weights.iter().map(|w| w[i] as u32).collect(),
                })
                .collect(),
        };
        let expected = d.solve(100_000).unwrap();
        let actual = p.pareto_exact(&weights, 100_000).unwrap();
        let mut a: Vec<_> = actual
            .points
            .iter()
            .map(|p| (p.cost, p.values.clone()))
            .collect();
        a.sort();
        let mut b: Vec<_> = expected
            .outcomes
            .iter()
            .map(|p| (p.cost, p.value.clone()))
            .collect();
        b.sort();
        assert_eq!(a, b);
        let maximin = expected
            .outcomes
            .iter()
            .map(|o| *o.value.iter().min().unwrap())
            .max()
            .unwrap();
        assert_eq!(p.robust_exact(&weights, 100_000).unwrap().value, maximin);
        let approx = p.robust_candidates(&weights, 10).unwrap();
        assert!(approx.worst <= maximin);
        assert_eq!(
            p.robust_score(&approx.plan.order, &weights).unwrap(),
            approx
        );
    }
}
#[test]
fn forest_and_component_decompositions_match_independent_oracle() {
    let mut s = 7821;
    for _ in 0..96 {
        let p = Problem {
            knowledge: 8,
            initial: vec![],
            budget: 8,
            actions: (0..8)
                .map(|i| {
                    action(
                        vec![i],
                        if i > 0 && rng(&mut s).is_multiple_of(2) {
                            vec![(rng(&mut s) % u64::from(i)) as u32]
                        } else {
                            vec![]
                        },
                        1 + (rng(&mut s) % 4) as u32,
                        None,
                    )
                })
                .collect(),
            goals: (0..8).map(|i| goal(vec![i], rng(&mut s) % 50)).collect(),
        };
        let expected = reference(&p);
        assert_eq!(p.forest_exact(100_000).unwrap().value, expected);
        assert_eq!(p.component_exact(100_000).unwrap().value, expected);
    }
    // More than 64 total knowledge IDs, but forty independent two-credit components.
    let p = Problem {
        knowledge: 80,
        initial: vec![],
        budget: 12,
        actions: (0..80)
            .map(|i| {
                action(
                    vec![i],
                    if i % 2 == 1 { vec![i - 1] } else { vec![] },
                    1,
                    None,
                )
            })
            .collect(),
        goals: (0..40)
            .map(|i| goal(vec![2 * i, 2 * i + 1], u64::from(i + 1)))
            .collect(),
    };
    assert!(p.exact(100_000).is_err());
    assert_eq!(
        p.component_exact(100_000).unwrap().value,
        40 + 39 + 38 + 37 + 36 + 35
    );
    assert!(p.forest_exact(100_000).is_err());
    let mut forest = p.clone();
    forest.goals = (0..80).map(|i| goal(vec![i], 1)).collect();
    assert_eq!(forest.forest_exact(100_000).unwrap().value, 12);
    let mut cycle = forest.clone();
    cycle.actions[0].prerequisites = vec![1];
    assert!(cycle.forest_exact(100_000).is_err());
    let mut deadline = p.clone();
    deadline.actions[0].deadline = Some(1);
    assert!(deadline.component_exact(100_000).is_err());
}
#[test]
fn explicit_greedy_failure_and_incremental_unlock() {
    use plyrecall::optimization::indexed::PotentialIndex;
    let p = Problem {
        knowledge: 4,
        initial: vec![],
        budget: 2,
        actions: vec![
            action(vec![0], vec![], 1, None),
            action(vec![1], vec![0], 1, None),
            action(vec![2], vec![], 1, None),
            action(vec![3], vec![], 1, None),
        ],
        goals: vec![goal(vec![1], 1000), goal(vec![2], 1), goal(vec![3], 1)],
    };
    assert_eq!(p.exact(1000).unwrap().value, 1000);
    assert_eq!(p.indexed_potential(4).unwrap().plan.value, 2);
    assert_eq!(p.beam(4, 1000).unwrap().value, 1000);
    assert_eq!(p.beam(1, 1000).unwrap().value, 2);
    let mut index = PotentialIndex::new(&p).unwrap();
    assert!(!index.feasible(1));
    assert!(index.apply(1).is_err());
    assert_eq!(index.completed_gain(0), Some(0));
    index.apply(0).unwrap();
    assert!(index.feasible(1));
    assert_eq!(index.best_available(), Some(1));
    assert_eq!(index.completed_gain(1), Some(1000));
    assert_eq!(index.apply(1).unwrap(), 1000);
    assert_eq!(index.finish().plan.value, 1000);
}

#[test]
fn privileged_information_bound_is_strict() {
    let mut p = dynamic();
    p.horizon = 1;
    p.static_problem.budget = 1;
    p.success_gain = 2;
    p.failure_gain = 0;
    p.strength_cap = 3;
    p.retention_threshold = 2;
    p.static_problem.goals = vec![goal(vec![0], 1), goal(vec![1], 1)];
    let a = p.solve(100).unwrap();
    let b = p.initially_omniscient(100).unwrap();
    assert_eq!(a.numerator * 2, a.denominator);
    assert_eq!(b.numerator, b.denominator);
}

use plyrecall::optimization::markov::{Effect, MarkovProblem, TransferRule};
fn reference_markov_events(d: &[f64], probabilities: &[(u32, u8)], set: bool) -> Vec<f64> {
    let mut out = vec![0.; d.len()];
    // Enumerate complete independent coin vectors, then apply every event
    // to the original world. Distinct from the production bit convolution.
    for (world, &mass) in d.iter().enumerate() {
        for events in 0..1usize << probabilities.len() {
            let mut weight = mass;
            let mut next = world;
            for (j, &(bit, p)) in probabilities.iter().enumerate() {
                let q = f64::from(p) / 2.;
                if events & (1 << j) != 0 {
                    weight *= q;
                    if set {
                        next |= 1 << bit;
                    } else {
                        next &= !(1 << bit);
                    }
                } else {
                    weight *= 1. - q;
                }
            }
            out[next] += weight;
        }
    }
    out
}
fn ref_markov_decay(p: &MarkovProblem, mut d: Vec<f64>, dt: u32) -> Vec<f64> {
    let events: Vec<_> = p
        .forget
        .iter()
        .enumerate()
        .map(|(i, &v)| (i as u32, v))
        .collect();
    for _ in 0..dt {
        d = reference_markov_events(&d, &events, false);
    }
    d
}
fn brute_markov(
    p: &MarkovProblem,
    d: &[f64],
    practiced: u64,
    now: u32,
    spent: u32,
    reviews: u32,
) -> f64 {
    let final_dist = ref_markov_decay(p, d.to_vec(), p.horizon - now);
    let mut best = final_dist
        .iter()
        .enumerate()
        .map(|(m, &w)| {
            w * p
                .problem
                .goals
                .iter()
                .filter(|g| m as u64 & mask(&g.requires) == mask(&g.requires))
                .map(|g| g.value as f64)
                .sum::<f64>()
        })
        .sum::<f64>();
    if now >= p.horizon || spent >= p.problem.budget {
        return best;
    }
    best = best.max(brute_markov(
        p,
        &ref_markov_decay(p, d.to_vec(), 1),
        practiced,
        now + 1,
        spent,
        reviews,
    ));
    for a in &p.problem.actions {
        let end = now + a.cost;
        if end > p.horizon
            || spent + a.cost > p.problem.budget
            || a.deadline.is_some_and(|x| end > x)
            || practiced & mask(&a.prerequisites) != mask(&a.prerequisites)
        {
            continue;
        }
        let after =
            if p.interruption_every > 0 && (reviews + 1).is_multiple_of(p.interruption_every) {
                (end + p.interruption_duration).min(p.horizon)
            } else {
                end
            };
        let mut expected = 0.;
        for observed in 0..1usize << a.credits.len() {
            let mut conditioned = d.to_vec();
            for (m, w) in conditioned.iter_mut().enumerate() {
                let obs = a
                    .credits
                    .iter()
                    .enumerate()
                    .fold(0, |v, (i, &c)| v | (((m >> c) & 1) << i));
                if obs != observed {
                    *w = 0.;
                }
            }
            if conditioned.iter().all(|&x| x == 0.) {
                continue;
            }
            let after_decay = ref_markov_decay(p, conditioned, a.cost);
            let events: Vec<_> = a
                .credits
                .iter()
                .enumerate()
                .map(|(i, &c)| {
                    (
                        c,
                        if observed & (1 << i) != 0 {
                            p.learn_recalled[c as usize]
                        } else {
                            p.learn_failed[c as usize]
                        },
                    )
                })
                .collect();
            let after_learning = reference_markov_events(&after_decay, &events, true);
            let mut transferred = vec![0.; d.len()];
            for (m, w) in after_learning.into_iter().enumerate() {
                let mut next = m;
                for r in &p.transfer {
                    if a.credits.contains(&r.source) && !a.credits.contains(&r.target) {
                        match r.effect {
                            Effect::Gain => next |= 1 << r.target,
                            Effect::Loss => next &= !(1 << r.target),
                        }
                    }
                }
                transferred[next] += w;
            }
            let next = ref_markov_decay(p, transferred, after - end);
            expected += brute_markov(
                p,
                &next,
                practiced | mask(&a.credits),
                after,
                spent + a.cost,
                reviews + 1,
            );
        }
        best = best.max(expected);
    }
    best
}
#[test]
fn hidden_markov_learning_and_forgetting_independent_parity() {
    let mut s = 8712;
    for i in 0..48 {
        let horizon = 2 + (rng(&mut s) % 3) as u32;
        let p = MarkovProblem {
            problem: Problem {
                knowledge: 2,
                initial: vec![],
                budget: 1 + (rng(&mut s) % u64::from(horizon)) as u32,
                actions: vec![
                    action(vec![0], vec![], 1, None),
                    action(
                        if i % 2 == 0 { vec![1] } else { vec![0, 1] },
                        vec![],
                        1,
                        Some(horizon),
                    ),
                ],
                goals: vec![goal(vec![0], 2), goal(vec![1], 3), goal(vec![0, 1], 5)],
            },
            horizon,
            interruption_every: if i % 4 == 0 { 1 } else { 0 },
            interruption_duration: 1,
            forget: (0..2).map(|_| (rng(&mut s) % 3) as u8).collect(),
            learn_recalled: (0..2).map(|_| (rng(&mut s) % 3) as u8).collect(),
            learn_failed: (0..2).map(|_| (rng(&mut s) % 3) as u8).collect(),
            transfer: match i % 3 {
                0 => vec![],
                1 => vec![TransferRule {
                    source: 0,
                    target: 1,
                    effect: Effect::Gain,
                }],
                _ => vec![TransferRule {
                    source: 0,
                    target: 1,
                    effect: Effect::Loss,
                }],
            },
            prior: vec![(0, 1), (1, 2), (2, 1)],
        };
        let d = vec![0.25, 0.5, 0.25, 0.];
        let expected = brute_markov(&p, &d, 0, 0, 0, 0);
        let actual = p.solve(100_000).unwrap();
        assert!(
            (actual.numerator as f64 / actual.denominator as f64 - expected).abs() < 1e-10,
            "Markov case {i}"
        );
        let upper = p.initially_omniscient(100_000).unwrap();
        assert!(upper.numerator >= actual.numerator);
        assert_eq!(upper.denominator, actual.denominator);
    }
}
