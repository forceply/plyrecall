"""Counterbalanced human context reanalysis. Aggregate results only."""
import argparse
import hashlib
import io
import json
import pathlib
import zipfile
import xml.etree.ElementTree as ET
import numpy as np
from scipy.stats import t
import pilot

URL="https://journals.plos.org/plosone/article/file?type=supplementary&id=10.1371/journal.pone.0201780.s002"
SHA="0ba7367ef233a95e76df79115b628d23592bb00faf9be19c02cab9d7cd122759"
NS={"m":"http://schemas.openxmlformats.org/spreadsheetml/2006/main"}
CONDITIONS=("rest","2back","sounds")
MODELS=("null","immediate","immediate_order","condition","interaction")

def parse(b):
    if hashlib.sha256(b).hexdigest()!=SHA: raise ValueError("source checksum")
    z=zipfile.ZipFile(io.BytesIO(b))
    ss=["".join(t.text or "" for t in s.findall(".//m:t",NS)) for s in ET.fromstring(z.read("xl/sharedStrings.xml")).findall("m:si",NS)]
    def cells(i):
        d={}
        for c in ET.fromstring(z.read(f"xl/worksheets/sheet{i}.xml")).findall(".//m:c",NS):
            v=c.find("m:v",NS)
            if v is not None and v.text is not None: d[c.get("r")]=ss[int(v.text)] if c.get("t")=="s" else float(v.text)
        return d
    summary=cells(37); ratio=cells(38)
    if [summary.get(f"{c}1") for c in "FGH"]!=["Rest","2Back","Rest+Sounds"]: raise ValueError("summary headers")
    rows=[]; mismatches=[]
    for i in range(1,37):
        d=cells(i); r=i+1; order=summary[f"E{r}"]
        if sorted(order)!=["A","B","C"] or summary[f"B{r}"]!=f"S{i}" or ratio[f"B{r}"]!=f"S{i}": raise ValueError("order alignment")
        seen=set()
        for j,(h,c,labels) in enumerate(zip((2,21,40),CONDITIONS,({"Rest"},{"nBack","n-Back"},{"Rest+Sounds","ABT"}))):
            if d[f"A{h}"] not in labels or [d[f"B{h}"],d[f"C{h}"]]!=["IR","DR"]: raise ValueError("condition header")
            items=[]
            for k in range(h+1,h+16):
                word=d.get(f"A{k}"); ir,dr=d.get(f"B{k}"),d.get(f"C{k}")
                if not isinstance(word,str) or not word or word in seen or ir not in (None,1) or dr not in (None,1): raise ValueError("invalid item")
                seen.add(word); items.append((i,word,c,order.index("ABC"[j]),int(ir==1),int(dr==1)))
            ni=sum(x[4] for x in items); nd=sum(x[5] for x in items)
            if not ni: raise ValueError("undefined ratio")
            col="FGH"[j]; a=ni!=summary[f"{col}{r}"]; b=abs(min(nd/ni,1)-ratio[f"{col}{r}"])>1e-6
            if a or b: mismatches.append({"condition":c,"immediate_score_mismatch":a,"ratio_mismatch":b})
            rows.extend(items)
    return rows,mismatches

def contrasts(rows):
    u=sorted({r[0] for r in rows}); outcomes={}
    for c in CONDITIONS:
        sub=[[r for r in rows if r[0]==k and r[2]==c] for k in u]
        i=np.array([sum(r[4] for r in a) for a in sub]); d=np.array([sum(r[5] for r in a) for a in sub])
        both=np.array([sum(r[4]*r[5] for r in a) for a in sub])
        recovery=np.divide(d-both,15-i,out=np.full(len(i),np.nan),where=i!=15)
        outcomes[c]={"immediate":i/15,"delayed":d/15,"published_ratio":np.minimum(d/i,1),"persistence":both/i,"recovery":recovery}
    means={c:{k:float(np.nanmean(v)) for k,v in o.items()} for c,o in outcomes.items()}
    effects=[]
    for c in ("sounds","2back"):
        for k in outcomes[c]:
            x=outcomes[c][k]-outcomes["rest"][k]; x=x[np.isfinite(x)]
            draw=np.random.default_rng(20261210).integers(0,len(x),size=(5000,len(x)))
            avg=float(x.mean()); margin=float(t.ppf(.975,len(x)-1)*x.std(ddof=1)/np.sqrt(len(x)))
            effects.append({"condition":c,"reference":"rest","metric":k,"n":len(x),"difference":avg,"paired_t_ci95":[avg-margin,avg+margin],"bootstrap_ci95":np.quantile(x[draw].mean(axis=1),[.025,.975]).tolist()})
    return means,effects

