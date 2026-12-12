"""Private custodian preflight. No candidate execution, no raw public output."""
import argparse
from pathlib import Path
import sys
import json
from check_evaluation_split import parse, fields, digest, hex_digest, nonempty, verify


def safe_file(root, path):
    if not nonempty(path):
        raise ValueError("invalid artifact path")
    relative=Path(path)
    if relative.is_absolute() or ".." in relative.parts or relative == Path("."):
        raise ValueError("artifact path escapes custody root")
    resolved=(root/relative).resolve(strict=True)
    if not resolved.is_relative_to(root) or not resolved.is_file():
        raise ValueError("artifact outside custody root or not a regular file")
    return resolved


def checked(root, entry):
    fields(entry,("path","sha256"))
    f=safe_file(root,entry["path"])
    if not hex_digest(entry["sha256"]) or digest(f)!=entry["sha256"]:
        raise ValueError("artifact checksum mismatch")
    return f


def rights_checked(root, entry, scope):
    fields(entry,("artifact","rights","license","permission"))
    if not nonempty(entry["license"]):
        raise ValueError("missing license identifier")
    required="synthetic-fixture-only" if scope=="synthetic" else "reviewer-authorized-evaluation"
    if entry["permission"]!=required:
        raise ValueError("artifact rights not authorized for requested scope")
    checked(root,entry["rights"])
    return checked(root,entry["artifact"])


def verify_bundle(root, manifest, expected_sha256, expected_revision):
    root=root.resolve(strict=True)
    if not hex_digest(expected_sha256) or digest(manifest)!=expected_sha256:
        raise ValueError("independent custody digest mismatch")
    m=parse(manifest.read_bytes())
    fields(m,("schema_version","scope","split_manifest","split_index","protocol","dataset_descriptor",
              "review_receipt","analysis_plan","candidates"))
    if type(m["schema_version"]) is not int or m["schema_version"]!=1 or m["scope"] not in ("synthetic","confirmatory"):
        raise ValueError("unsupported custody schema/scope")
    scope=m["scope"]
    split_manifest=checked(root,m["split_manifest"])
    split_index=checked(root,m["split_index"])
    protocol=checked(root,m["protocol"])
    descriptor=checked(root,m["dataset_descriptor"])
    checked(root,m["review_receipt"])
    checked(root,m["analysis_plan"])
    split=verify(split_manifest,m["split_manifest"]["sha256"],split_index,expected_revision,protocol,descriptor)
    d=parse(descriptor.read_bytes())
    fields(d,("schema_version","position_identity","files"))
    if d["schema_version"]!=1 or d["position_identity"] not in ("not-applicable","plyrecall-position-v1"):
        raise ValueError("unsupported identity derivation")
    if not isinstance(d["files"],list) or not d["files"]:
        raise ValueError("missing dataset files")
    seen=set()
    for entry in d["files"]:
        path=rights_checked(root,entry,scope)
        if path in seen:
            raise ValueError("duplicate dataset artifact")
        seen.add(path)
    frozen=parse(split_manifest.read_bytes())
    with split_index.open("rb") as stream:
        holdout_start=min(r["timestamp_utc"] for r in map(parse,stream) if r["split"]=="holdout")
    expected={c["id"]:c for c in frozen["candidates"]}
    if not isinstance(m["candidates"],list) or not m["candidates"]:
        raise ValueError("missing candidate artifacts")
    observed=set()
    for c in m["candidates"]:
        fields(c,("id","code","config","weights","training_cutoff_utc"))
        cid=c["id"]
        if not isinstance(cid,str) or cid not in expected or cid in observed:
            raise ValueError("unexpected candidate identity")
        observed.add(cid)
        rights_checked(root,c["code"],scope)
        rights_checked(root,c["config"],scope)
        if c["config"]["artifact"]["sha256"]!=expected[cid]["config_sha256"]:
            raise ValueError("candidate config differs from split freeze")
        if c["weights"] is not None:
            rights_checked(root,c["weights"],scope)
            if c["weights"]["artifact"]["sha256"]!=expected[cid]["weights_sha256"]:
                raise ValueError("candidate weights differ from split freeze")
            if scope=="confirmatory" and (type(c["training_cutoff_utc"]) is not int or c["training_cutoff_utc"]<0):
                raise ValueError("unknown pretrained training cutoff")
            if scope=="confirmatory" and c["training_cutoff_utc"]>=holdout_start:
                raise ValueError("pretrained cutoff overlaps holdout")
        elif expected[cid]["weights_sha256"] is not None:
            raise ValueError("missing frozen weights")
    if observed!=set(expected):
        raise ValueError("missing candidate artifact")
    return {"status":"passed","scope":scope,"custody_manifest_sha256":expected_sha256,
            "counts":split["counts"],"candidate_count":len(observed),"dataset_file_count":len(seen),
            "qualification":"byte and declared-rights integrity only; not proof of independent custody or legal permission"}


def main():
    p=argparse.ArgumentParser()
    p.add_argument("--root",type=Path,required=True)
    p.add_argument("--manifest",type=Path,required=True)
    p.add_argument("--expected-sha256",required=True)
    p.add_argument("--evaluator-revision",required=True)
    p.add_argument("--output",type=Path,required=True)
    a=p.parse_args()
    try:
        result=verify_bundle(a.root,a.manifest,a.expected_sha256,a.evaluator_revision)
    except Exception as e:
        result={"status":"failed","error_type":type(e).__name__}
        print("Private custody verification failed",file=sys.stderr)
    a.output.write_text(json.dumps(result,sort_keys=True,indent=2)+"\n")
    return 0 if result["status"]=="passed" else 1

if __name__=="__main__":
    sys.exit(main())
