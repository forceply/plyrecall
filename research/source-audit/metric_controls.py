"""Original exact counterexamples; no third-party implementation or data."""
import json
import math
from statistics import mean


def logloss(y,p):
    return mean(-math.log(v if a else 1-v) for a,v in zip(y,p))


def brier(y,p):
    return mean((a-v)**2 for a,v in zip(y,p))


def auc(y,p):
    yes=[v for a,v in zip(y,p) if a]; no=[v for a,v in zip(y,p) if not a]
    return mean((a>b)+.5*(a==b) for a in yes for b in no)


def scores(y,p):
    return {"logloss":logloss(y,p),"brier":brier(y,p),"auc":auc(y,p),
            "one_bin_rmse":abs(mean(y)-mean(p))}


def main():
    y=[0,0,1,1]
    # All reviews share a single history bin; both models exactly match its mean.
    good=scores(y,[.01,.01,.99,.99]); bad=scores(y,[.99,.99,.01,.01])
    assert good["one_bin_rmse"]<1e-12 and bad["one_bin_rmse"]<1e-12
    assert bad["logloss"]>good["logloss"]*100
    # Strictly monotonic rescaling keeps ranks fixed.
    calibrated=scores([0]*8+[1]*2+[0]*2+[1]*8,[.2]*10+[.8]*10)
    distorted=scores([0]*8+[1]*2+[0]*2+[1]*8,[.8]*10+[.99]*10)
    assert calibrated["auc"]==distorted["auc"] and distorted["logloss"]>calibrated["logloss"]
    # One prolific user and one small user, both have observed successes only:
    # A per-user losses .1, 1.0; B .4, .4. Construct actual probabilities.
    counts=[1000,10]
    models={}
    for name,losses in [("A",[.1,1]),("B",[.4,.4])]:
        per=[logloss([1]*n,[math.exp(-l)]*n) for n,l in zip(counts,losses)]
        models[name]={"macro":mean(per),"micro":sum(n*l for n,l in zip(counts,per))/sum(counts)}
    assert models["A"]["macro"]>models["B"]["macro"] and models["A"]["micro"]<models["B"]["micro"]
    print(json.dumps({"scope":"C0 synthetic existence proofs, not FSRS implementation or empirical rankings",
                      "bin_cancellation":{"good":good,"bad":bad},
                      "rank_calibration":{"calibrated":calibrated,"distorted":distorted},
                      "aggregation_reversal":{"counts":counts,"models":models}},indent=2,allow_nan=False))


if __name__=="__main__":
    main()
