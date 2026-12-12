//! E-owned engineering fixtures; not F/G/H/I candidate algorithms.
use super::*;
pub struct First(pub bool);
impl Policy for First {
    fn identity(&self) -> Version {
        Version {
            id: if self.0 {
                "fixture-cycle"
            } else {
                "fixture-first"
            },
            version: "1",
        }
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities::ALL
    }
    fn choose(&mut self, v: PublicView<'_>) -> Result<Decision, String> {
        if v.available.is_empty() {
            return Ok(if v.session_remaining < v.study_window_end - v.now {
                Decision::Wait(v.session_remaining)
            } else {
                Decision::Stop
            });
        }
        let index = if self.0 {
            v.history.len() % v.available.len()
        } else {
            0
        };
        Ok(Decision::Practice(v.available[index]))
    }
}
/// Independent assumed mechanisms: linear decay, rational decay, null, adverse.
pub struct Synthetic {
    family: u8,
    strength: Vec<u32>,
    last: Vec<u32>,
}
impl Synthetic {
    pub fn new(items: u32, family: u8) -> Self {
        Self {
            family,
            strength: vec![250_000; items as usize],
            last: vec![0; items as usize],
        }
    }
}
impl Learner for Synthetic {
    fn identity(&self) -> Version {
        Version {
            id: match self.family {
                0 => "linear",
                1 => "rational",
                2 => "null",
                _ => "adverse",
            },
            version: "1",
        }
    }
    fn probability(&self, k: KnowledgeId, now: u32) -> Result<u32, String> {
        let dt = now
            .checked_sub(self.last[k.index()])
            .ok_or("backward time")?;
        let x = self.strength[k.index()];
        Ok(match self.family {
            0 | 3 => x.saturating_sub(dt.saturating_mul(500)),
            1 => (u64::from(x) * 1000 / (1000 + u64::from(dt) * 8)) as u32,
            2 => 500_000,
            _ => return Err("unknown family".into()),
        })
    }
    fn practice(&mut self, a: Answer, completed: u32) -> Result<(), String> {
        let x = self.probability(a.knowledge, completed)?;
        let gain = match a.recalled {
            Some(true) => 150_000,
            Some(false) => 250_000,
            None => 80_000,
        };
        self.strength[a.knowledge.index()] = if self.family == 3 {
            x.saturating_sub(gain)
        } else {
            x.saturating_add(gain).min(PROBABILITY_SCALE)
        };
        self.last[a.knowledge.index()] = completed;
        Ok(())
    }
    fn transfer(&mut self, k: KnowledgeId, signed: i32, completed: u32) -> Result<(), String> {
        let x = self.probability(k, completed)?;
        self.strength[k.index()] =
            (i64::from(x) + i64::from(signed)).clamp(0, i64::from(PROBABILITY_SCALE)) as u32;
        self.last[k.index()] = completed;
        Ok(())
    }
}
pub struct Adjacent {
    pub items: u32,
    pub effect: i32,
}
impl Transfer for Adjacent {
    fn identity(&self) -> Version {
        Version {
            id: if self.effect > 0 {
                "positive"
            } else if self.effect < 0 {
                "negative"
            } else {
                "zero"
            },
            version: "1",
        }
    }
    fn effects(&self, direct: &[Answer]) -> Result<Vec<(KnowledgeId, i32)>, String> {
        if self.effect == 0 {
            return Ok(Vec::new());
        }
        let direct: BTreeSet<_> = direct.iter().map(|a| a.knowledge).collect();
        let targets: BTreeSet<_> = direct
            .iter()
            .map(|k| KnowledgeId((k.0 + 1) % self.items))
            .filter(|k| !direct.contains(k))
            .collect();
        Ok(targets.into_iter().map(|k| (k, self.effect)).collect())
    }
}
pub struct Reach(pub u8);
impl Opponent for Reach {
    fn identity(&self) -> Version {
        Version {
            id: match self.0 {
                0 => "uniform",
                1 => "head",
                _ => "tail",
            },
            version: "1",
        }
    }
    fn weights(&self, n: usize, _: u32) -> Result<Vec<u32>, String> {
        Ok((0..n)
            .map(|i| match self.0 {
                0 => 1,
                1 => (n - i) as u32,
                _ => (i + 1) as u32,
            })
            .collect())
    }
}
pub struct Variable;
impl CostModel for Variable {
    fn identity(&self) -> Version {
        Version {
            id: "bounded-component-cost",
            version: "1",
        }
    }
    fn actual(&self, _: ActionId, b: CostBounds, draw: u64) -> Result<Cost, String> {
        let delta = b.maximum.retrieval_or_exposure - b.minimum.retrieval_or_exposure;
        Ok(Cost {
            retrieval_or_exposure: b.minimum.retrieval_or_exposure
                + (draw % (u64::from(delta) + 1)) as u32,
            ..b.minimum
        })
    }
}

