// Reviewer-authored diagnostic: passing confirms a defect in the pinned D revision.
use plyrecall_lab::{graph::{Scenario,Path},simulation::draw};
#[test]
fn adjacent_seed_review_attempts_alias() {
    let mut collisions=0;
    for s in (100000..100128).step_by(2) {
        for d in [1,2,11] {
            for item in 0..16 {
                assert_eq!(draw(s,d,item,1),draw(s+1,d,item,0));
                assert_eq!(draw(s,d,item,0),draw(s+1,d,item,1));
                collisions+=2;
            }
        }
    }
    assert_eq!(collisions,6144);
    println!("Confirmed {collisions} exact cross-cluster RNG aliases; NOT independent seed inference.");
}
#[test]
fn graph_path_shared_credit_and_interruption_boundary() {
    let mut s:Scenario=serde_json::from_str(include_str!("../../../research/lab/graph-smoke.json")).unwrap();
    assert!(s.validate().is_ok());
    assert_eq!(s.path_credit(&Path{edges:vec![0,2,4]}).unwrap(),5);
    assert_eq!(s.path_credit(&Path{edges:vec![1,3,4]}).unwrap(),6);
    assert!(s.path_credit(&Path{edges:vec![0,3,4]}).is_err());
    assert!(s.exact_instance().is_err());
    s.interruption_every=0;
    assert!(s.exact_instance().is_ok());
}

