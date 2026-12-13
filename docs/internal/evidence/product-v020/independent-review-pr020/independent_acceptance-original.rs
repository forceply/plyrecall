#![cfg(feature = "runtime")]
use plyrecall::runtime::{chess::Question,session::{Event,NextAction,Profile,Revision,Runtime,Scheduler,Variation},custody::Custody,service::Service};
use std::{fs,path::PathBuf};
const START:&str="rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
fn dir(name:&str)->PathBuf {let p=std::env::temp_dir().join(format!("plyrecall-independent-{}-{}",std::process::id(),name));fs::create_dir(&p).unwrap();p}
fn rev(moves:&[&str])->Revision {Revision{number:1,variations:moves.iter().enumerate().map(|(i,m)|Variation{family:"opening".into(),id:format!("v{i}"),weight:1,line:None,questions:vec![Question::new(START,m,&[]).unwrap()]}).collect()}}
fn profile(s:Scheduler)->Profile {let mut p=Profile::new("reviewer".into(),"synthetic".into(),s);p.parameters.correct_interval=10;p.parameters.incorrect_interval=3;p.parameters.exposure_interval=4;p}
#[test]
fn reviewer_scheduler_boundaries() {
 for s in [Scheduler::GraphOblivious,Scheduler::GraphWeighted,Scheduler::H3Item,Scheduler::H3Graph] {
  let d=dir(&format!("{s:?}"));let path=d.join("study");let v=rev(&["e4","d4","Nf3","c4"]);let mut r=Runtime::create(&path,profile(s),v).unwrap();
  r.commit("begin",Event::Begin{session:"s".into(),at:100,allocation:60}).unwrap();
  for i in 0..4 {
   let now=100+i*2;let rec=r.recommend(now).unwrap();assert_eq!(rec,r.recommend_full_history(now).unwrap());
   let NextAction::Practice(key)=rec else {panic!("expected eligible item: {rec:?}")};
   r.commit(&format!("p{i}"),Event::Prompt{key:key.clone(),at:now}).unwrap();
   r.submit(&format!("a{i}"),&key.uci,now+1,1).unwrap();
  }
  let rec=r.recommend(108).unwrap();assert_eq!(rec,NextAction::Wait(3));assert_eq!(rec,r.recommend_full_history(108).unwrap());
  let a=r.checkpoint().unwrap();drop(r);let r=Runtime::open_anchored(&path,&a).unwrap();assert_eq!(r.recommend(108).unwrap(),rec);assert_eq!(r.recommend(160).unwrap(),NextAction::Stop);assert_eq!(r.recommend(111).unwrap(),r.recommend_full_history(111).unwrap());drop(r);fs::remove_dir_all(d).unwrap();
 }
}
#[test]
fn reviewer_invalid_receipt_recovery() {
 let d=dir("malformed");let db=d.join("study");let receipt=d.join("receipt");let mut r=Runtime::create(&db,profile(Scheduler::GraphOblivious),rev(&["e4"])).unwrap();Custody::enroll(&receipt,&mut r).unwrap();drop(r);
 let mut j:serde_json::Value=serde_json::from_slice(&fs::read(&receipt).unwrap()).unwrap();j["checkpoint"]["checkpoint_sha256"]="not-a-sha256".into();fs::write(&receipt,serde_json::to_vec(&j).unwrap()).unwrap();
 assert!(Custody::open(&receipt,&db).is_err());
 let result=Custody::recover_to(&receipt,&db,&d.join("restored"),&d.join("restored-receipt"));println!("malformed receipt recovery result: {result:?}");
 assert!(result.is_err(),"invalid receipt admitted for recovery");
}
#[test]
fn reviewer_receipt_removed_before_attach() {
 let d=dir("attach");let db=d.join("study");let receipt=d.join("receipt");let mut r=Runtime::create(&db,profile(Scheduler::GraphOblivious),rev(&["e4"])).unwrap();let mut c=Custody::enroll(&receipt,&mut r).unwrap();r.commit("begin",Event::Begin{session:"s".into(),at:100,allocation:60}).unwrap();c.acknowledge(&mut r).unwrap();drop(r);drop(c);
 let (c,r)=Custody::open(&receipt,&db).unwrap();let count=r.event_count();fs::remove_file(&receipt).unwrap();assert!(Service::attach_custodied(r,c).is_err());let r=Runtime::open(&db).unwrap();println!("event count before attach {count}, after {}",r.event_count());assert_eq!(r.event_count(),count,"mutation despite missing receipt");
}
#[cfg(unix)]
#[test]
fn reviewer_aliased_owner_lock() {
 let d=dir("alias");let db=d.join("study");let alias=d.join("alias");let r=Runtime::create(&db,profile(Scheduler::GraphOblivious),rev(&["e4"])).unwrap();std::os::unix::fs::symlink(&db,&alias).unwrap();let other=Runtime::open(&alias);println!("second owner admitted: {}",other.is_ok());assert!(other.is_err(),"same database admitted through alternate path");drop(r);
}
