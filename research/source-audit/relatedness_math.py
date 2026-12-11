"""Exact synthetic checks of outcome-defined subgroups and model-relative effects."""
import json
from collections import defaultdict
from fractions import Fraction as F
from math import comb

def conditional(n):
    # Both treatments have identical true probability .5; independent item sets.
    count=defaultdict(int)
    for a in range(n+1):
        for b in range(n+1):
            count[a-b]+=comb(n,a)*comb(n,b)
    total=2**(2*n)
    assert sum(count.values())==total
    assert all(count[k]==comb(2*n,n+k) for k in count)
    assert sum(k*v for k,v in count.items())==0
    positive=sum(v for k,v in count.items() if k>0)
    advantage=F(sum(k*v for k,v in count.items() if k>0),n*positive)
    # An independent second assessment has the same symmetric distribution.
    heldout=F(sum(k*v for k,v in count.items()),n*total)
    assert advantage>0 and heldout==0
    return {"items_per_treatment":n,"tie_probability":float(F(count[0],total)),
            "selected_group_observed_advantage":float(advantage),
            "independent_assessment_expected_advantage":float(heldout)}

def model_reference(p):
    # Two independent equal-probability retrieval routes.
    test=1-(1-p)**2
    return {"restudy":float(p),"test":float(test),"difference":float(test-p)}

if __name__=="__main__":
    assert model_reference(F(3,10))["difference"]==model_reference(F(7,10))["difference"]
    assert model_reference(F(1,2))["difference"]!=model_reference(F(4,5))["difference"]
    print(json.dumps({"scope":"C0 invented probabilities; not a human estimate",
        "outcome_defined_groups":[conditional(n) for n in (10,20,40,80)],
        "equal_mechanism_different_baselines":[model_reference(p) for p in (F(3,10),F(7,10),F(1,2),F(4,5))]},indent=2))
