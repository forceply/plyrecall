"""Frozen engineering long-history qualification, Linux reference."""
import json, resource, subprocess, sys, tempfile
from pathlib import Path

def case(n, p):
    exe = Path("target/release/examples/history_bench").resolve()
    with tempfile.TemporaryDirectory(prefix="plyrecall-history-") as tmp:
        run = subprocess.run([str(exe), str(n), p, str(Path(tmp)/"case")],
                             text=True, capture_output=True, timeout=600, check=True)
        row = json.loads(run.stdout)
        row["peak_process_bytes"] = resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss * 1024
        return row

if len(sys.argv) == 3:
    print(json.dumps(case(int(sys.argv[1]), sys.argv[2])))
    sys.exit(0)
failures = []
with open("history-bench-results.jsonl", "w", encoding="utf8") as f:
    policies=[sys.argv[1]] if len(sys.argv)==2 else ["oblivious","weighted","h3-item","h3-graph"]
    for n,p in [(n,p) for n in (10000,100000,1000000) for p in policies]:
        try:
            result = subprocess.run([sys.executable,__file__,str(n),p], text=True,
                                    capture_output=True, timeout=620, check=True)
            row=json.loads(result.stdout)
            row["status"]="ok"
            row["gates_pass"]=(row["next_action"]["p95"]<=50 and row["answer_commit"]["p95"]<=100
                               and row["peak_process_bytes"]<=256*1024*1024 and row["checkpoint_ms"]<=5000
                               and row["anchored_ms"]<=5000 and row["full_replay_ms"]<=30000
                               and row["ordinary_startup_ms"]<=5000 and row["owner_answer_commit"]["p95"]<=100)
            if n<1000000 and not row["gates_pass"]:failures.append((n,p,"gate"))
        except Exception as e:
            row={"requested_events":n,"scheduler":p,"status":"failed","error":str(e),"stderr":getattr(e,"stderr","")}
            if n<1000000:failures.append((n,p,"execution"))
        print(json.dumps(row),flush=True);f.write(json.dumps(row)+"\n");f.flush()
if failures:raise SystemExit(str(failures))
