//! Explicit local owner tool. No reset/re-enrollment of missing receipts.
#[cfg(feature = "runtime")]
fn main() -> Result<(), String> {
    use plyrecall::runtime::custody::Custody;
    use std::path::Path;
    let a: Vec<_> = std::env::args().collect();
    let (count,digest)=match a.get(1).map(String::as_str){
        Some("audit") if a.len()==4=>Custody::audit(Path::new(&a[3]),Path::new(&a[2]))?,
        Some("recover") if a.len()==6=>Custody::recover_to(Path::new(&a[3]),Path::new(&a[2]),Path::new(&a[4]),Path::new(&a[5]))?,
        _=>return Err("usage: recovery audit DATABASE RECEIPT | recovery recover DATABASE RECEIPT NEW_DATABASE NEW_RECEIPT".into()),
    };
    println!("Verified event count: {count}; tip SHA-256: {digest}");
    Ok(())
}
#[cfg(not(feature = "runtime"))]
fn main() {}
