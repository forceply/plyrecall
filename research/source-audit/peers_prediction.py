"""Independent, bounded repeated-session free-recall prediction; standard library only."""
import csv
import hashlib
import io
import json
import math
import random
import urllib.request
from collections import Counter, defaultdict
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from statistics import mean

ROOT=Path(__file__).resolve().parent
MAN=json.loads((ROOT/"peers-manifest.json").read_text())
BASE=f"https://raw.githubusercontent.com/{MAN['repository']}/{MAN['revision']}/"


def fetch(f):
    with urllib.request.urlopen(BASE+f["path"],timeout=30) as r:
        raw=r.read(f["bytes"]+1)
    assert len(raw)==f["bytes"]
    assert hashlib.sha1(b"blob "+str(len(raw)).encode()+b"\0"+raw).hexdigest()==f["git_blob_sha1"]
    rows=csv.DictReader(io.StringIO(raw.decode("utf-8-sig")),delimiter="\t")
    presented=defaultdict(list); recalled=defaultdict(set); started=set(); names={}
    for r in rows:
        typ=r["trial_type"]
        if typ not in {"WORD","REC_WORD","REC_START"}:continue
        if typ=="REC_START":
            started.add(r["trial"]);continue
        if r["item_num"] in {"","n/a","-1"}:
            assert typ!="WORD"
            continue
        i=int(r["item_num"])
        if typ=="WORD":
            name=r["item_name"].strip().casefold()
            assert name not in {"","n/a"}
            assert names.setdefault(i,name)==name
            presented[r["trial"]].append(i)
        else:
            recalled[r["trial"]].add(i)
    events=[];bad=0
    for trial,items in presented.items():
        if len(items)!=16 or len(set(items))!=16 or trial not in started:
            bad+=1;continue
        events.extend((i,int(i in recalled[trial])) for i in items)
    assert events
    return events,names,bad,len(presented)-bad


def load():
    files=[f for subject in MAN["subjects"] for f in subject["files"]]
    with ThreadPoolExecutor(max_workers=6) as ex:
        results=list(ex.map(fetch,files))
    mapping={};subjects=[];excluded=0;lists=0
    for n,subject in enumerate(MAN["subjects"]):
        sessions=[]
        for events,names,bad,ok in results[n*6:(n+1)*6]:
            for k,v in names.items():
                assert mapping.setdefault(k,v)==v
            sessions.append(events);excluded+=bad;lists+=ok
        subjects.append((subject["split"],sessions))
    return subjects,excluded,lists


def update(stats,events):
    for i,y in events:
        for key in (None,i):
            stats[key][0]+=y;stats[key][1]+=1


def prior(pair,center,strength):
    return (pair[0]+strength*center)/(pair[1]+strength)


def logit(p):
    return math.log(p/(1-p))


def metrics(y,p):
    p=min(.999,max(.001,p))
    return (-math.log(p if y else 1-p),(p-y)**2,p-y)


def average(values):
    return dict(zip(("logloss","brier","calibration_bias"),[mean(v[i] for v in values) for i in range(3)]))


def paired_ci(vals):
    rng=random.Random(20261216)
    boot=sorted(mean(rng.choices(vals,k=len(vals))) for _ in range(10000))
    return {"difference":mean(vals),"ci95":[boot[250],boot[9749]]}


def main():
    subjects,excluded,lists=load()
    pop=defaultdict(lambda:[0,0]);test=[]
    for split,sessions in subjects:
        if split=="train":
            for events in sessions:update(pop,events)
        else:test.append(sessions)
    assert len(test)==8
    gp=prior(pop[None],.5,2)
    users=[];micro=defaultdict(list);strata=defaultdict(lambda:defaultdict(list))
    for sessions in test:
        hist=defaultdict(lambda:[0,0]);scores=defaultdict(list)
        for events in sessions[:3]:update(hist,events)
        for events in sessions[3:]:
            for i,y in events:
                ip=prior(pop[i],gp,10);up=prior(hist[None],gp,20)
                adj=logit(ip)+logit(up)-logit(gp)
                cp=min(.999,max(.001,1/(1+math.exp(-adj))))
                hp=prior(hist[i],cp,5)
                for model,p in [("global",gp),("item",ip),("learner",up),("combined",cp),("personalized",hp)]:
                    m=metrics(y,p)
                    scores[model].append(m);micro[model].append(m)
                    strata["previously_exposed" if hist[i][1] else "novel"][model].append(m)
            update(hist,events)
        users.append({k:average(v) for k,v in scores.items()})
    models=list(users[0])
    macro={k:{m:mean(u[k][m] for u in users) for m in users[0][k]} for k in models}
    comparisons={a+"_minus_"+b:paired_ci([u[a]["logloss"]-u[b]["logloss"] for u in users])
                 for a,b in [("combined","global"),("personalized","combined")]}
    print(json.dumps({"scope":"exploratory CC0 repeated-session free recall; not elapsed-time review or scheduler validation",
                      "dataset":MAN["dataset"],"revision":MAN["revision"],"subjects":len(subjects),"train_subjects":8,"test_subjects":8,
                      "files":96,"included_lists":lists,"excluded_lists":excluded,
                      "train_trials":pop[None][1],"test_trials":len(micro["global"]),
                      "macro":macro,"micro":{k:average(v) for k,v in micro.items()},
                      "strata":{s:{"n":len(v["global"]),"models":{k:average(a) for k,a in v.items()}} for s,v in strata.items()},
                      "primary_logloss_contrasts":comparisons},indent=2,allow_nan=False))


if __name__=="__main__":
    main()
