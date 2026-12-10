"""Frozen short-delay free recall pilot. No raw data written to artifacts."""
import argparse
import collections
import concurrent.futures
import csv
import hashlib
import io
import json
import math
import pathlib
import time
import urllib.request
import numpy as np

REV = "d8120f8d7999d2d36b5022fec732107c9db310eb"
REPO = "OpenNeuroDatasets/ds005411"
BASE = f"https://raw.githubusercontent.com/{REPO}/{REV}/"
MODELS = ("null", "shuffled", "count", "gap", "count_gap", "power_trace", "exp_trace")
SEED = 20261210

def fetch(url):
    for attempt in range(3):
        try:
            req = urllib.request.Request(url, headers={"User-Agent": "PlyRecall-research-pilot"})
            with urllib.request.urlopen(req, timeout=45) as resp:
                return resp.read()
        except OSError:
            if attempt == 2:
                raise
            time.sleep(2 ** attempt)
    raise AssertionError("unreachable")

def acquire():
    meta = json.loads(fetch(BASE + "dataset_description.json"))
    if meta["License"] != "CC0" or not meta["DatasetDOI"].endswith("v1.0.0"):
        raise ValueError("unexpected data rights or revision")
    tree = json.loads(fetch(f"https://api.github.com/repos/{REPO}/git/trees/{REV}?recursive=1"))
    if tree["sha"] != REV or tree["truncated"]:
        raise ValueError("tree not complete")
    files = sorted((x["path"], x["sha"]) for x in tree["tree"] if x["path"].endswith("_events.tsv") and "RepFR1" in x["path"])
    if not files:
        raise ValueError("empty dataset")
    def one(pair):
        path, expected = pair
        data = fetch(BASE + path)
        blob = hashlib.sha1(b"blob " + str(len(data)).encode() + b"\0" + data).hexdigest()
        if blob != expected:
            raise ValueError("blob integrity failure")
        return data
    with concurrent.futures.ThreadPoolExecutor(max_workers=6) as pool:
        data = list(pool.map(one, files))
    digest = hashlib.sha256()
    all_rows = []
    counts = collections.Counter()
    for (path, _), content in zip(files, data):
        digest.update(path.encode() + b"\0" + hashlib.sha256(content).digest())
        rows, c = parse(content)
        all_rows.extend(rows)
        counts.update(c)
    return all_rows, dict(counts), {"revision": REV, "files": len(files), "input_manifest_sha256": digest.hexdigest(), "doi": meta["DatasetDOI"]}

def parse(data):
    groups = collections.defaultdict(list)
    counts = collections.Counter()
    for e in csv.DictReader(io.StringIO(data.decode("utf-8")), delimiter="\t"):
        if e["trial_type"] in {"WORD", "REC_START", "REC_END", "REC_WORD"}:
            groups[(e["subject"], e["session"], int(e["list"]))].append(e)
    rows = []
    for (learner, session, number), events in sorted(groups.items()):
        if number <= 0:
            counts["practice_or_invalid"] += 1
            continue
        try:
            starts = [float(e["onset"]) for e in events if e["trial_type"] == "REC_START"]
            ends = [float(e["onset"]) for e in events if e["trial_type"] == "REC_END"]
            if len(starts) != 1 or len(ends) != 1 or not starts[0] < ends[0]:
                raise ValueError("incomplete phase")
            start, end = starts[0], ends[0]
            words = collections.defaultdict(list)
            recalled = {}
            for e in events:
                t = float(e["onset"])
                if not math.isfinite(t):
                    raise ValueError("nonfinite onset")
                word = e["item_name"].strip().upper()
                if e["trial_type"] == "WORD":
                    if not word or word in {"N/A", "NONE", "<>"} or t >= start:
                        raise ValueError("invalid presentation")
                    words[word].append(t)
                elif e["trial_type"] == "REC_WORD" and start <= t <= end:
                    recalled[word] = min(t - start, recalled.get(word, math.inf))
            if not words:
                raise ValueError("empty presentation")
            for word, times in sorted(words.items()):
                ages = tuple(sorted(start - t for t in times))
                rows.append((learner, session, number, word, ages, int(word in recalled), recalled.get(word)))
            counts["included_lists"] += 1
            counts["intrusion_distinct_words"] += len(recalled.keys() - words.keys())
        except (ValueError, KeyError):
            counts["invalid_lists"] += 1
    return rows, counts

def bucket(value, salt):
    return int(hashlib.sha256((salt + ":" + value).encode()).hexdigest(), 16) % 5

