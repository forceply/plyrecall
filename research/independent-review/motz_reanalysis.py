"""Independent raw-data reanalysis of published Motz 2017 cohorts; no raw data exported.
Source attribution DOI 10.1371/journal.pone.0181775, OSF j2h8y CC BY 4.0.
Not a fresh independent population or a replication of fitted model predictions.
"""
import csv, hashlib, io, json, math, random, urllib.request
from collections import defaultdict
from statistics import fmean
BASE="https://files.osf.io/v1/resources/j2h8y/providers/osfstorage/"
DATA=[
("5915d8809ad5a1024fbbe112","83769be7bc7c0aeebbcd7e4016ad2f3f99de5f18de7403d08a7701406070c782","5915d87db83f69024d0ddfa9","2206d0352e6ccf165b65874676b0b1fa66aa0646eec1d840c59009112bb6aba9",79),
("59160bd2b83f69024f1a6fdd","e030923cb58a7cb3467599c34aa1ff05fb412619c51d5b5b27cd68eba0eec629","59160bd4594d90024ec21d88","36c04228bc7fb88871342a6b9427f7a5494e08f5c15c09f9dc986425079fd423",199)]
def rows(key,sha):
    with urllib.request.urlopen(BASE+key,timeout=60) as r:
        b=r.read(50_000_001)
    assert len(b)<=50_000_000 and hashlib.sha256(b).hexdigest()==sha,"source checksum"
    return csv.DictReader(io.StringIO(b.decode("utf-8-sig")))
def norm(s): return s.strip().casefold()
def cell(r):
    c=(r["memory_condition"],r["enthusiasm_condition"])
    assert c[0] in ("spaced","massed") and c[1] in ("neutral","enthused")
    return c
def load(spec):
    a,ha,b,hb,n=spec
    people=defaultdict(lambda:dict(study=defaultdict(list),test={}))
    for r in rows(a,ha):
        if r["trial_type"]!="flashcard": continue
        person=people[r["subject_id"]]
        k=(norm(r["front"]),norm(r["back"]))
        assert all(k)
        dur=(float(r["total_time_front"])+float(r["total_time_back"]))/1000
        assert math.isfinite(dur) and dur>0
        person["study"][k].append((int(r["word_appearance_count"]),cell(r),dur,float(r["time_elapsed"])/1000))
    for r in rows(b,hb):
        if r["test_question"]!="1":continue
        person=people[r["subject_id"]]
        k=(norm(r["indonesian"]),norm(r["english"]))
        assert k not in person["test"]
        v=json.loads(r["responses"],strict=False)
        person["test"][k]=(cell(r),norm(v["Q0"])==k[1])
    assert len(people)==n
    result=[]; overlaps=0
    for p in people.values():
        assert len(p["study"])==36 and p["study"].keys()==p["test"].keys()
        s=set(); t=set(); dwell=0
        for k,events in p["study"].items():
            es=sorted(events)
            assert [x[0] for x in es]==[0,1,2,3]
            s.update(x[1] for x in es); t.add(p["test"][k][0])
            dwell+=sum(x[2] for x in es)
            for x,y in zip(es,es[1:]):
                assert y[3]>x[3]
                overlaps+=int(y[3]-x[3]+.01<y[2])
        assert len(s)==len(t)==1
        result.append((s.pop(),t.pop(),fmean(y for _,y in p["test"].values()),dwell))
    return result,overlaps
def estimate(data,mode):
    c=defaultdict(list)
    for study,test,y,dwell in data:
        if study!=test and mode=="exclude":continue
        c[study if mode=="study" else test].append((y,dwell))
    def contrast(c):
        return fmean(fmean(y for y,d in c["spaced",e])-fmean(y for y,d in c["massed",e]) for e in ("neutral","enthused"))
    rng=random.Random(612121)
    draws=sorted(contrast({k:rng.choices(v,k=len(v)) for k,v in c.items()}) for _ in range(4000))
    return dict(participants=sum(map(len,c.values())),spacing=contrast(c),ci95=[draws[100],draws[3899]],
        mean_dwell_by_assigned_arm={a:fmean(d for (arm,_),v in c.items() if arm==a for _,d in v) for a in ("massed","spaced")})
def main():
    out=[]
    for spec in DATA:
        people,overlap=load(spec)
        out.append(dict(joined=len(people),assignment_conflicts=sum(s!=t for s,t,_,_ in people),overlap=overlap,
            sensitivity={m:estimate(people,m) for m in ["exclude","study","test"]}))
    assert out[0]["assignment_conflicts"]==1 and out[1]["assignment_conflicts"]==0
    assert abs(out[1]["sensitivity"]["exclude"]["spacing"]-.22271345443515267)<1e-12
    print(json.dumps({"source":"Motz et al. 2017, OSF j2h8y, same-data reanalysis","experiments":out},indent=2,allow_nan=False))
if __name__=="__main__": main()

