use plyrecall::{adaptive::{Config,Family as H,Scheduler}, optimization::phase2::{plan,Strategy}, reference::{GraphGreedy,Kind,Reference}, research::*};
use plyrecall_lab::{opponents::{RouteDistribution,RouteLaw},phase2::{self,fixtures::{scenario,Adjacent,Variable},ExperimentOptions,Environment},reference_environments::{Environment as Memory,Family}};
struct Optimizer;
impl Policy for Optimizer {
    fn identity(&self)->Version { Version{id:"g-static-exact",version:"1.0.0"} }
    fn capabilities(&self)->Capabilities {Capabilities::ALL}
    fn choose(&mut self,v:PublicView<'_>)->Result<Decision,String>{
        let values=vec![1;v.repertoire.goals.len()];
        Ok(plan(&v,&values,Strategy::Exact{state_limit:100000})?.next)
    }
}
fn main()->Result<(),String>{
    let mut runs=0;
    for topology in ["independent","transposed"] {
        let s=scenario(topology,6,30,604860,true,false,false)?;
        let mut opts=ExperimentOptions::for_scenario(&s);
        opts.study_window_end=60;
        opts.secondary_horizons=vec![86460,2592060];
        let n=s.repertoire.goals.len();
        let a=RouteDistribution::from_disjoint_probabilities(&vec![1.0/n as f64;n])?;
        let mut shifted=vec![0.;n]; shifted[n-1]=1.;
        let b=RouteDistribution::from_disjoint_probabilities(&shifted)?;
        for shift in [false,true] {
            let opponent=RouteLaw{stable:a.clone(),shift:shift.then(||(60,b.clone()))};
            for family in [Family::Exponential,Family::Power,Family::Null] {
                for policy_idx in 0..if topology=="independent" {5}else{4} {
                    let mut prior=None;
                    for _ in 0..2 {
                        let mut policy:Box<dyn Policy>=match policy_idx {
                            0=>Box::new(GraphGreedy(true)),
                            1=>Box::new(Optimizer),
                            2=>Box::new(Scheduler::new(Config::new(H::RobustTransfer),None)),
                            3=>Box::new(Scheduler::new(Config::new(H::GraphGain),None)),
                            _=>Box::new(Reference::new(Kind::Sm2,s.repertoire.knowledge_count,0.9,5)?),
                        };
                        let mut learner=Memory::new(family,s.repertoire.knowledge_count,1.,0.,0.2,42,false)?.with_initial_recall(0.2)?;
                        let transfer=Adjacent{items:s.repertoire.knowledge_count,effect:-100000};
                        let (out,_)=phase2::run_with_options(&s,&opts,policy.as_mut(),Environment{learner:&mut learner,transfer:&transfer,opponent:&opponent,cost:&Variable},123)?;
                        assert_eq!(out.actual.total().unwrap()+out.unused,out.allocated);
                        assert_eq!(out.horizon,604860);
                        if let Some(ref prev)=prior {assert_eq!(prev,&out);}else{prior=Some(out);}
                        runs+=1;
                    }
                }
            }
        }
    }
    println!("pinned F/G/H/I interoperability: {runs} successful runs including exact repeat replay; no scientific scores");
    Ok(())
}
