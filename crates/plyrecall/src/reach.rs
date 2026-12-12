//! Finite-horizon graph reach, conditional on an explicit repertoire policy.
//! Each canonical position appears once; edges to None represent exit/stop.
use crate::opponent::Result;
#[derive(Clone, Copy, Debug)]
pub struct Edge {
    pub to: Option<usize>,
    pub probability: f64,
}
#[derive(Clone, Debug)]
pub struct Node {
    pub required_decision: bool,
    pub edges: Vec<Edge>,
}
#[derive(Clone, Debug)]
pub struct Reach {
    pub first_hit: Vec<f64>,
    pub expected_visits: Vec<f64>,
    pub expected_required_decisions: f64,
    pub covered_response_mass: Vec<f64>,
    pub exited_mass: f64,
    pub horizon_mass: f64,
}
fn validate(nodes: &[Node], root: usize) -> Result<()> {
    if root >= nodes.len() {
        return Err("invalid root");
    }
    for node in nodes {
        if node.edges.iter().any(|e| {
            !e.probability.is_finite()
                || !(0.0..=1.0).contains(&e.probability)
                || e.to.is_some_and(|i| i >= nodes.len())
        }) || node.edges.iter().map(|e| e.probability).sum::<f64>() > 1. + 1e-12
        {
            return Err("invalid graph transition");
        }
    }
    Ok(())
}
fn advance(nodes: &[Node], from: &[f64], next: &mut [f64], avoid: Option<usize>) -> f64 {
    next.fill(0.);
    let mut exits = 0.;
    for (i, node) in nodes.iter().enumerate() {
        let mass = from[i];
        if mass == 0. {
            continue;
        }
        let mut sent = 0.;
        for edge in &node.edges {
            let amount = mass * edge.probability;
            sent += amount;
            if let Some(j) = edge.to {
                if Some(j) != avoid {
                    next[j] += amount;
                }
            } else {
                exits += amount;
            }
        }
        exits += (mass - sent).max(0.);
    }
    exits
}
/// Horizon is the maximum number of transitions; includes the root at step zero.
/// For cycles exact first-hit uses absorbing-target propagation; no independence
/// assumption across paths. Expected visits deliberately count repetitions.
pub fn compute(nodes: &[Node], root: usize, horizon: usize) -> Result<Reach> {
    validate(nodes, root)?;
    let n = nodes.len();
    let edges = nodes.iter().map(|x| x.edges.len()).sum::<usize>();
    let mut indegree = vec![0usize; n];
    for node in nodes {
        for edge in &node.edges {
            if let Some(j) = edge.to
                && edge.probability > 0.
            {
                indegree[j] += 1;
            }
        }
    }
    let mut ready: Vec<_> = (0..n).filter(|&i| indegree[i] == 0).collect();
    let mut processed = 0;
    while let Some(i) = ready.pop() {
        processed += 1;
        for edge in &nodes[i].edges {
            if let Some(j) = edge.to
                && edge.probability > 0.
            {
                indegree[j] -= 1;
                if indegree[j] == 0 {
                    ready.push(j);
                }
            }
        }
    }
    let acyclic = processed == n;
    let work = (if acyclic { 1 } else { n })
        .checked_mul(n.saturating_add(edges))
        .and_then(|x| x.checked_mul(horizon.saturating_add(1)));
    if work.is_none_or(|x| x > 100_000_000) {
        return Err("exact reach work limit exceeded");
    }
    let mut current = vec![0.; n];
    current[root] = 1.;
    let mut next = vec![0.; n];
    let mut visits = vec![0.; n];
    let mut exits = 0.;
    for step in 0..=horizon {
        for (v, p) in visits.iter_mut().zip(&current) {
            *v += p;
        }
        if step < horizon {
            exits += advance(nodes, &current, &mut next, None);
            std::mem::swap(&mut current, &mut next);
        }
    }
    let horizon_mass = current.iter().sum();
    let mut hit = vec![0.; n];
    hit[root] = 1.;
    if acyclic {
        hit = visits.iter().map(|v| v.clamp(0., 1.)).collect();
    } else {
        for (target, h) in hit.iter_mut().enumerate() {
            if target == root || visits[target] == 0. {
                continue;
            }
            current.fill(0.);
            current[root] = 1.;
            for _ in 0..horizon {
                // Sum incoming target mass from still-unabsorbed trajectories.
                for (i, node) in nodes.iter().enumerate() {
                    for edge in &node.edges {
                        if edge.to == Some(target) {
                            *h += current[i] * edge.probability;
                        }
                    }
                }
                advance(nodes, &current, &mut next, Some(target));
                std::mem::swap(&mut current, &mut next);
            }
            *h = h.clamp(0., 1.);
        }
    }
    let decisions = nodes
        .iter()
        .zip(&visits)
        .filter(|(n, _)| n.required_decision)
        .map(|(_, v)| v)
        .sum();
    let covered = nodes
        .iter()
        .map(|n| {
            n.edges
                .iter()
                .filter(|e| e.to.is_some())
                .map(|e| e.probability)
                .sum()
        })
        .collect();
    Ok(Reach {
        first_hit: hit,
        expected_visits: visits,
        expected_required_decisions: decisions,
        covered_response_mass: covered,
        exited_mass: exits,
        horizon_mass,
    })
}
/// Scenario envelope, not a confidence interval. Caller supplies matched node
/// identities and complete joint scenarios (not independent edge intervals).
pub fn envelope(scenarios: &[Reach]) -> Result<Vec<(f64, f64)>> {
    let Some(first) = scenarios.first() else {
        return Err("empty scenarios");
    };
    let mut bounds: Vec<_> = first.first_hit.iter().map(|p| (*p, *p)).collect();
    for s in scenarios {
        if s.first_hit.len() != bounds.len() {
            return Err("scenario node mismatch");
        }
        for ((lo, hi), p) in bounds.iter_mut().zip(&s.first_hit) {
            if !p.is_finite() || !(0.0..=1.0).contains(p) {
                return Err("invalid scenario");
            }
            *lo = lo.min(*p);
            *hi = hi.max(*p);
        }
    }
    Ok(bounds)
}