def masks(rows, split):
    u = np.array([bucket(r[0], "learner") == 0 for r in rows])
    i = np.array([bucket(r[3], "word") == 0 for r in rows])
    if split == "chronological":
        t = np.array([r[2] >= 15 for r in rows])
        return ~t, t
    if split == "learner":
        return ~u, u
    if split == "item":
        return ~i, i
    if split == "crossed":
        return ~u & ~i, u & i
    raise ValueError(split)

def feature(ages, model):
    count = math.log(len(ages))
    gap = math.log1p(min(ages))
    if model in ("null", "shuffled"):
        return [1.]
    if model == "count":
        return [1., count]
    if model == "gap":
        return [1., gap]
    if model == "count_gap":
        return [1., count, gap]
    if model == "power_trace":
        return [1., math.log(sum((1 + a) ** -.5 for a in ages))]
    if model == "exp_trace":
        # stable even at out-of-domain delays
        m = min(ages)
        return [1., -m / 30 + math.log(sum(math.exp(-(a - m) / 30) for a in ages))]
    raise ValueError(model)

def sigmoid(z):
    return 1 / (1 + np.exp(-np.clip(z, -35, 35)))

def fit(x, y):
    # Fixed ridge, Newton updates with conservative line search.
    w = np.zeros(x.shape[1])
    penalty = np.diag([1e-6] + [1.0] * (x.shape[1] - 1))
    def objective(w):
        z = x @ w
        return float(np.logaddexp(0, z).sum() - y @ z + .5 * w @ penalty @ w)
    for _ in range(50):
        p = sigmoid(x @ w)
        g = x.T @ (p-y) + penalty @ w
        h = (x.T * (p*(1-p))) @ x + penalty
        step = np.linalg.solve(h, g)
        old = objective(w)
        alpha = 1.
        while alpha > 1e-8 and objective(w-alpha*step) > old:
            alpha /= 2
        w -= alpha*step
        if np.max(np.abs(alpha*step)) < 1e-8:
            break
    return w

def losses(y, p):
    p = np.clip(p, 1e-12, 1-1e-12)
    return -y*np.log(p) - (1-y)*np.log1p(-p)

def auc(y, p):
    npos = int(y.sum())
    if not npos or npos == len(y):
        return None
    order = np.argsort(p, kind="stable")
    yp, pp = y[order], p[order]
    i, ranks = 0, 0.
    while i < len(y):
        j = i + 1
        while j < len(y) and pp[j] == pp[i]:
            j += 1
        ranks += float(yp[i:j].sum()) * (i+1+j)/2
        i = j
    return (ranks - npos*(npos+1)/2)/(npos*(len(y)-npos))

def metrics(y, p):
    if not len(y):
        return {"n": 0}
    bins = []
    idx = np.minimum(9, (p*10).astype(int))
    for b in range(10):
        m = idx == b
        if m.any():
            bins.append({"bin": b, "n": int(m.sum()), "predicted": float(p[m].mean()), "observed": float(y[m].mean())})
    return {"n": len(y), "prevalence": float(y.mean()), "log_loss": float(losses(y,p).mean()),
            "brier": float(np.mean((y-p)**2)), "auc": auc(y,p),
            "ece": sum(b["n"]*abs(b["predicted"]-b["observed"]) for b in bins)/len(y), "calibration": bins}

def cluster_ci(delta, learners):
    groups = np.unique(learners)
    if len(groups) < 2:
        return None
    sums = np.array([delta[learners == k].sum() for k in groups])
    ns = np.array([(learners == k).sum() for k in groups])
    draw = np.random.default_rng(SEED).integers(0,len(groups),size=(500,len(groups)))
    v = sums[draw].sum(axis=1)/ns[draw].sum(axis=1)
    return [float(x) for x in np.quantile(v,[.025,.975])]

def scenario(model, w):
    def prob(times, delay, shift=0.):
        ages = [max(times)-t+delay for t in times]
        return float(sigmoid(np.array(feature(ages, model)) @ w + shift))
    effects = []
    for delay in (10,60,86400):
        massed = prob([0,1,2], delay)
        spaced = prob([0,30,60], delay)
        effects.append({"delay_seconds":delay,"massed":massed,"spaced":spaced,"delta":spaced-massed,
                        "out_of_support": delay == 86400})
    early, late = prob([0,30,60],10), prob([0,30,60],60)
    # These shifts are explicitly not empirically estimated.
    stress = [{"assumed_logit_shift":s,"recall":prob([0,30,60],60,s)} for s in (-1.,-.5,0.,.5,1.)]
    return {"model_id":model,"family":"passive-exposure fitted readout","effects":effects,
            "forgetting_delta_60_minus_10":late-early,"assumption_only_stress":stress}

