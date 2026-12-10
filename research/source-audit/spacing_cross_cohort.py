"""Independent participant-level reanalysis and frozen cross-cohort baselines."""
import csv
import hashlib
import io
import json
import math
import random
import urllib.request
from collections import defaultdict
from statistics import mean

SOURCES = [
    ("https://files.osf.io/v1/resources/j2h8y/providers/osfstorage/5915d87db83f69024d0ddfa9", "2206d0352e6ccf165b65874676b0b1fa66aa0646eec1d840c59009112bb6aba9", 79),
    ("https://files.osf.io/v1/resources/j2h8y/providers/osfstorage/59160bd4594d90024ec21d88", "36c04228bc7fb88871342a6b9427f7a5494e08f5c15c09f9dc986425079fd423", 199),
]
CELLS = [(s,e) for s in ("massed","spaced") for e in ("neutral","enthused")]


def norm(value):
    return value.strip().casefold()


def load(url, sha, n):
    with urllib.request.urlopen(url, timeout=40) as r:
        raw = r.read(2_000_001)
    actual=hashlib.sha256(raw).hexdigest()
    if len(raw)>2_000_000 or actual!=sha:
        raise ValueError(f'OSF source checksum mismatch: bytes={len(raw)}, actual={actual}, expected={sha}')
    people = defaultdict(list)
    for row in csv.DictReader(io.StringIO(raw.decode("utf-8-sig"))):
        if row["test_question"] != "1":
            continue
        assert row["trial_type"] == "survey-text"
        cell = (row["memory_condition"], row["enthusiasm_condition"])
        assert cell in CELLS
        item = (norm(row["indonesian"]), norm(row["english"]))
        assert all(v not in ("","null","na") for v in item)
        obj = json.loads(row["responses"], strict=False)
        assert set(obj) == {"Q0"} and isinstance(obj["Q0"], str)
        response = norm(obj["Q0"])
        people[row["subject_id"]].append((cell,item,int(response==item[1]),int(bool(response))))
    assert len(people) == n
    for rows in people.values():
        assert len(rows) == 36 and len({r[1] for r in rows}) == 36 and len({r[0] for r in rows}) == 1
    return list(people.values())


def analyze(people):
    cells = defaultdict(list)
    for rows in people:
        cells[rows[0][0]].append((mean(r[2] for r in rows),mean(r[3] for r in rows)))
    assert set(cells)==set(CELLS)
    estimates = {k: [mean(v[j] for v in cells[k]) for j in (0,1)] for k in CELLS}
    def contrasts(e):
        return [mean(e[("spaced",x)][0]-e[("massed",x)][0] for x in ("neutral","enthused")),
                mean(e[(x,"enthused")][0]-e[(x,"neutral")][0] for x in ("massed","spaced")),
                mean(e[(x,"enthused")][1]-e[(x,"neutral")][1] for x in ("massed","spaced"))]
    rng=random.Random(20261213)
    boots=[[],[],[]]
    for _ in range(10000):
        tmp={}
        for k in CELLS:
            sample=rng.choices(cells[k],k=len(cells[k]))
            tmp[k]=[mean(v[j] for v in sample) for j in (0,1)]
        for b,v in zip(boots,contrasts(tmp)):
            b.append(v)
    out={}
    for name,est,boot in zip(("spacing_correct","enthusiasm_correct","enthusiasm_attempted"),contrasts(estimates),boots):
        boot.sort()
        out[name]={"difference":est,"ci95":[boot[250],boot[9749]]}
    return {"participants":len(people),"trials":len(people)*36,
            "overall_correct":mean(mean(r[2] for r in p) for p in people),
            "overall_attempted":mean(mean(r[3] for r in p) for p in people),
            "cells":{"_".join(k):{"n":len(cells[k]),"correct":estimates[k][0],"attempted":estimates[k][1]} for k in CELLS},
            "contrasts":out}


def predict(train,test):
    agg=defaultdict(lambda:[0,0])
    known=set()
    for rows in train:
        for cell,item,y,_ in rows:
            known.add(item)
            for key in [("global",),("cell",cell),("item",item),("item_cell",item,cell)]:
                agg[key][0]+=y;agg[key][1]+=1
    other={r[1] for rows in test for r in rows}
    assert len(known)==len(other)==36 and len(known & other)==27
    out={}
    for subset in ("shared","new"):
        results=defaultdict(list)
        for rows in test:
            per=defaultdict(list)
            for cell,item,y,_ in rows:
                if (item in known)!=(subset=="shared"):
                    continue
                for model,key in [("global",("global",)),("cell",("cell",cell)),("item",("item",item)),("item_cell",("item_cell",item,cell))]:
                    if key not in agg:
                        key=("cell",cell) if model=="item_cell" else ("global",)
                    s,n=agg[key];p=(s+1)/(n+2)
                    per[model].append((-math.log(p if y else 1-p),(p-y)**2,p,y))
            assert all(len(v)==(27 if subset=="shared" else 9) for v in per.values())
            for name,values in per.items():
                results[name].append([mean(v[j] for v in values) for j in range(4)])
        out[subset]={name:dict(zip(("logloss","brier","predicted","observed"),[mean(v[j] for v in values) for j in range(4)])) for name,values in results.items()}
    return out


def main():
    a,b=[load(*s) for s in SOURCES]
    print(json.dumps({"scope":"same-data secondary reproduction and held-out cross-experiment prediction; no scheduler or new cohort collected",
        "sources":[{"url":u,"sha256":s} for u,s,_ in SOURCES],"experiment1":analyze(a),"experiment2":analyze(b),
        "cross_cohort":predict(a,b)},indent=2,allow_nan=False))


if __name__=="__main__":
    main()
