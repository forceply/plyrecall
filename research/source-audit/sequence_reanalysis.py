"""Independent reanalysis of public published human sequence-task summary data."""
import hashlib
import io
import json
import math
import random
import urllib.request
import xml.etree.ElementTree as ET
import zipfile
from collections import defaultdict
from statistics import mean

URL = "https://journals.plos.org/plosbiology/article/file?id=10.1371%2Fjournal.pbio.3002987.s010&type=supplementary"
SHA = "383276158e8cf84abebbe42e1977250144db62439d691bb6e7038fd8dc06d660"
NS = {"m": "http://schemas.openxmlformats.org/spreadsheetml/2006/main"}


def load():
    with urllib.request.urlopen(URL, timeout=45) as response:
        raw = response.read(2_000_001)
    if len(raw) > 2_000_000 or hashlib.sha256(raw).hexdigest() != SHA:
        raise ValueError("Unexpected source bytes")
    with zipfile.ZipFile(io.BytesIO(raw)) as z:
        wb = ET.fromstring(z.read("xl/workbook.xml"))
        assert wb.find("m:sheets/m:sheet", NS).get("name") == "Fig 2A"
        strings = ["".join(e.itertext()) for e in ET.fromstring(z.read("xl/sharedStrings.xml")).findall("m:si", NS)]
        root = ET.fromstring(z.read("xl/worksheets/sheet1.xml"))
        rows = []
        for row in root.findall("m:sheetData/m:row", NS):
            vals = {}
            for cell in row:
                col = "".join(c for c in cell.get("r") if c.isalpha())
                value = cell.find("m:v", NS)
                if value is None:
                    continue
                vals[col] = strings[int(value.text)] if cell.get("t") == "s" else value.text
            if vals:
                rows.append(vals)
    assert [rows[0][c] for c in "ABCDF"] == ["Subject ID", "block", "position", "Reaction time (s)", "Error rate"]
    subjects = defaultdict(dict)
    for row in rows[1:]:
        sid, block, position = row["A"], int(float(row["B"])), int(float(row["C"]))
        rt, err = float(row["D"]), float(row["F"])
        assert math.isfinite(rt) and rt > 0 and math.isfinite(err) and 0 <= err <= 1
        assert (block, position) not in subjects[sid]
        subjects[sid][block, position] = (rt, err)
    assert subjects and all(set(s) == {(b,p) for b in range(1,7) for p in range(1,6)} for s in subjects.values())
    return list(subjects.values())


def slope(vals):
    x = list(range(1, len(vals)+1))
    xm, ym = mean(x), mean(vals)
    return sum((a-xm)*(b-ym) for a,b in zip(x,vals))/sum((a-xm)**2 for a in x)


def paired_stats(values):
    rng = random.Random(20261210)
    n = len(values)
    observed = mean(values)
    boot = sorted(mean(rng.choices(values,k=n)) for _ in range(10000))
    rng = random.Random(20261211)
    extreme = sum(abs(mean(x*rng.choice((-1,1)) for x in values)) >= abs(observed)-1e-12 for _ in range(20000))
    return {"mean":observed,"ci95_percentile":[boot[249],boot[9749]],"sign_flip_p_two_sided":(extreme+1)/20001}


def analyze(subjects, max_position):
    slopes = [[slope([s[b,p][0] for p in range(1,max_position+1)]) for b in range(1,7)] for s in subjects]
    delta = paired_stats([s[-1]-s[0] for s in slopes])
    errors = [mean(s[6,p][1]-s[1,p][1] for p in range(1,max_position+1)) for s in subjects]
    return {"positions":max_position,"block_mean_slopes":[mean(s[i] for s in slopes) for i in range(6)],
            "block6_minus_block1_slope":delta,"error_rate_mean_change":mean(errors),
            "directional_result":"supported" if delta["ci95_percentile"][1]<0 else "inconclusive"}


def main():
    subjects = load()
    print(json.dumps({"schema_version":1,"source":URL,"sha256":SHA,"n_subjects":len(subjects),"n_aggregate_cells":len(subjects)*30,
                      "scope":"secondary analysis of human subject-level position/block means; not original mixed model, new sample, or causal strategy identification",
                      "primary":analyze(subjects,4),"sensitivity":analyze(subjects,5)},indent=2,allow_nan=False))


if __name__ == "__main__":
    main()
