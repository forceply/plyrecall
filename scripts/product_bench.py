"""Frozen hosted engineering benchmark, one process per case, no private data."""
import json
import os
import platform
import subprocess
import sys
import tempfile
from pathlib import Path

def measure(exe, n, policy):
    with tempfile.TemporaryDirectory(prefix="plyrecall-bench-") as base:
        proc = subprocess.Popen([str(exe), str(n), policy, str(Path(base)/"data")],
                                stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        try:
            out, err = proc.communicate(timeout=180)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.communicate()
            raise RuntimeError("180-second per-case limit")
        if proc.returncode:
            raise RuntimeError(f"exit {proc.returncode}: {err[-3000:]}")
        if os.name == "nt":
            import ctypes
            from ctypes import wintypes
            class Counters(ctypes.Structure):
                _fields_ = [("cb", wintypes.DWORD), ("PageFaultCount", wintypes.DWORD)] + [
                    (name, ctypes.c_size_t) for name in ("PeakWorkingSetSize", "WorkingSetSize",
                    "QuotaPeakPagedPoolUsage", "QuotaPagedPoolUsage", "QuotaPeakNonPagedPoolUsage",
                    "QuotaNonPagedPoolUsage", "PagefileUsage", "PeakPagefileUsage")]
            counters = Counters()
            counters.cb = ctypes.sizeof(counters)
            api = ctypes.WinDLL("psapi").GetProcessMemoryInfo
            api.argtypes = (wintypes.HANDLE, ctypes.POINTER(Counters), wintypes.DWORD)
            api.restype = wintypes.BOOL
            if not api(int(proc._handle), ctypes.byref(counters), counters.cb):
                raise RuntimeError("GetProcessMemoryInfo failed")
            peak = counters.PeakWorkingSetSize
        else:
            import resource
            peak = resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
            if platform.system() != "Darwin":
                peak *= 1024
        result = json.loads(out)
        result["peak_process_bytes"] = peak
        result["platform"] = platform.platform()
        return result

if __name__ == "__main__":
    exe = Path("target/release/examples/product_bench" + (".exe" if os.name == "nt" else "")).resolve()
    if len(sys.argv) == 3:
        print(json.dumps(measure(exe, int(sys.argv[1]), sys.argv[2])))
        sys.exit(0)
    dest = Path("product-bench-results.jsonl")
    failures = []
    cases = [(n,p) for n in (100,1000,10000) for p in ("oblivious","weighted","h3-item","h3-graph")]
    if platform.system() == "Linux":
        cases.append((100000,"oblivious"))
    with dest.open("w", encoding="utf-8") as f:
        for n, policy in cases:
            try:
                proc = subprocess.run([sys.executable,__file__,str(n),policy],capture_output=True,text=True,timeout=200,check=True)
                row = json.loads(proc.stdout)
                row["status"] = "ok"
                if n == 10000 and platform.system() == "Linux":
                    row["gates_pass"] = (row["next_action"]["p95"] <= 50 and row["answer_commit"]["p95"] <= 100
                                         and row["peak_process_bytes"] <= 256*1024*1024)
                    if not row["gates_pass"]:
                        failures.append((n,policy,"performance gate"))
            except Exception as exc:
                row = {"responses":n,"scheduler":policy,"status":"failed","error":str(exc)}
                if n != 100000:
                    failures.append((n,policy,"execution"))
            print(json.dumps(row), flush=True)
            f.write(json.dumps(row)+"\n")
            f.flush()
    if failures:
        raise SystemExit(f"Qualification failures: {failures}")