def feature(r,m):
    _,_,c,o,ir,_=r
    if m=="null": return [1.]
    x=[1.,float(ir)]
    if m=="immediate": return x
    x += [float(o==1),float(o==2)]
    if m=="immediate_order": return x
    x += [float(c=="2back"),float(c=="sounds")]
    if m=="interaction": x += [float(ir and c=="2back"),float(ir and c=="sounds")]
    return x

def evaluate(rows):
    y=np.array([r[5] for r in rows]); u=np.array([r[0] for r in rows]); item=np.array([pilot.bucket(r[1],"interference-word")==0 for r in rows])
    results=[]
    for split,folds in (("learner",[(u!=k,u==k) for k in np.unique(u)]),("item",[(~item,item)])):
        predictions={}; ix=None
        for m in MODELS:
            x=np.array([feature(r,m) for r in rows]); ps=[]; indices=[]
            for train,test in folds:
                w=pilot.fit(x[train],y[train]); ps.extend(pilot.sigmoid(x[test]@w)); indices.extend(np.flatnonzero(test))
            indices=np.array(indices)
            if ix is not None and not np.array_equal(indices,ix): raise AssertionError("fold alignment")
            ix=indices; predictions[m]=np.array(ps)
        for m,p in predictions.items():
            delta=pilot.losses(y[ix],p)-pilot.losses(y[ix],predictions["immediate_order"])
            slices={}
            for c in CONDITIONS:
                mask=np.array([rows[j][2]==c for j in ix]); slices[c]=pilot.metrics(y[ix][mask],p[mask])
            results.append({"schema_version":1,"scenario_id":"interference-prediction","model_id":m,"split_id":split,"seed":pilot.SEED,"dataset_revision":SHA,"evidence_tier":"C1-exploratory","qualification_status":"review-pending","metrics":pilot.metrics(y[ix],p),"slices":slices,"delta_vs_context_blind":float(delta.mean()),"learner_cluster_ci95":pilot.cluster_ci(delta,u[ix])})
    return results

def main():
    a=argparse.ArgumentParser(); a.add_argument("--output",type=pathlib.Path,required=True); p=a.parse_args(); p.output.mkdir(parents=True,exist_ok=True)
    rows,mismatches=parse(pilot.fetch(URL)); means,effects=contrasts(rows); metrics=evaluate(rows)
    summary={"source_doi":"10.1371/journal.pone.0201780.s002","input_sha256":SHA,"n":len(rows),"learners":len({r[0] for r in rows}),"items":len({r[1] for r in rows}),"summary_mismatches":mismatches,"means":means,"effects":effects,"qualification":"same-data reanalysis; context-specific effect, not generic memory mechanism"}
    (p.output/"interference-summary.json").write_text(json.dumps(summary,indent=2,allow_nan=False)+"\n")
    (p.output/"interference-metrics.jsonl").write_text("".join(json.dumps(r,allow_nan=False)+"\n" for r in metrics))
    (p.output/"SHA256SUMS").write_text("".join(hashlib.sha256(f.read_bytes()).hexdigest()+"  "+f.name+"\n" for f in sorted(p.output.glob("*.json*"))))
    print(json.dumps(summary,allow_nan=False))
    for r in metrics: print(r["split_id"],r["model_id"],r["metrics"]["log_loss"],r["learner_cluster_ci95"])
if __name__=="__main__": main()
