// Original evaluation wrapper, upstream optimizer is an external CI dependency.
use fsrs::{compute_parameters, CombinedProgressState, ComputeParametersInput, ComputeParametersVersion, FSRS, FSRSItem, FSRSReview, MemoryState, DEFAULT_PARAMETERS, FSRS6_DEFAULT_PARAMETERS};
use serde::{Deserialize,Serialize};
use std::{io::{self,Read},time::Instant};

#[derive(Deserialize)]
struct Group { learner:usize, held:bool, events:Vec<(f32,u32,u8)> }
#[derive(Serialize)]
struct FitMeta { n:usize, seconds:f64, same_as_default:bool, parameters:usize, changed_weights:usize, changed_after_initial_four:usize, progress_current:usize, progress_total:usize, progress_finished:bool }
#[derive(Serialize)]
struct ResultRow { group:usize, version:u8, probabilities:Vec<[f32;3]> }
#[derive(Serialize)]
struct Output { version:u8, population:FitMeta, personal:Vec<FitMeta>, rows:Vec<ResultRow> }

fn review(d:f32,r:u32,v:u8)->FSRSReview {
    FSRSReview { delta_t: if v==60 {d.floor()} else if v==6 {d.round()} else {d}, rating:r }
}
fn examples(groups:&[Group],v:u8,learner:Option<usize>)->(Vec<FSRSItem>,Vec<i64>) {
    let mut items=vec![];let mut ids=vec![];
    for (i,g) in groups.iter().enumerate() {
        let include=match learner {Some(u)=>g.held&&g.learner==u,None=>!g.held};
        if !include {continue}
        let mut history=vec![];
        for &(d,r,s) in &g.events {
            if s>3 {break}
            history.push(review(d,r,v));
            items.push(FSRSItem{reviews:history.clone()});ids.push(i as i64);
        }
    }
    (items,ids)
}
fn fit(groups:&[Group],v:u8,learner:Option<usize>,default:&[f32])->Result<(FSRS,FitMeta),Box<dyn std::error::Error>>{
    let (train_set,ids)=examples(groups,v,learner);let n=train_set.len();let start=Instant::now();
    let progress=CombinedProgressState::new_shared();
    let p=compute_parameters(ComputeParametersInput{
        progress:Some(progress.clone()),
        train_set,card_ids:Some(ids),enable_short_term:true,enable_sched_penalties:false,
        model_version:if v!=7 {ComputeParametersVersion::Fsrs6}else{ComputeParametersVersion::Fsrs7},
        ..Default::default()
    })?;
    if p.len()!=default.len()||p.iter().any(|x|!x.is_finite()){return Err("invalid optimized parameters".into())}
    let pr=progress.lock().unwrap();
    let changed_weights=p.iter().zip(default).filter(|(a,b)|(*a-*b).abs()>1e-6).count();
    let changed_after_initial_four=p.iter().zip(default).skip(4).filter(|(a,b)|(*a-*b).abs()>1e-6).count();
    let meta=FitMeta{n,seconds:start.elapsed().as_secs_f64(),same_as_default:p.as_slice()==default,parameters:p.len(),changed_weights,changed_after_initial_four,progress_current:pr.current(),progress_total:pr.total(),progress_finished:pr.finished()};
    Ok((FSRS::new(&p)?,meta))
}
fn run(groups:&[Group],v:u8)->Result<Output,Box<dyn std::error::Error>> {
    let default:&[f32]=if v!=7 {&FSRS6_DEFAULT_PARAMETERS}else{&DEFAULT_PARAMETERS};
    let base=FSRS::new(default)?;let (population,pm)=fit(groups,v,None,default)?;
    let mut personal=std::collections::BTreeMap::new();let mut personal_meta=vec![];
    let users:std::collections::BTreeSet<_>=groups.iter().filter(|g|g.held).map(|g|g.learner).collect();
    for u in users {let (m,meta)=fit(groups,v,Some(u),default)?;personal.insert(u,m);personal_meta.push(meta);}
    let mut rows=vec![];
    for (gid,g) in groups.iter().enumerate().filter(|(_,g)|g.held) {
        let models=[&base,&population,&personal[&g.learner]];
        let mut states:[Option<MemoryState>;3]=[None,None,None];let mut probs=vec![];
        for &(d,r,s) in &g.events {
            let rr=review(d,r,v);let mut p=[0.;3];
            for (i,m) in models.iter().enumerate() {
                if let Some(state)=states[i] {p[i]=m.current_retrievability(state,rr.delta_t);}
                if !p[i].is_finite()||!(0.0..=1.0).contains(&p[i]) {return Err("invalid probability".into())}
                if s<6 {states[i]=Some(m.memory_state(FSRSItem{reviews:vec![rr.clone()]},states[i])?);}
            }
            probs.push(p);
        }
        rows.push(ResultRow{group:gid,version:v,probabilities:probs});
    }
    Ok(Output{version:v,population:pm,personal:personal_meta,rows})
}
fn main()->Result<(),Box<dyn std::error::Error>> {
    let mut input=String::new();io::stdin().read_to_string(&mut input)?;
    let groups:Vec<Group>=serde_json::from_str(&input)?;
    let result=vec![run(&groups,60)?,run(&groups,6)?,run(&groups,7)?];
    println!("{}",serde_json::to_string(&result)?);Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn no_heldout_suffix_in_fit() {
        let groups=vec![Group{learner:0,held:false,events:vec![(0.,3,0),(1.,1,3),(1.,3,4)]},Group{learner:1,held:true,events:vec![(0.,1,0),(1.,3,3),(2.,1,6)]}];
        let (a,ids)=examples(&groups,7,None);assert_eq!(a.len(),2);assert_eq!(ids,vec![0,0]);assert_eq!(a[1].reviews.len(),2);
        let (a,ids)=examples(&groups,7,Some(1));assert_eq!(a.len(),2);assert_eq!(ids,vec![1,1]);assert_eq!(a[1].reviews[0].rating,1);
    }
    #[test] fn incremental_memory_matches_full_history() {
        for (v,p) in [(60,&FSRS6_DEFAULT_PARAMETERS[..]),(6,&FSRS6_DEFAULT_PARAMETERS[..]),(7,&DEFAULT_PARAMETERS[..])] {
            let m=FSRS::new(p).unwrap();let mut state=None;let mut full=vec![];
            for (d,r) in [(0.,3),(0.01,1),(0.1,3),(2.,3)] {
                let r=review(d,r,v);full.push(r.clone());
                state=Some(m.memory_state(FSRSItem{reviews:vec![r]},state).unwrap());
                let expected=m.memory_state(FSRSItem{reviews:full.clone()},None).unwrap();
                let a=m.current_retrievability(state.unwrap(),1.5);let b=m.current_retrievability(expected,1.5);
                assert!((a-b).abs()<1e-6,"{a} {b}");
            }
        }
    }
}