def run(rows):
    y = np.array([r[5] for r in rows])
    users = np.array([r[0] for r in rows])
    gaps = np.array([min(r[4]) for r in rows])
    counts = np.array([len(r[4]) for r in rows])
    output, scenarios = [], []
    for split in ("chronological","learner","item","crossed"):
        train,test = masks(rows,split)
        if not train.any() or not test.any():
            raise ValueError("empty split")
        yt = y[test]
        baseline = np.full(len(yt), y[train].mean())
        for model in MODELS:
            # Shuffled control uses the same count/gap features but permuted labels.
            actual = "count_gap" if model == "shuffled" else model
            x = np.array([feature(r[4],actual) for r in rows])
            target = y[train].copy()
            if model == "shuffled":
                np.random.default_rng(SEED).shuffle(target)
            start = time.perf_counter()
            w = fit(x[train],target)
            fit_s = time.perf_counter()-start
            start = time.perf_counter()
            p = sigmoid(x[test] @ w)
            predict_s = time.perf_counter()-start
            if model == "null":
                p = baseline.copy()
            diff = losses(yt,p)-losses(yt,baseline)
            ci = cluster_ci(diff,users[test])
            slices = {}
            for label, subset in (
                ("one_exposure",counts[test]==1),("two_exposures",counts[test]==2),("three_plus",counts[test]>=3),
                ("gap_0_20s",gaps[test]<20),("gap_20_45s",(gaps[test]>=20)&(gaps[test]<45)),("gap_45s_plus",gaps[test]>=45)):
                slices[label] = metrics(yt[subset],p[subset])
            record = {"schema_version":1,"scenario_id":"repfr-prediction","dataset_revision":REV,"split_id":split,
                      "model_id":model,"seed":SEED,"evidence_tier":"C1-pilot","qualification_status":"review-pending",
                      "train_n":int(train.sum()),"test_learners":len(np.unique(users[test])),
                      "metrics":metrics(yt,p),"slices":slices,"weights":w.tolist(),"fit_seconds":fit_s,
                      "predict_seconds":predict_s,"log_loss_delta_vs_null":float(diff.mean()),
                      "learner_cluster_ci95":ci,"pilot_improvement":bool(ci and ci[1]<0)}
            output.append(record)
            if split == "chronological" and model != "shuffled":
                scenarios.append(scenario(model,w))
    # explicit misspecification with opposite decay and a no-learning control
    scenarios.append({"model_id":"reverse_delay_control","recall_10s":.2,"recall_60s":.8,"expected_failure":True})
    scenarios.append({"model_id":"no_learning_control","recall_10s":.5,"recall_60s":.5,"expected_failure":True})
    return output, scenarios

def main():
    parser=argparse.ArgumentParser()
    parser.add_argument("--output",required=True,type=pathlib.Path)
    args=parser.parse_args()
    args.output.mkdir(parents=True,exist_ok=True)
    rows,excluded,prov=acquire()
    results,scenarios=run(rows)
    rt=np.array([r[6] for r in rows if r[6] is not None])
    summary={"schema_version":1,"provenance":prov,"counts":excluded,"n":len(rows),
             "learners":len({r[0] for r in rows}),"items":len({r[3] for r in rows}),
             "prevalence":sum(r[5] for r in rows)/len(rows),
             "success_only_output_latency_seconds":{"n":len(rt),"median":float(np.median(rt))},
             "causal_control":{"logged_a":.7,"target_b_world1":.9,"target_b_world2":.3,
                               "target_support":0,"effect_bounds":[-.7,.3],"identified":False},
             "scenario_status":"conditional, no human proxy admission","scenarios":scenarios}
    (args.output/"summary.json").write_text(json.dumps(summary,indent=2,allow_nan=False)+"\n")
    (args.output/"metrics.jsonl").write_text("".join(json.dumps(r,allow_nan=False)+"\n" for r in results))
    for r in results:
        print(r["split_id"],r["model_id"],round(r["metrics"]["log_loss"],5),r["learner_cluster_ci95"])
    print(json.dumps(summary,allow_nan=False))
    checks=[]
    for p in sorted(args.output.glob("*.json*")):
        checks.append(hashlib.sha256(p.read_bytes()).hexdigest()+"  "+p.name)
    (args.output/"SHA256SUMS").write_text("\n".join(checks)+"\n")

if __name__=="__main__":
    main()
