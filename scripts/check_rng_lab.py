"""Independent SHA-256 reference and R-D1 regression (no human data)."""
import argparse
import hashlib
import itertools
import json
import struct
import subprocess
from pathlib import Path

PREFIX = b"plyrecall-rng-v3\0"
MASK = (1 << 64) - 1
DOMAINS = (1, 2, 3, 11, 12, 13)


def draw(seed, domain, item, attempt):
    return int.from_bytes(hashlib.sha256(PREFIX + struct.pack("<QQII", seed, domain, item, attempt)).digest()[:8], "little")


def audit(binary):
    tuples = set(itertools.product(range(100000,100128), DOMAINS, range(16), range(2)))
    pairs = []
    for s in range(100000,100128,2):
        for d in (1,2,11):
            for i in range(16):
                pairs += [((s,d,i,1),(s+1,d,i,0)),((s,d,i,0),(s+1,d,i,1))]
    # Original XOR-combined domain factor can be canceled by changing seed.
    multiplier = 0x9e3779b97f4a7c15
    domain_pairs = []
    for d1,d2 in itertools.combinations(DOMAINS,2):
        for seed in (0,1,100000,MASK):
            for item,attempt in ((0,0),(7,9),(2**32-1,2**32-1)):
                a=(seed,d1,item,attempt)
                b=(seed ^ (d1*multiplier & MASK) ^ (d2*multiplier & MASK),d2,item,attempt)
                domain_pairs.append((a,b))
                tuples.update((a,b))
    tuples.update(itertools.product((0,MASK),(0,MASK),(0,2**32-1),(0,2**32-1)))
    ordered=sorted(tuples)
    data="".join(json.dumps(t)+"\n" for t in ordered)
    raw=subprocess.check_output([binary,"rng-audit"],input=data.encode(),timeout=60)
    actual=list(map(int,raw.splitlines()))
    expected=[draw(*t) for t in ordered]
    if actual != expected:
        raise ValueError("Rust/Python independent RNG mismatch")
    values=dict(zip(ordered,actual))
    if any(values[a]==values[b] for a,b in pairs+domain_pairs):
        raise ValueError("reviewer tuple alias regression")
    if len(set(actual)) != len(actual):
        raise ValueError("unexpected 64-bit collision in fixed finite audit")
    repeat=subprocess.check_output([binary,"rng-audit"],input=data.encode(),timeout=60)
    if repeat!=raw:
        raise ValueError("same-event pairing not deterministic")
    return dict(status="passed",protocol="sha256-tuple-v3",tuples=len(ordered),
                reviewer_seed_alias_pairs=len(pairs),old_domain_alias_pairs=len(domain_pairs),
                distinct_outputs=len(set(actual)),canonical_sha256=hashlib.sha256(raw).hexdigest(),
                scope="finite regression, not mathematical proof of collision-free 64-bit outputs")


if __name__=="__main__":
    p=argparse.ArgumentParser()
    p.add_argument("--binary",required=True)
    p.add_argument("--output",type=Path,required=True)
    a=p.parse_args()
    try:
        result=audit(a.binary)
    except Exception as e:
        a.output.write_text(json.dumps(dict(status="failed",error=str(e)))+"\n")
        raise
    a.output.write_text(json.dumps(result,sort_keys=True,indent=2)+"\n")
    print(json.dumps(result,sort_keys=True))
