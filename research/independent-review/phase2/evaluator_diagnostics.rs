//! Reviewer diagnostics for E 6472fdb. Passing reproduces specified limitations,
//! not acceptance of the candidate. No modifications to production code.
use plyrecall::research::*;
use plyrecall_lab::phase2::{self, fixtures::{scenario, Adjacent, Reach, Variable, First}, Environment, Learner};
use std::cell::RefCell;
struct Spy { calls: RefCell<Vec<(u32,u32)>> }
impl Learner for Spy {
    fn identity(&self)->Version { Version{id:"reviewer-zero",version:"1"} }
    fn probability(&self,k:KnowledgeId,now:u32)->Result<u32,String> {
        self.calls.borrow_mut().push((k.0,now)); Ok(0)
    }
    fn practice(&mut self,_:Answer,_:u32)->Result<(),String>{Ok(())}
    fn transfer(&mut self,_:KnowledgeId,_:i32,_:u32)->Result<(),String>{Ok(())}
}
fn run(s:&phase2::Scenario, p:&mut dyn Policy, l:&mut Spy)->phase2::Outcome {
    phase2::run(s,p,Environment{learner:l,transfer:&Adjacent{items:s.repertoire.knowledge_count,effect:0},opponent:&Reach(0),cost:&Variable},123).unwrap().0
}
fn spy()->Spy{Spy{calls:RefCell::new(vec![])}}
struct Stop;
impl Policy for Stop {
    fn identity(&self)->Version {Version{id:"reviewer-stop",version:"1"}}
    fn capabilities(&self)->Capabilities{Capabilities::ALL}
    fn choose(&mut self,_:PublicView<'_>)->Result<Decision,String>{Ok(Decision::Stop)}
}
#[test]
fn probe_uses_study_horizon_and_all_allocated_knowledge() {
    let mut s=scenario("independent",3,12,100,false,false,false).unwrap();
    s.repertoire.goals.truncate(1);
    let mut l=spy();
    let o=run(&s,&mut Stop,&mut l);
    assert_eq!(o.finished_at,0);
    assert_eq!(o.horizon,100);
    assert_eq!(*l.calls.borrow(),vec![(0,100),(1,100),(2,100)]);
    assert_eq!(o.final_recall.len(),3);
    assert_eq!(o.goal_sizes,vec![1]);
    println!("Reproduced: probe at study horizon; non-goal knowledge included in raw final_recall; scorer must explicitly deduplicate required goal IDs.");
}
#[test]
fn structurally_valid_self_prerequisite_is_unreachable() {
    let mut s=scenario("independent",2,12,100,false,false,false).unwrap();
    for a in &mut s.repertoire.actions {a.prerequisites=s.repertoire.paths[a.path.index()].knowledge.clone();}
    assert!(s.validate().is_ok());
    let o=run(&s,&mut First(false),&mut spy());
    assert!(o.observations.is_empty());
    assert_eq!(o.unused,12);
    println!("Reproduced: deadlocked prerequisite graph passes structural validation. Require declared stress fixture or reachability check.");
}
struct Select;
impl Policy for Select {
    fn identity(&self)->Version {Version{id:"reviewer-select",version:"1"}}
    fn capabilities(&self)->Capabilities{Capabilities::ALL}
    fn choose(&mut self,v:PublicView<'_>)->Result<Decision,String>{
        let desired=ActionId(v.history.len() as u32);
        Ok(if v.available.contains(&desired) && desired.0<2 {Decision::Practice(desired)}else{Decision::Stop})
    }
}
#[test]
fn unsuccessful_retrieval_unlocks_prerequisite() {
    let mut s=scenario("independent",2,12,100,false,false,false).unwrap();
    s.repertoire.actions[1].prerequisites=vec![KnowledgeId(0)];
    let o=run(&s,&mut Select,&mut spy());
    assert_eq!(o.observations.len(),2);
    assert_eq!(o.observations[0].answers[0].recalled,Some(false));
    assert_eq!(o.observations[1].action,ActionId(1));
    println!("Reproduced: prerequisite means attempted practice, not successful retrieval or mastery. This is valid only under explicitly named semantics.");
}
#[test]
fn passive_exposure_unlocks_prerequisite() {
    let mut s=scenario("independent",2,12,100,false,false,false).unwrap();
    s.repertoire.actions[0].kind=PracticeKind::Exposure;
    s.repertoire.actions[1].prerequisites=vec![KnowledgeId(0)];
    let o=run(&s,&mut Select,&mut spy());
    assert_eq!(o.observations.len(),2);
    assert_eq!(o.observations[0].answers[0].recalled,None);
    assert_eq!(o.observations[1].action,ActionId(1));
    println!("Reproduced: passive exposure unlocks practice prerequisite; not a demonstrated mastery gate.");
}
