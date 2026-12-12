//! Independently authored tiny forward-enumeration references, no G memo/normalization.
use plyrecall::optimization::{Action,Goal,Problem,dynamic::{DynamicProblem,Mode,World,Decision},markov::{MarkovProblem,Effect,TransferRule}};
use plyrecall::reach::{self,Edge,Node};

type Mass=Vec<(Vec<u8>,f64)>;
fn value(p:&Problem,s:&[u8],threshold:u8)->f64{
 p.goals.iter().filter(|g|g.requires.iter().all(|&i|s[i as usize]>=threshold)).map(|g|g.value as f64).sum()
}
fn decay(s:&[u8],dt:u32)->Vec<u8>{s.iter().map(|&v|v.saturating_sub(dt as u8)).collect()}
fn static_walk(p:&Problem,covered:Vec<u8>,used:Vec<bool>,t:u32)->f64{
 let mut best=value(p,&covered,1);
 for (i,a) in p.actions.iter().enumerate(){
  let end=t+a.cost;
  if used[i]||end>p.budget||a.deadline.is_some_and(|d|end>d)||!a.prerequisites.iter().all(|&k|covered[k as usize]>0){continue}
  let mut c=covered.clone();let mut u=used.clone();u[i]=true;
  for &k in &a.credits{c[k as usize]=1}
  best=best.max(static_walk(p,c,u,end));
 }best
}
#[derive(Clone)]
struct State{t:u32,spent:u32,reviews:u32,practice:Vec<u8>,mass:Mass}
#[derive(Clone,Copy)]
enum Law<'a>{Strength(&'a DynamicProblem),Markov(&'a MarkovProblem)}
fn coin(m:Mass,k:usize,p:f64,set:u8)->Mass{
 let mut out=Vec::new();
 for (s,w) in m{if p<1.{out.push((s.clone(),w*(1.-p)));}if p>0.{let mut t=s;t[k]=set;out.push((t,w*p));}}
 out
}
fn age(l:Law<'_>,m:Mass,dt:u32)->Mass{
 match l{
 Law::Strength(_)=>m.into_iter().map(|(s,w)|(decay(&s,dt),w)).collect(),
 Law::Markov(x)=>{let mut z=m;for _ in 0..dt{for (k,&q) in x.forget.iter().enumerate(){z=coin(z,k,f64::from(q)/2.,0);}}z}
 }
}
fn walk(p:&Problem,l:Law<'_>,h:u32,every:u32,gap:u32,x:State)->Vec<(Decision,f64)>{
 let threshold=match l{Law::Strength(a)=>a.retention_threshold,Law::Markov(_)=>1};
 let terminal=age(l,x.mass.clone(),h-x.t).into_iter().map(|(s,w)|w*value(p,&s,threshold)).sum();
 let mut choices=vec![(Decision::Stop,terminal)];
 if x.t==h||x.spent==p.budget{return choices}
 let mut y=x.clone();y.t+=1;y.mass=age(l,y.mass,1);
 choices.push((Decision::Wait,best(walk(p,l,h,every,gap,y))));
 for (i,a) in p.actions.iter().enumerate(){
  let end=x.t+a.cost;
  if end>h||x.spent+a.cost>p.budget||a.deadline.is_some_and(|d|end>d)||!a.prerequisites.iter().all(|&k|x.practice[k as usize]>0){continue}
  let after=if every>0&&(x.reviews+1)%every==0{(end+gap).min(h)}else{end};
  let mut score=0.;
  for obs in 0..1usize<<a.credits.len(){
   let mut m=Vec::new();
   for (s,w) in &x.mass{
    let mut prob=*w;
    for (j,&k) in a.credits.iter().enumerate(){
     let success=obs&(1<<j)!=0;
     let pr=match l{Law::Strength(d)=>if d.mode==Mode::Deterministic{1.}else{f64::from(s[k as usize].min(2))/2.},Law::Markov(_)=>f64::from(s[k as usize])};
     prob*=if success{pr}else{1.-pr};
    }
    if prob>0.{m.push((s.clone(),prob));}
   }
   if m.is_empty(){continue}
   m=age(l,m,a.cost);
   match l{
    Law::Strength(d)=>{for (s,_) in &mut m{for (j,&k) in a.credits.iter().enumerate(){let g=if obs&(1<<j)!=0{d.success_gain}else{d.failure_gain};s[k as usize]=s[k as usize].saturating_add(g).min(d.strength_cap);}}},
    Law::Markov(d)=>{
     for (j,&k) in a.credits.iter().enumerate(){let q=if obs&(1<<j)!=0{d.learn_recalled[k as usize]}else{d.learn_failed[k as usize]};m=coin(m,k as usize,f64::from(q)/2.,1);}
     for r in &d.transfer{if a.credits.contains(&r.source)&&!a.credits.contains(&r.target){for (s,_) in &mut m{s[r.target as usize]=if r.effect==Effect::Gain{1}else{0};}}}
    }
   }
   let mut practice=x.practice.clone();for &k in &a.credits{practice[k as usize]=1;}
   let z=State{t:after,spent:x.spent+a.cost,reviews:x.reviews+1,practice,mass:age(l,m,after-end)};
   score+=best(walk(p,l,h,every,gap,z));
  }
  choices.push((Decision::Review(i),score));
 }
 choices
}
fn best(xs:Vec<(Decision,f64)>)->f64{xs.into_iter().map(|(_,v)|v).fold(0.,f64::max)}
fn state(p:&Problem,mass:Mass)->State{
 let mut practice=vec![0;p.knowledge as usize];for &i in &p.initial{practice[i as usize]=1;}
 State{t:0,spent:0,reviews:0,practice,mass}
}
fn eq(a:f64,b:f64){assert!((a-b).abs()<1e-10,"{a} != {b}")}
fn problem(seed:u32)->Problem{
 let initial=if seed%5==0{vec![0]}else{vec![]};
 Problem{knowledge:2,initial,actions:vec![
 Action{credits:vec![0],prerequisites:vec![],cost:1,deadline:if seed%3==0{Some(2)}else{None}},
 Action{credits:vec![1],prerequisites:if seed%2==0{vec![0]}else{vec![]},cost:1+seed%2,deadline:None},
 Action{credits:vec![0,1],prerequisites:vec![],cost:2,deadline:if seed%7==0{Some(2)}else{None}}],
 goals:vec![Goal{requires:vec![0],value:1},Goal{requires:vec![1],value:u64::from(1+seed%3)},Goal{requires:vec![0,1],value:3}],budget:2+seed%2}
}
#[test]
fn independent_static_64(){
 for i in 0..64{
  let p=problem(i);let x=state(&p,vec![]);let v=static_walk(&p,x.practice,vec![false;p.actions.len()],0);
  for plan in [p.exact(100000).unwrap(),p.branch_bound(100000).unwrap()]{eq(plan.value as f64,v);eq(p.score(&plan.order).unwrap().value as f64,v);}
 }
}
#[test]
fn independent_integer_strength_48(){
 for i in 0..48{
  let p=problem(i);
  let d=DynamicProblem{static_problem:p.clone(),horizon:3+i%2,interruption_every:i%3,interruption_duration:1,strength_cap:5,success_gain:2+i as u8%2,failure_gain:1+i as u8%3,retention_threshold:1+i as u8%2,mode:if i%4==0{Mode::Deterministic}else{Mode::Stochastic},worlds:vec![World{strength:vec![i as u8%3,1],prior:1},World{strength:vec![2,((i+1)%3) as u8],prior:1}]};
  let m=d.worlds.iter().map(|w|(w.strength.clone(),0.5)).collect();
  let choices=walk(&p,Law::Strength(&d),d.horizon,d.interruption_every,d.interruption_duration,state(&p,m));
  let got=d.solve(200000).unwrap();let actual=got.numerator as f64/got.denominator as f64;
  eq(actual,best(choices.clone()));eq(actual,choices.iter().find(|(k,_)|*k==got.first).unwrap().1);
  let upper=d.initially_omniscient(200000).unwrap();assert!(upper.numerator as f64/upper.denominator as f64+1e-10>=actual);
 }
}
#[test]
fn independent_markov_32(){
 for i in 0..32{
  let p=problem(i);let d=MarkovProblem{problem:p.clone(),horizon:3,interruption_every:i%3,interruption_duration:1,forget:vec![(i%3) as u8,((i/3)%3) as u8],learn_recalled:vec![1,2],learn_failed:vec![2,(i%3) as u8],transfer:if i%2==0{vec![TransferRule{source:0,target:1,effect:if i%4==0{Effect::Gain}else{Effect::Loss}}]}else{vec![]},prior:vec![(0,1),(3,1)]};
  let choices=walk(&p,Law::Markov(&d),d.horizon,d.interruption_every,d.interruption_duration,state(&p,vec![(vec![0,0],0.5),(vec![1,1],0.5)]));
  let got=d.solve(200000).unwrap();let actual=got.numerator as f64/got.denominator as f64;
  eq(actual,best(choices.clone()));eq(actual,choices.iter().find(|(k,_)|*k==got.first).unwrap().1);
  let upper=d.initially_omniscient(200000).unwrap();assert!(upper.numerator as f64/upper.denominator as f64+1e-10>=actual);
 }
}
fn enumerate(nodes:&[Node],path:Vec<usize>,remaining:usize,mass:f64,hits:&mut[f64],visits:&mut[f64],terminal:&mut[f64;2]){
 let here=*path.last().unwrap();
 if remaining==0{terminal[1]+=mass;}else{
  let mut sent=0.;for e in &nodes[here].edges{sent+=e.probability;if let Some(to)=e.to{let mut next=path.clone();next.push(to);enumerate(nodes,next,remaining-1,mass*e.probability,hits,visits,terminal);}else{terminal[0]+=mass*e.probability;finish(&path,mass*e.probability,hits,visits);}}
  terminal[0]+=mass*(1.-sent);finish(&path,mass*(1.-sent),hits,visits);return
 }finish(&path,mass,hits,visits)
}
fn finish(path:&[usize],mass:f64,hits:&mut[f64],visits:&mut[f64]){for (i,&v) in path.iter().enumerate(){visits[v]+=mass;if !path[..i].contains(&v){hits[v]+=mass;}}}
#[test]
fn independent_reach_48(){
 for i in 0..48{
  let nodes=vec![Node{required_decision:true,edges:vec![Edge{to:Some(1),probability:0.5},Edge{to:Some(2),probability:0.25}]},Node{required_decision:false,edges:vec![Edge{to:Some(2),probability:0.5},Edge{to:if i%2==0{Some(0)}else{None},probability:0.25}]},Node{required_decision:true,edges:vec![Edge{to:if i%3==0{Some(2)}else{None},probability:0.5}]}];
  let h=i%8;let mut hits=vec![0.;3];let mut visits=vec![0.;3];let mut term=[0.;2];
  enumerate(&nodes,vec![0],h,1.,&mut hits,&mut visits,&mut term);
  let got=reach::compute(&nodes,0,h).unwrap();
  for j in 0..3{eq(hits[j],got.first_hit[j]);eq(visits[j],got.expected_visits[j]);}eq(term[0],got.exited_mass);eq(term[1],got.horizon_mass);eq(visits[0]+visits[2],got.expected_required_decisions);
 }
}
