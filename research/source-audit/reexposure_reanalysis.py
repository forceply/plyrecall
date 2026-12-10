"""Independent secondary analysis of public Zenodo human experimental data."""
import csv
import hashlib
import io
import json
import random
import re
import urllib.request
import zipfile
from collections import Counter
from statistics import mean

URL="https://zenodo.org/api/records/22812671/files/Raw%20data.zip/content"
SHA="c4216964fa51ab98a8d65858c4e0c3ca50a82b16802239c28891ccb135a731c5"
CONDITIONS=("match","nonmatch_old","nonmatch_new","frame","blank")
EXPECTED=(50,25,25,50,50)


def load():
    with urllib.request.urlopen(URL,timeout=60) as r:
        raw=r.read(16_000_001)
    if len(raw)>16_000_000 or hashlib.sha256(raw).hexdigest()!=SHA:
        raise ValueError("source changed")
    subjects=[]; seen=set()
    with zipfile.ZipFile(io.BytesIO(raw)) as z:
        names=sorted(n for n in z.namelist() if re.fullmatch(r"Raw data/[0-9]+_a107_experiment_[^/]+\.csv",n))
        assert len(names)==29
        for name in names:
            with z.open(name) as f:
                rows=[row for row in csv.DictReader(io.TextIOWrapper(f,encoding="utf-8-sig")) if row.get("Exp_part")=="ltm"]
            assert len(rows)==200
            ids={r["participant"] for r in rows}
            assert len(ids)==1 and ids.isdisjoint(seen) and all(ids)
            seen.update(ids)
            rows.sort(key=lambda r:int(r["ltm_new"]))
            prev=(0,)*5; values={k:[] for k in CONDITIONS}
            for i,row in enumerate(rows,1):
                cur=tuple(int(row["ltm_"+k]) for k in CONDITIONS)
                change=tuple(a-b for a,b in zip(cur,prev))
                assert sum(cur)==int(row["ltm_new"])==i
                assert set(change)<={0,1} and sum(change)==1
                val=float(row["isltm_corr"])
                assert val in (0,1)
                values[CONDITIONS[change.index(1)]].append(val)
                prev=cur
            assert prev==EXPECTED
            subjects.append({k:mean(v) for k,v in values.items()})
    return subjects


def contrast(values,level):
    rng=random.Random(20261212)
    n=len(values); boot=sorted(mean(rng.choices(values,k=n)) for _ in range(10000))
    a=(1-level)/2
    return {"mean":mean(values),"ci_level":level,"ci":[boot[int(a*10000)],boot[min(9999,int((1-a)*10000)-1)]]}


def main():
    subjects=load()
    tests={}
    for a,b in [("match","frame"),("frame","blank"),("nonmatch_old","blank"),("nonmatch_new","blank")]:
        tests[a+"_minus_"+b]=contrast([s[a]-s[b] for s in subjects],.95 if a=="match" else .9875)
    tests["nonmatch_average_minus_blank"]=contrast([(s["nonmatch_old"]+s["nonmatch_new"])/2-s["blank"] for s in subjects],.9875)
    print(json.dumps({"scope":"same-data analysis of 2AFC recognition after an interruption, not delayed chess recall or independent cohort",
                      "source":URL,"sha256":SHA,"subjects":len(subjects),"trials":200*len(subjects),
                      "mean_accuracy":{k:mean(s[k] for s in subjects) for k in CONDITIONS},"contrasts":tests},indent=2,allow_nan=False))


if __name__=="__main__":
    main()
