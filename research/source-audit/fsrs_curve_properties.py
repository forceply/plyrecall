"""Original mathematical oracle for a two-power mixture, not FSRS-7 code."""
import json
import math
import random

EPS=1e-5

def recall(t, components):
    weights=sum(w for w,s,c,d in components)
    return EPS+(1-2*EPS)*sum(w*(1+c*t/s)**(-d) for w,s,c,d in components)/weights

def derivative(t, components):
    weights=sum(w for w,s,c,d in components)
    return -(1-2*EPS)*sum(w*d*c/s*(1+c*t/s)**(-d-1) for w,s,c,d in components)/weights

def inverse(target,components):
    if not EPS<target<1-EPS:
        raise ValueError("no finite positive solution in unrestricted mathematical curve")
    lo,hi=0.,1.
    while recall(hi,components)>target:
        hi*=2
    for _ in range(100):
        mid=(lo+hi)/2
        if recall(mid,components)>target:lo=mid
        else:hi=mid
    return (lo+hi)/2

def main():
    rng=random.Random(20261214)
    max_residual=0.
    for _ in range(128):
        c=[(10**rng.uniform(-1,1),10**rng.uniform(-2,2),10**rng.uniform(-1,1),rng.uniform(.1,.9)) for _ in range(2)]
        assert abs(recall(0,c)-(1-EPS))<1e-12
        prev=recall(0,c)
        for t in (1e-6,1e-3,.01,.1,1,10,100,1000):
            v=recall(t,c)
            assert EPS<v<prev and derivative(t,c)<0
            prev=v
        for target in (.99,.95,.9,.8,.5):
            res=abs(recall(inverse(target,c),c)-target)
            max_residual=max(max_residual,res)
            assert res<1e-10
    ex=[(1.,.2,1.,.5),(1.,10.,.25,.4)]
    x=inverse(.9,ex)
    assert abs(x-.2)>1e-3 and abs(x-10)>1e-3
    print(json.dumps({"scope":"C0 general dual-power mixture, no actual FSRS parameter/state update or implementation parity",
                      "random_cases":128,"inversions":640,"max_inverse_residual":max_residual,
                      "example_component_stabilities":[.2,10.],"example_mixed_90_interval":x,
                      "zero_time":recall(0,ex)},indent=2))

if __name__=="__main__":
    main()
