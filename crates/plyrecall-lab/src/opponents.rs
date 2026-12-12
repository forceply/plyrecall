//! Agent I adapter for E's versioned Phase 2 contract. Evaluator route laws are
//! private and separate from policy-facing estimates; neither predicts recall.
use crate::phase2::Opponent;
use plyrecall::{
    reach::{self, Edge, EventExposure, Node},
    research::{PROBABILITY_SCALE, Repertoire, Version},
};
/// Conditional probability over explicitly mutually exclusive goal routes.
/// Missing route mass remains visible; it is not evidence of learner failure.
#[derive(Clone, Debug)]
pub struct RouteDistribution {
    weights: Vec<u32>,
    pub covered_mass: f64,
}
impl RouteDistribution {
    pub fn from_disjoint_probabilities(p: &[f64]) -> Result<Self, String> {
        if p.is_empty() || p.iter().any(|x| !x.is_finite() || *x < 0. || *x > 1.) {
            return Err("invalid route masses".into());
        }
        let sum = p.iter().sum::<f64>();
        if sum <= 0. || sum > 1. + 1e-12 {
            return Err("invalid covered route mass".into());
        }
        let scaled: Vec<_> = p
            .iter()
            .map(|x| x / sum * f64::from(PROBABILITY_SCALE))
            .collect();
        let mut weights: Vec<_> = scaled.iter().map(|x| x.floor() as u32).collect();
        let assigned = weights.iter().sum::<u32>();
        let remaining = PROBABILITY_SCALE
            .checked_sub(assigned)
            .ok_or("route rounding overflow")?;
        let mut order: Vec<_> = (0..weights.len()).collect();
        order.sort_by(|&a, &b| {
            (scaled[b] - f64::from(weights[b]))
                .total_cmp(&(scaled[a] - f64::from(weights[a])))
                .then(a.cmp(&b))
        });
        if remaining as usize > order.len() {
            return Err("route rounding residual".into());
        }
        for i in order.into_iter().take(remaining as usize) {
            weights[i] += 1;
        }
        Ok(Self {
            weights,
            covered_mass: sum.min(1.),
        })
    }
    pub fn weights(&self) -> &[u32] {
        &self.weights
    }
}
/// Private synthetic regime. Caller freezes stable and shifted distributions
/// independently of public estimates. Shift cutoff refers to evaluation horizon.
pub struct RouteLaw {
    pub stable: RouteDistribution,
    pub shift: Option<(u32, RouteDistribution)>,
}
impl Opponent for RouteLaw {
    fn identity(&self) -> Version {
        Version {
            id: if self.shift.is_some() {
                "agent-i-route-shift"
            } else {
                "agent-i-route-stable"
            },
            version: "1.0.0",
        }
    }
    fn weights(&self, goal_count: usize, horizon: u32) -> Result<Vec<u32>, String> {
        if self.stable.weights.len() != goal_count
            || self
                .shift
                .as_ref()
                .is_some_and(|(_, p)| p.weights.len() != goal_count)
        {
            return Err("goal route count mismatch".into());
        }
        let distribution = self
            .shift
            .as_ref()
            .filter(|(at, _)| horizon >= *at)
            .map_or(&self.stable, |(_, d)| d);
        Ok(distribution.weights.clone())
    }
}
type GraphMapping = (Vec<Node>, Vec<(usize, usize)>);
fn graph(r: &Repertoire, p: &[f64]) -> Result<GraphMapping, String> {
    if p.len() != r.edges.len() || r.root >= r.nodes {
        return Err("graph probability alignment".into());
    }
    let mut nodes: Vec<_> = (0..r.nodes)
        .map(|_| Node {
            required_decision: false,
            edges: vec![],
        })
        .collect();
    let mut mapping = Vec::with_capacity(r.edges.len());
    for (i, e) in r.edges.iter().enumerate() {
        let (a, b) = (e.from as usize, e.to as usize);
        if a >= nodes.len() || b >= nodes.len() {
            return Err("invalid edge endpoints".into());
        }
        mapping.push((a, nodes[a].edges.len()));
        nodes[a].edges.push(Edge {
            to: Some(b),
            probability: p[i],
        });
    }
    Ok((nodes, mapping))
}
/// Only prefix-free distinct paths are mutually exclusive in a route sample.
/// Prefix/nested goals must not be normalized into an apparently categorical law.
pub fn goal_routes(r: &Repertoire, p: &[f64]) -> Result<RouteDistribution, String> {
    let (nodes, mapping) = graph(r, p)?;
    let mut paths = Vec::with_capacity(r.goals.len());
    let mut probabilities = Vec::with_capacity(r.goals.len());
    for goal in &r.goals {
        let path = &r.paths.get(goal.index()).ok_or("invalid goal")?.edges;
        if path.is_empty() {
            return Err("empty goal path".into());
        }
        let mut at = r.root as usize;
        let mut seq = Vec::new();
        for &edge in path {
            let (a, local) = *mapping.get(edge as usize).ok_or("invalid path edge")?;
            if a != at {
                return Err("disconnected path".into());
            }
            at = r.edges[edge as usize].to as usize;
            seq.push(local);
        }
        probabilities.push(
            reach::variation_probability(&nodes, r.root as usize, &seq).map_err(str::to_owned)?,
        );
        paths.push(path);
    }
    // Sorted sequences make all possible prefix collisions adjacent.
    paths.sort_unstable();
    if paths.windows(2).any(|w| w[1].starts_with(w[0])) {
        return Err("overlapping goal routes".into());
    }
    RouteDistribution::from_disjoint_probabilities(&probabilities)
}
/// Public relevance from a separately supplied PUBLIC estimated edge law.
/// A KnowledgeId credited on multiple edges is one event union, not a sum
/// of overlapping path marginals. No evaluator-private RouteLaw input.
pub fn public_relevance(
    r: &Repertoire,
    public_edge_probabilities: &[f64],
    horizon: usize,
) -> Result<Vec<EventExposure>, String> {
    let (nodes, mapping) = graph(r, public_edge_probabilities)?;
    let mut events = vec![vec![]; r.knowledge_count as usize];
    for (i, e) in r.edges.iter().enumerate() {
        if let Some(k) = e.knowledge {
            events
                .get_mut(k.index())
                .ok_or("invalid knowledge ID")?
                .push(mapping[i]);
        }
    }
    reach::event_exposure(&nodes, r.root as usize, horizon, &events).map_err(str::to_owned)
}
/// Evaluator-only sensitivity metric. Compare private and public categorical
/// distributions; do not pass either result or private law into policy.
pub fn route_total_variation(
    estimated: &RouteDistribution,
    actual: &RouteDistribution,
) -> Result<f64, String> {
    if estimated.weights.len() != actual.weights.len() {
        return Err("route alignment mismatch".into());
    }
    Ok(estimated
        .weights
        .iter()
        .zip(&actual.weights)
        .map(|(a, b)| a.abs_diff(*b) as f64)
        .sum::<f64>()
        / (2. * f64::from(PROBABILITY_SCALE)))
}
#[cfg(test)]
mod tests {
    use super::*;
    use plyrecall::research::{Edge as E, KnowledgeId, Path, PathId};
    fn graph_fixture() -> Repertoire {
        Repertoire {
            nodes: 4,
            root: 0,
            knowledge_count: 1,
            edges: vec![
                E {
                    from: 0,
                    to: 1,
                    knowledge: Some(KnowledgeId(0)),
                },
                E {
                    from: 0,
                    to: 2,
                    knowledge: None,
                },
                E {
                    from: 1,
                    to: 3,
                    knowledge: Some(KnowledgeId(0)),
                },
                E {
                    from: 2,
                    to: 3,
                    knowledge: Some(KnowledgeId(0)),
                },
            ],
            paths: vec![
                Path {
                    edges: vec![0, 2],
                    knowledge: vec![KnowledgeId(0)],
                },
                Path {
                    edges: vec![1, 3],
                    knowledge: vec![KnowledgeId(0)],
                },
            ],
            actions: vec![],
            goals: vec![PathId(0), PathId(1)],
        }
    }
    #[test]
    fn route_laws_shift_without_changing_public_relevance() {
        let r = graph_fixture();
        let public = [0.6, 0.3, 1., 1.];
        let estimate = goal_routes(&r, &public).unwrap();
        assert!((estimate.covered_mass - 0.9).abs() < 1e-12);
        assert_eq!(estimate.weights(), &[666667, 333333]);
        let shifted = goal_routes(&r, &[0.1, 0.8, 1., 1.]).unwrap();
        let law = RouteLaw {
            stable: estimate.clone(),
            shift: Some((100, shifted.clone())),
        };
        assert_eq!(law.weights(2, 99).unwrap(), estimate.weights());
        assert_eq!(law.weights(2, 100).unwrap(), shifted.weights());
        assert!(route_total_variation(&estimate, &shifted).unwrap() > 0.5);
        let relevance = public_relevance(&r, &public, 2).unwrap();
        assert!((relevance[0].first_hit - 0.9).abs() < 1e-12);
        assert!((relevance[0].expected_count - 1.5).abs() < 1e-12);
        assert_eq!(law.weights(2, 100).unwrap(), shifted.weights());
        assert_eq!(
            public_relevance(&r, &public, 2).unwrap()[0].first_hit,
            relevance[0].first_hit
        );
        assert!(law.weights(3, 100).is_err());
    }
    #[test]
    fn overlapping_routes_rejected() {
        let mut r = graph_fixture();
        r.paths[1].edges = vec![0];
        assert!(goal_routes(&r, &[0.6, 0.3, 1., 1.]).is_err());
    }
}
