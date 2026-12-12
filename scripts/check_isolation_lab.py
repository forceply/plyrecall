"""Synthetic candidate isolation regression on a dedicated GitHub runner."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile

# Keep image pin in the reviewed launcher; avoid importing its CLI.
IMAGE="docker.io/library/python@sha256:4a68d3169325c47e1bafbb86425220f03fbdff6f079a419e8d39407183288217"
ROOT=Path(__file__).resolve().parents[1]

def main():
    p=argparse.ArgumentParser()
    p.add_argument("--binary",required=True)
    p.add_argument("--output",type=Path,required=True)
    args=p.parse_args()
    out=args.output
    out.mkdir(parents=True,exist_ok=True)
    status={"status":"failed","scope":"synthetic disposable runner isolation only"}
    canary=Path("/tmp/plyrecall-reviewer-canary")
    created=False
    try:
        with canary.open("x") as f:
            created=True
            f.write("synthetic-private-holdout-fixture")
        env={**os.environ,"PLYRECALL_HOLDOUT_CANARY":"fixture-only","PLYRECALL_PRIVATE_SEED":"42"}
        subprocess.run(["docker","pull",IMAGE],check=True,timeout=120)
        inspect=subprocess.check_output(["docker","image","inspect",IMAGE],timeout=10)
        (out/"image.json").write_bytes(inspect)
        cfg=ROOT/"research/lab/smoke.json"
        launcher=ROOT/"scripts/run_isolated_policy.py"
        fixture=ROOT/"research/lab/isolation-fixture.py"
        cmd=[args.binary,"isolated-policy",str(cfg),str(launcher)]
        good=subprocess.run([*cmd,str(fixture)],env=env,capture_output=True,text=True,timeout=90)
        (out/"valid.log").write_text(good.stdout+good.stderr)
        good.check_returncode()
        with tempfile.TemporaryDirectory() as temp:
            bad=Path(temp)/"bad.py"
            bad.write_text("import json,sys\nfor line in sys.stdin:\n m=json.loads(line); print(json.dumps(dict(schema_version=1,request_id=m['request_id'],payload={'review':4294967295})),flush=True)\n")
            result=subprocess.run([*cmd,str(bad)],env=env,capture_output=True,text=True,timeout=90)
            (out/"invalid-action.log").write_text(result.stdout+result.stderr)
            if result.returncode==0 or "policy returned unavailable item" not in result.stderr:
                raise ValueError("invalid action did not fail closed")
        status.update(status="passed",image=IMAGE,fixture_sha256=hashlib.sha256(fixture.read_bytes()).hexdigest(),
            checks=["host file absent","private environment absent","no host workspace or Docker socket","no network route","nonroot/read-only root","public-only wire shape","valid policy parity","invalid action rejected"])
    except Exception as e:
        status["error_type"]=type(e).__name__
        raise
    finally:
        if created:
            canary.unlink(missing_ok=True)
        (out/"summary.json").write_text(json.dumps(status,sort_keys=True,indent=2)+"\n")

if __name__=="__main__":
    main()