/// Descriptive axes, not a scalar scheduling objective or human memory model.
#[derive(Clone, Debug)]
pub struct PracticalRelevance {
    pub encounter_probability: f64,
    pub repertoire_preference: Option<f64>,
    pub engine_quality_centipawns: Option<i32>,
    pub tactical_consequence: Option<f64>,
    pub strategic_importance: Option<f64>,
    pub acceptable_alternatives: Option<u16>,
    pub incorrect_response_severity: Option<f64>,
}
impl PracticalRelevance {
    pub fn validate(&self) -> Result<()> {
        if [
            Some(self.encounter_probability),
            self.repertoire_preference,
            self.tactical_consequence,
            self.strategic_importance,
            self.incorrect_response_severity,
        ]
        .into_iter()
        .flatten()
        .any(|v| !v.is_finite() || !(0.0..=1.0).contains(&v))
        {
            return Err("invalid relevance axis");
        }
        Ok(())
    }
}

/// Probability of following one exact edge-index sequence, not all transposing
/// routes to its final position. Empty path has probability one.
pub fn variation_probability(nodes: &[Node], root: usize, edges: &[usize]) -> Result<f64> {
    validate(nodes, root)?;
    let mut at = root;
    let mut mass = 1.;
    for (step, &index) in edges.iter().enumerate() {
        let edge = nodes[at].edges.get(index).ok_or("unknown variation edge")?;
        mass *= edge.probability;
        if let Some(next) = edge.to {
            at = next;
        } else if step + 1 != edges.len() {
            return Err("variation continues after exit");
        }
    }
    Ok(mass)
}
/// An event can be any union of edges (e.g. one canonical required response
/// appearing on multiple paths). Output is first occurrence and expected count.
/// Shared credit is not counted twice in first-hit probability.
#[derive(Clone, Copy, Debug, Default)]
pub struct EventExposure {
    pub first_hit: f64,
    pub expected_count: f64,
}
pub fn event_exposure(
    nodes: &[Node],
    root: usize,
    horizon: usize,
    events: &[Vec<(usize, usize)>],
) -> Result<Vec<EventExposure>> {
    validate(nodes, root)?;
    use std::collections::HashSet;
    let mut indegree = vec![0usize; nodes.len()];
    let edge_count = nodes.iter().map(|n| n.edges.len()).sum::<usize>();
    for node in nodes {
        for edge in &node.edges {
            if let Some(j) = edge.to
                && edge.probability > 0.
            {
                indegree[j] += 1;
            }
        }
    }
    let mut ready: Vec<_> = (0..nodes.len()).filter(|&i| indegree[i] == 0).collect();
    let mut seen = 0;
    while let Some(i) = ready.pop() {
        seen += 1;
        for edge in &nodes[i].edges {
            if let Some(j) = edge.to
                && edge.probability > 0.
            {
                indegree[j] -= 1;
                if indegree[j] == 0 {
                    ready.push(j);
                }
            }
        }
    }
    let dag = seen == nodes.len();
    let mut sets = Vec::with_capacity(events.len());
    for event in events {
        let mut set = HashSet::new();
        for &(i, e) in event {
            if nodes.get(i).and_then(|n| n.edges.get(e)).is_none() || !set.insert((i, e)) {
                return Err("invalid or duplicate event edge");
            }
        }
        sets.push(set);
    }
    let expensive = sets
        .iter()
        .filter(|s| !s.is_empty() && (!dag || s.len() > 1))
        .count();
    let work = expensive
        .saturating_add(1)
        .saturating_mul(nodes.len().saturating_add(edge_count))
        .saturating_mul(horizon.saturating_add(1));
    if work > 100_000_000 {
        return Err("exact event reach work limit exceeded");
    }
    let mut current = vec![0.; nodes.len()];
    let mut next = vec![0.; nodes.len()];
    let mut sources = vec![0.; nodes.len()];
    current[root] = 1.;
    for _ in 0..horizon {
        for (a, p) in sources.iter_mut().zip(&current) {
            *a += p;
        }
        advance(nodes, &current, &mut next, None);
        std::mem::swap(&mut current, &mut next);
    }
    let mut result = Vec::with_capacity(sets.len());
    for (event, set) in events.iter().zip(&sets) {
        let count = event
            .iter()
            .map(|&(i, e)| sources[i] * nodes[i].edges[e].probability)
            .sum::<f64>();
        let mut hit = 0.;
        if dag && event.len() == 1 {
            hit = count;
        } else if !event.is_empty() && count > 0. {
            current.fill(0.);
            current[root] = 1.;
            for _ in 0..horizon {
                next.fill(0.);
                for (i, node) in nodes.iter().enumerate() {
                    if current[i] == 0. {
                        continue;
                    }
                    for (e, edge) in node.edges.iter().enumerate() {
                        let mass = current[i] * edge.probability;
                        if set.contains(&(i, e)) {
                            hit += mass;
                        } else if let Some(j) = edge.to {
                            next[j] += mass;
                        }
                    }
                }
                std::mem::swap(&mut current, &mut next);
            }
        }
        result.push(EventExposure {
            first_hit: hit.clamp(0., 1.),
            expected_count: count,
        });
    }
    Ok(result)
}
