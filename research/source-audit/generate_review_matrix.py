"""Generate reviewer disposition suggestions; does not approve claims."""
import json
from collections import Counter
from pathlib import Path

root=Path(__file__).resolve().parent
entries=json.loads((root/"claims.json").read_text())["entries"]
fields=("affiliations","funding","conflicts","population","controls","splits","effect_uncertainty","replication","code","data","weights","rights")
rows=[]
for e in entries:
    status=e["status"]
    if status=="independently-replicated":
        decision="review scoped computation only"
        scope=e["verification"]["kind"]
    elif status in {"rejected","failed-replication","inconclusive"}:
        decision="retain contrary or uncertain evidence; no positive admission"
        scope="published negative result or bounded counterexample/exploration"
    elif status=="candidate":
        decision="hold for targeted verification"
        scope="exploratory or incomplete evidence"
    else:
        decision="literature input only; independent scientific review required"
        scope="author-reported"
    rows.append({"id":e["id"],"tier":e["tier"],"status":status,"recommended_disposition":decision,"scope":scope,
                 "null_fields":[k for k in fields if e.get(k) is None],
                 "limitations":e["limitations"],"source":e["url"],"admission":e["admission"]})
out={"schema_version":1,"disclaimer":"No independent approval; null can mean unavailable or inapplicable and requires review, non-null not proof of completeness.",
     "counts":dict(Counter(r["recommended_disposition"] for r in rows)),
     "null_field_counts":{k:sum(k in r["null_fields"] for r in rows) for k in fields},
     "claims":rows}
(root/"reviewer-matrix.json").write_text(json.dumps(out,indent=2)+"\n")
print(len(rows),"reviewer matrix entries")
