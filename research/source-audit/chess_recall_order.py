"""Independent exploratory order-consistency analysis of public chess memory data."""
import hashlib
import io
import json
import random
import urllib.request
import xml.etree.ElementTree as ET
import zipfile
from collections import Counter, defaultdict
from statistics import mean

URL="https://journals.plos.org/plosone/article/file?id=10.1371%2Fjournal.pone.0118756.s001&type=supplementary"
SHA="4afc40e31be27864b455a2a6a1f1c610ce6156872f774357623d058d8eb4e5d4"
NS={"m":"http://schemas.openxmlformats.org/spreadsheetml/2006/main"}


def load():
    with urllib.request.urlopen(URL,timeout=40) as r:
        raw=r.read(1_000_001)
    assert len(raw)==135369 and hashlib.sha256(raw).hexdigest()==SHA
    with zipfile.ZipFile(io.BytesIO(raw)) as z:
        strings=["".join(e.itertext()) for e in ET.fromstring(z.read("xl/sharedStrings.xml")).findall("m:si",NS)]
        root=ET.fromstring(z.read("xl/worksheets/sheet1.xml"))
        rows=[]
        for row in root.findall("m:sheetData/m:row",NS):
            vals={}
            for c in row:
                v=c.find("m:v",NS)
                if v is not None:
                    vals["".join(x for x in c.get("r") if x.isalpha())]=strings[int(v.text)] if c.get("t")=="s" else v.text
            if vals:rows.append(vals)
    assert [rows[0][c] for c in "ADEFGIJK"]==["num","group","position","structure","trial","pieceorder","piece","square"]
    groups=defaultdict(list); people={}
    for row in rows[1:]:
        a,d,e,f,g,i,j,k=[row[c] for c in "ADEFGIJK"]
        assert d in ("0","1") and f in ("0","1") and g in ("1","2") and j and k
        assert int(e)%2==int(f)
        assert people.setdefault(a,d)==d
        groups[a,e,f,g].append((int(i),(j,k)))
    assert len(rows)==2357 and len(groups)==403 and Counter(people.values())=={"0":25,"1":25}
    return people,groups


def ordered(rows):
    seq=sorted(rows)
    if [i for i,_ in seq]!=list(range(1,len(seq)+1)):
        return None
    tokens=[v for _,v in seq]
    if len(set(tokens))!=len(tokens):
        return None
    return tokens


def adjacent(tokens):
    return {frozenset((a,b)) for a,b in zip(tokens,tokens[1:])}


def stats(people,values):
    strata={g:[] for g in ("0","1")}
    available=Counter()
    for a,g in people.items():
        for f in ("0","1"):
            if values.get((a,f)):available[g,f]+=1
        if values.get((a,"0")) and values.get((a,"1")):
            strata[g].append((mean(values[a,"0"]),mean(values[a,"1"])))
    assert all(strata.values())
    def estimate(s):
        return mean(b-a for a,b in s)
    diff=estimate(strata["1"])-estimate(strata["0"])
    rng=random.Random(20261215)
    boot=sorted(estimate(rng.choices(strata["1"],k=len(strata["1"])))-estimate(rng.choices(strata["0"],k=len(strata["0"]))) for _ in range(10000))
    return {"groups":{g:{"eligible_both":len(s),"available_structure0":available[g,"0"],"available_structure1":available[g,"1"],
                        "mean_structure0":mean(a for a,b in s),"mean_structure1":mean(b for a,b in s),"within_person_difference":estimate(s)} for g,s in strata.items()},
            "group1_minus_group0_difference_in_differences":diff,"ci95":[boot[250],boot[9749]]}


def main():
    people,groups=load()
    exclusions=Counter(); accepted=Counter(); adjacency=defaultdict(list); counts=defaultdict(list)
    boards=sorted({(a,e,f) for a,e,f,g in groups})
    for a,e,f in boards:
        group=people[a]
        x=ordered(groups[a,e,f,"1"]) if (a,e,f,"1") in groups else None
        y=ordered(groups[a,e,f,"2"]) if (a,e,f,"2") in groups else None
        if x is not None:counts[a,f].append(len(x))
        if x is None or y is None:
            exclusions[group,f,"missing_or_invalid_order"]+=1
            continue
        common=set(x)&set(y);k=len(common)
        if k<3:
            exclusions[group,f,"fewer_than_three_common"]+=1
            continue
        ax=adjacent([v for v in x if v in common]);ay=adjacent([v for v in y if v in common])
        assert len(ax)==len(ay)==k-1
        adjacency[a,f].append(len(ax&ay)/(k-1)-2/k)
        accepted[group,f]+=1
    print(json.dumps({"scope":"same-data exploratory chess placement ordering, numeric structure labels; no correct recall, chess moves or chunk identification",
                      "sha256":SHA,"source":URL,"participants":len(people),"placement_rows":2356,"observed_boards":len(boards),
                      "accepted_boards":{"_".join(k):v for k,v in sorted(accepted.items())},
                      "excluded_boards":{"_".join(k):v for k,v in sorted(exclusions.items())},
                      "primary_chance_adjusted_adjacency":stats(people,adjacency),"secondary_first_trial_placement_count":stats(people,counts)},indent=2,allow_nan=False))


if __name__=="__main__":
    main()