pub fn scenario(
    topology: &str,
    size: u32,
    budget: u32,
    horizon: u32,
    variable: bool,
    exposure: bool,
    sessions: bool,
) -> Result<Scenario, String> {
    if size == 0 || size > 10_000 {
        return Err("fixture size".into());
    }
    let mut r = Repertoire {
        nodes: 1,
        root: 0,
        knowledge_count: size,
        edges: vec![],
        paths: vec![],
        actions: vec![],
        goals: vec![],
    };
    let min = Cost {
        retrieval_or_exposure: 2,
        navigation: 1,
        entry: 1,
        feedback: 1,
        accessibility: 1,
    };
    let max = Cost {
        retrieval_or_exposure: if variable { 4 } else { 2 },
        ..min
    };
    let add_path = |r: &mut Repertoire, edges: Vec<u32>, knowledge: Vec<KnowledgeId>| {
        let p = PathId(r.paths.len() as u32);
        r.paths.push(Path { edges, knowledge });
        r.goals.push(p);
        r.actions.push(Action {
            path: p,
            kind: PracticeKind::Retrieval,
            prerequisites: vec![],
            cost: CostBounds {
                minimum: min,
                maximum: max,
            },
        });
        if exposure {
            r.actions.push(Action {
                path: p,
                kind: PracticeKind::Exposure,
                prerequisites: vec![],
                cost: CostBounds {
                    minimum: min,
                    maximum: max,
                },
            });
        }
    };
    match topology {
        "independent" => {
            r.nodes = size + 1;
            for i in 0..size {
                r.edges.push(Edge {
                    from: 0,
                    to: i + 1,
                    knowledge: Some(KnowledgeId(i)),
                });
                add_path(&mut r, vec![i], vec![KnowledgeId(i)]);
            }
        }
        "linear" => {
            if size > 128 {
                return Err("linear fixture extent".into());
            }
            r.nodes = size + 1;
            for i in 0..size {
                r.edges.push(Edge {
                    from: i,
                    to: i + 1,
                    knowledge: Some(KnowledgeId(i)),
                });
                add_path(
                    &mut r,
                    (0..=i).collect(),
                    (0..=i).map(KnowledgeId).collect(),
                );
            }
        }
        "branching" | "transposed" => {
            if size < 3 {
                return Err("graph needs >=3 items".into());
            }
            r.edges.push(Edge {
                from: 0,
                to: 1,
                knowledge: Some(KnowledgeId(0)),
            });
            // Common first credit; transposed paths also share a terminal node
            // and canonical second credit with a different sequence identity.
            for i in 1..size {
                let mid = i + 1;
                let terminal = if topology == "transposed" {
                    size + 1
                } else {
                    size + i
                };
                let a = r.edges.len() as u32;
                r.edges.push(Edge {
                    from: 1,
                    to: mid,
                    knowledge: Some(KnowledgeId(i)),
                });
                r.edges.push(Edge {
                    from: mid,
                    to: terminal,
                    knowledge: Some(KnowledgeId(0)),
                });
                add_path(
                    &mut r,
                    vec![0, a, a + 1],
                    vec![KnowledgeId(0), KnowledgeId(i)],
                );
            }
            // Compact node count to the actual contiguous set.
            r.nodes = if topology == "transposed" {
                size + 2
            } else {
                size * 2
            };
        }
        _ => return Err("unknown fixture topology".into()),
    }
    let interruptions = if sessions {
        vec![
            (horizon / 4, horizon / 4 + 3),
            (horizon / 2, horizon / 2 + 5),
        ]
    } else {
        vec![]
    };
    let s = Scenario {
        repertoire: r,
        budget,
        horizon,
        interruptions,
    };
    s.validate()?;
    Ok(s)
}

