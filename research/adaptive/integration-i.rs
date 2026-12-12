//! Run only in disposable CI integration checkout with I's exact modules.
use plyrecall::{adaptive::{Config,Family},adaptive_temporal::{TemporalFamily,TemporalScheduler}};
use plyrecall_lab::{opponents::{goal_routes,public_relevance,RouteDistribution,RouteLaw},phase2::{self,fixtures::{self,Adjacent,Synthetic,Variable}}};
#[test]
fn exact_i_public_estimate_and_private_route_law_do_not_cross_boundary(){
    let s=fixtures::scenario("independent",3,24,86400,true,false,true).unwrap();
    let public=goal_routes(&s.repertoire,&[0.65,0.25,0.1]).unwrap();
    assert_eq!(public.weights(),&[650000,250000,100000]);
    assert_eq!(public_relevance(&s.repertoire,&[0.65,0.25,0.1],1).unwrap().len(),3);
    let stable=RouteDistribution::from_disjoint_probabilities(&[0.65,0.25,0.1]).unwrap();
    let shifted=RouteDistribution::from_disjoint_probabilities(&[0.1,0.25,0.65]).unwrap();
    let run=|shift:bool|{
        let mut c=Config::new(Family::ItemGain);c.time_unit_seconds=3600;
        let mut p=TemporalScheduler::new(TemporalFamily::Opponent,c,Some(public.weights().to_vec()));
        let mut learner=Synthetic::new(3,2);
        phase2::run(&s,&mut p,phase2::Environment{learner:&mut learner,transfer:&Adjacent{items:3,effect:0},opponent:&RouteLaw{stable:stable.clone(),shift:shift.then(||(1,shifted.clone()))},cost:&Variable},123).unwrap().0
    };
    let a=run(false);let b=run(true);
    assert_ne!(a.weights,b.weights);
    assert_eq!(a.observations,b.observations);
    assert_eq!(a.final_recall,b.final_recall);
    let nested=fixtures::scenario("linear",3,24,86400,false,false,false).unwrap();
    assert!(goal_routes(&nested.repertoire,&[1.,1.,1.]).is_err());
}
