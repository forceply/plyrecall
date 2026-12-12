//! Enumerate qualified experimental choices; does not start a learner session.
use plyrecall::{
    adaptive::{Config, Family},
    adaptive_temporal::{TemporalFamily, TemporalScheduler},
    reference::GraphGreedy,
    research::{Capabilities, Policy},
};

fn main() {
    let mut config = Config::new(Family::ItemGain);
    config.time_unit_seconds = 3600;
    let policies: [(&str, Box<dyn Policy>); 4] = [
        (
            "conservative experimental fallback",
            Box::new(GraphGreedy(false)),
        ),
        ("explicit weighted objective", Box::new(GraphGreedy(true))),
        (
            "opt-in item",
            Box::new(TemporalScheduler::new(TemporalFamily::Item, config, None)),
        ),
        (
            "opt-in graph",
            Box::new(TemporalScheduler::new(TemporalFamily::Graph, config, None)),
        ),
    ];
    for (status, policy) in policies {
        let identity = policy.identity();
        assert!(policy.capabilities().supports(Capabilities::ALL));
        println!("{} {}: {}", identity.id, identity.version, status);
    }
}
