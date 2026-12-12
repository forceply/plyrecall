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
        for ok in [true, false] {
            let branch: Vec<_> = worlds
                .iter()
                .filter_map(|(s, m)| {
                    let probability = if p.mode == Mode::Deterministic {
                        1.
                    } else {
                        f64::from(s[a.credits[0] as usize].min(2)) / 2.
                    };
                    let prob = if ok { probability } else { 1. - probability };
                    if prob == 0. {
                        return None;
                    }
                    let mut n = decay(s, a.cost);
                    for &c in &a.credits {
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
    for i in 0..96 {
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
