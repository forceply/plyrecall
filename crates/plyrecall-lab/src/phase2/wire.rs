//! Phase 2 trusted/isolatable external policy wire. Never sends evaluator state.
use crate::external::Bridge;
use plyrecall::research::*;
use serde::Deserialize;
use serde_json::{Value, json};

pub struct ExternalPolicy {
    bridge: Bridge,
    version: Version,
    capabilities: Capabilities,
}
fn cost(c: Cost) -> Value {
    json!({"retrieval_or_exposure":c.retrieval_or_exposure,"navigation":c.navigation,
        "entry":c.entry,"feedback":c.feedback,"accessibility":c.accessibility})
}
fn caps(c: Capabilities) -> Value {
    json!({"graph":c.graph,"exposure":c.exposure,"variable_cost":c.variable_cost,"sessions":c.sessions})
}
fn ids(x: &[KnowledgeId]) -> Vec<u32> {
    x.iter().map(|k| k.0).collect()
}
pub fn public_payload(v: &PublicView<'_>) -> Value {
    let r = v.repertoire;
    json!({"api_version":API_VERSION,
        "now":v.now,"remaining_budget":v.remaining_budget,"horizon":v.horizon,
        "session_remaining":v.session_remaining,"study_window_end":v.study_window_end,
        "opportunity_elapsed":v.opportunity_elapsed,"opportunity_total":v.opportunity_total,"forecast_horizon":v.forecast_horizon,"study_interruptions":v.study_interruptions,"public_goal_weights":v.public_goal_weights,"secondary_horizons":v.secondary_horizons,"action_deadlines":v.action_deadlines,
        "initial_practiced":ids(v.initial_practiced),
        "available":v.available.iter().map(|a|a.0).collect::<Vec<_>>(),
        "repertoire":{"nodes":r.nodes,"root":r.root,"knowledge_count":r.knowledge_count,
        "edges":r.edges.iter().map(|e|json!({"from":e.from,"to":e.to,"knowledge":e.knowledge.map(|k|k.0)})).collect::<Vec<_>>(),
        "paths":r.paths.iter().map(|p|json!({"edges":p.edges,"knowledge":ids(&p.knowledge)})).collect::<Vec<_>>(),
        "actions":r.actions.iter().map(|a|json!({"path":a.path.0,"kind":match a.kind { PracticeKind::Retrieval=>"retrieval",PracticeKind::Exposure=>"exposure"},
            "prerequisites":ids(&a.prerequisites),"cost":{"minimum":cost(a.cost.minimum),"maximum":cost(a.cost.maximum)}})).collect::<Vec<_>>(),
        "goals":r.goals.iter().map(|p|p.0).collect::<Vec<_>>()},
        "history":v.history.iter().map(|o|json!({"action":o.action.0,"started":o.started,"completed":o.completed,"cost":cost(o.cost),
            "answers":o.answers.iter().map(|a|json!({"knowledge":a.knowledge.0,"recalled":a.recalled})).collect::<Vec<_>>() })).collect::<Vec<_>>()
    })
}
#[derive(Deserialize)]
#[serde(tag = "decision", rename_all = "snake_case", deny_unknown_fields)]
enum WireDecision {
    Practice { action: u32 },
    Wait { seconds: u32 },
    Stop,
}
impl ExternalPolicy {
    pub fn new(
        mut bridge: Bridge,
        version: Version,
        capabilities: Capabilities,
    ) -> Result<Self, String> {
        let identity = json!({"api_version":API_VERSION,"id":version.id,"version":version.version,"capabilities":caps(capabilities)});
        if bridge.request("phase2_policy_init", identity.clone())? != identity {
            return Err("phase2 external identity or capabilities mismatch".into());
        }
        Ok(Self {
            bridge,
            version,
            capabilities,
        })
    }
}
impl Policy for ExternalPolicy {
    fn identity(&self) -> Version {
        self.version
    }
    fn capabilities(&self) -> Capabilities {
        self.capabilities
    }
    fn choose(&mut self, v: PublicView<'_>) -> Result<Decision, String> {
        let d: WireDecision =
            serde_json::from_value(self.bridge.request("phase2_choose", public_payload(&v))?)
                .map_err(|e| e.to_string())?;
        Ok(match d {
            WireDecision::Practice { action } => Decision::Practice(ActionId(action)),
            WireDecision::Wait { seconds } => Decision::Wait(seconds),
            WireDecision::Stop => Decision::Stop,
        })
    }
}
