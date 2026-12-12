// Independent scripted policy with unequal cost reservations and interrupted horizon.
use plyrecall_lab::simulation::{self,Config,CostBounds,Decision,Learner,Policy,PublicView,ReviewCost,SCALE};
struct L(Vec<(u32,u32)>);
impl Learner for L {
    fn id(&self)->&str{"reviewer-learner"}
    fn probability(&self,_:u32,_:u32)->u32{SCALE}
    fn review(&mut self,i:u32,t:u32,ok:bool)->Result<(),String>{assert!(ok);self.0.push((i,t));Ok(())}
}
struct Cost(u32);
impl ReviewCost for Cost{
    fn bounds(&self,_:&Config,i:u32)->CostBounds{if i==0{CostBounds{minimum:6,maximum:9}}else{CostBounds{minimum:2,maximum:3}}}
    fn duration(&self,_:&Config,_:u64,_:u32,_:u32)->u32{self.0}
}
struct P(usize,bool);
impl Policy for P{
    fn id(&self)->&str{"reviewer-policy"}
    fn choose(&mut self,v:PublicView<'_>)->Result<Decision,String>{
        self.0+=1;
        assert_eq!(v.available_items,if self.0==1{&[1,2][..]}else{&[1,2][..]});
        if self.1{return Ok(Decision::Review(0))}
        Ok(match self.0{1=>Decision::Review(1),2=>Decision::Wait(1),3=>Decision::Review(2),_=>Decision::Stop})
    }
}
fn cfg()->Config{Config{items:3,horizon:12,budget:8,navigation:0,entry:0,feedback:0,accessibility:0,interruption_every:1,interruption_duration:1}}
#[test]
fn review_cost_charged_once_and_wait_interruption_separate(){
    let mut l=L(vec![]);
    let r=simulation::simulate(&cfg(),42,&mut l,&mut P(0,false),&Cost(2)).unwrap();
    assert_eq!(l.0,vec![(1,2),(2,6)]);
    assert_eq!((r.study_time,r.unused_budget,r.wait_time,r.interruption_time,r.elapsed_time),(4,4,1,2,7));
    assert_eq!(r.stop_reason,"policy_stop");assert_eq!(r.probe_successes,3);
}
#[test]
fn invalid_selection_and_cost_overrun_fail_closed(){
    let mut l=L(vec![]);
    assert_eq!(simulation::simulate(&cfg(),42,&mut l,&mut P(0,true),&Cost(2)).unwrap_err(),"policy returned unavailable item");
    assert_eq!(simulation::simulate(&cfg(),42,&mut l,&mut P(0,false),&Cost(4)).unwrap_err(),"actual cost outside public reservation");
    assert!(l.0.is_empty());
}