pub fn trial(
    s: &Scenario,
    cycle: bool,
    family: u8,
    transfer: i32,
    reach: u8,
    seed: u64,
) -> Result<(Outcome, Timing), String> {
    trial_with_options(
        s,
        &ExperimentOptions::for_scenario(s),
        cycle,
        family,
        transfer,
        reach,
        seed,
    )
}
#[allow(clippy::too_many_arguments)]
pub fn trial_with_options(
    s: &Scenario,
    options: &ExperimentOptions,
    cycle: bool,
    family: u8,
    transfer: i32,
    reach: u8,
    seed: u64,
) -> Result<(Outcome, Timing), String> {
    let mut policy = First(cycle);
    let mut learner = Synthetic::new(s.repertoire.knowledge_count, family);
    run_with_options(
        s,
        options,
        &mut policy,
        Environment {
            learner: &mut learner,
            transfer: &Adjacent {
                items: s.repertoire.knowledge_count,
                effect: transfer,
            },
            opponent: &Reach(reach),
            cost: &Variable,
        },
        seed,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Bad(Decision);
    impl Policy for Bad {
        fn identity(&self) -> Version {
            Version {
                id: "bad",
                version: "1",
            }
        }
        fn capabilities(&self) -> Capabilities {
            Capabilities::ALL
        }
        fn choose(&mut self, _: PublicView<'_>) -> Result<Decision, String> {
            Ok(self.0)
        }
    }
    #[test]
    fn paired_replay_and_accounting() {
        let s = scenario("transposed", 6, 30, 60, true, true, true).unwrap();
        let (a, _) = trial(&s, true, 0, 50_000, 1, 9).unwrap();
        let (b, _) = trial(&s, true, 0, 50_000, 1, 9).unwrap();
        assert_eq!(a, b);
        assert_eq!(a.actual.total().unwrap() + a.unused, a.allocated);
        assert_eq!(
            a.actual.total().unwrap() + a.waited + a.interrupted,
            a.finished_at
        );
        assert!(
            a.observations
                .iter()
                .any(|o| o.answers.iter().all(|x| x.recalled.is_none()))
        );
        assert!(a.observations.iter().all(|o| o.answers.len() == 2));
    }
    #[test]
    fn null_and_invalid_policy() {
        let s = scenario("independent", 5, 20, 40, true, false, false).unwrap();
        assert_eq!(
            trial(&s, false, 2, 0, 0, 8).unwrap().0.final_recall,
            trial(&s, true, 2, 0, 0, 8).unwrap().0.final_recall
        );
        for d in [
            Decision::Practice(ActionId(999)),
            Decision::Wait(0),
            Decision::Wait(41),
        ] {
            let mut learner = Synthetic::new(5, 0);
            let mut bad = Bad(d);
            assert!(
                run(
                    &s,
                    &mut bad,
                    Environment {
                        learner: &mut learner,
                        transfer: &Adjacent {
                            items: 5,
                            effect: 0
                        },
                        opponent: &Reach(0),
                        cost: &Variable
                    },
                    8
                )
                .is_err()
            );
        }
    }
    #[test]
    fn reject_bad_graph_and_cost() {
        let mut s = scenario("linear", 3, 20, 40, false, false, false).unwrap();
        s.repertoire.paths[1].knowledge.push(KnowledgeId(0));
        assert!(s.validate().is_err());
        let mut s = scenario("branching", 4, 20, 40, false, false, false).unwrap();
        s.repertoire.actions[0].cost.minimum.retrieval_or_exposure = 99;
        assert!(s.validate().is_err());
    }
    #[test]
    fn delayed_probe_and_inclusive_deadline() {
        let mut s = scenario("independent", 3, 12, 30, false, false, false).unwrap();
        s.horizon = 30 + 7 * 86400;
        s.repertoire.actions[1].prerequisites = vec![KnowledgeId(0)];
        let mut options = ExperimentOptions::for_scenario(&s);
        options.study_window_end = 30;
        options.secondary_horizons = vec![30 + 86400, 30 + 30 * 86400];
        options.action_deadlines = vec![Some(6), Some(12), Some(5)];
        let (a, _) = trial_with_options(&s, &options, false, 2, 0, 0, 19).unwrap();
        assert_eq!(
            a.observations.iter().map(|o| o.action).collect::<Vec<_>>(),
            vec![ActionId(0), ActionId(1)]
        );
        assert_eq!(a.finished_at, 12);
        assert_eq!(a.study_window_end, 30);
        assert_eq!(a.stop_reason, StopReason::AllocationExhausted);
        assert_eq!(a.secondary_assessments.len(), 2);
        for probe in &a.secondary_assessments {
            assert_eq!(probe.recall.len(), 3);
            for i in 0..3 {
                assert_eq!(
                    probe.recall[i],
                    sample(19, 25, i as u32, probe.horizon, 500_000)
                );
            }
        }
        options.max_decisions = 1;
        assert!(trial_with_options(&s, &options, false, 2, 0, 0, 19).is_err());
    }
}
