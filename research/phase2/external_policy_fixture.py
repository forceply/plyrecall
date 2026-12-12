"""Public phase2 policy fixture: strict public wire shape and optional container canary."""
import json, os, pathlib, sys
if hasattr(os,"getuid") and os.getuid()==65534:
    assert os.getuid()==65534
    assert not pathlib.Path("/tmp/plyrecall-reviewer-canary").exists()
    assert "PLYRECALL_PRIVATE_SEED" not in os.environ
    assert not pathlib.Path("/var/run/docker.sock").exists()
    assert not pathlib.Path("/home/runner/work").exists()
    assert len(pathlib.Path("/proc/net/route").read_text().splitlines())==1
    try:
        pathlib.Path("/write-canary").write_text("no")
    except OSError:
        pass
    else:
        raise AssertionError("writable root")
fields={"api_version","now","remaining_budget","horizon","session_remaining","study_window_end","opportunity_elapsed","opportunity_total","forecast_horizon","study_interruptions","public_goal_weights","secondary_horizons","action_deadlines","initial_practiced","available","repertoire","history"}
for line in sys.stdin:
    msg=json.loads(line)
    p=msg["payload"]
    assert p["api_version"]=="1.2.0"
    if msg["operation"]=="phase2_policy_init":
        assert set(p)=={"api_version","id","version","capabilities"}
        result=p
    elif msg["operation"]=="phase2_choose":
        assert set(p)==fields
        assert set(p["repertoire"])=={"nodes","root","knowledge_count","edges","paths","actions","goals"}
        for o in p["history"]:
            assert set(o)=={"action","started","completed","cost","answers"}
            for a in o["answers"]:
                assert set(a)=={"knowledge","recalled"}
        if p["available"]:
            result={"decision":"practice","action":p["available"][len(p["history"])%len(p["available"])]}
        elif p["session_remaining"]<p["study_window_end"]-p["now"]:
            result={"decision":"wait","seconds":p["session_remaining"]}
        else:
            result={"decision":"stop"}
    else:
        raise AssertionError("unexpected operation")
    print(json.dumps({"schema_version":1,"request_id":msg["request_id"],"payload":result}),flush=True)
