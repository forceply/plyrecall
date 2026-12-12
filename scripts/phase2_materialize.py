"""Materialize reviewed-by-author immutable sources into a disposable checkout only."""
import hashlib,json,pathlib,subprocess,sys
root=pathlib.Path(sys.argv[1]).resolve()
manifest=json.loads(pathlib.Path(sys.argv[2]).read_text())
def git(*args):
    return subprocess.check_output(["git","-C",str(root),*args])
for agent,record in manifest["agents"].items():
    git("fetch","--no-tags","--depth=1","origin",record["commit"])
    for name,digest in record["files"].items():
        data=git("show",record["commit"]+":"+name)
        if hashlib.sha256(data).hexdigest()!=digest:
            raise SystemExit("pin mismatch: "+name)
        dest=root/name
        dest.parent.mkdir(parents=True,exist_ok=True)
        dest.write_bytes(data)
# Migration of the G public projection only. Mathematical core untouched.
p=root/"crates/plyrecall/src/optimization/phase2.rs"
s=p.read_text().replace("view.horizon","view.study_window_end")
s=s.replace("view.history\n            .iter()\n            .flat_map(|o| o.answers.iter().map(|a| a.knowledge.0)),","view.initial_practiced.iter().map(|k| k.0).chain(view.history.iter().flat_map(|o| o.answers.iter().map(|a| a.knowledge.0))),")
s=s.replace(".map(|a| {",".enumerate()\n        .map(|(i,a)| {",1).replace("deadline: None,","deadline: view.action_deadlines[i].map(|d| d.saturating_sub(view.now)),",1)
s=s.replace("let expected = a.cost <= budget","let expected = a.cost <= budget && a.deadline.is_none_or(|d| a.cost <= d)")
s=s.replace("session_remaining: 6,","session_remaining: 6, study_window_end: 9, secondary_horizons: &[], action_deadlines: &[None,None], initial_practiced: &[],")
p.write_text(s)
# Compatibility: decisions about study time use the study window, not probe time.
# Preserve H prediction horizon; F's spacing horizon remains its original model choice.
for name in ["crates/plyrecall/src/reference.rs","crates/plyrecall/src/adaptive.rs"]:
    p=root/name
    s=p.read_text().replace("v.horizon - v.now","v.study_window_end - v.now").replace("after < v.horizon","after < v.study_window_end").replace("v.horizon - after","v.study_window_end - after").replace("let slack = v.horizon.saturating_sub(v.now)","let slack = v.study_window_end.saturating_sub(v.now)")
    p.write_text(s)
for name,mods in [("crates/plyrecall/src/lib.rs",["reference","optimization","adaptive","opponent","reach"]),("crates/plyrecall-lab/src/lib.rs",["reference_environments","opponents"])]:
    p=root/name
    with p.open("a") as f:
        for m in mods: f.write("\npub mod "+m+";\n")
# The F Cargo.toml and lockfile are exact pinned files; no new registry resolution.
(root/"crates/plyrecall-lab/src/bin/phase2-integrated.rs").write_bytes((root/"research/phase2/pinned-integration.rs").read_bytes())
print("Pinned sources verified and materialized; provisional interoperability only")
