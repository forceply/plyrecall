"""Independent aggregate-data reanalysis and synthetic falsification controls.
No external dependencies, downloaded data, upstream implementation, or human claim.
"""
import hashlib
import json
import math
from pathlib import Path
from statistics import mean

ROOT = Path(__file__).resolve().parent
source = ROOT / "forgetting-table3.json"
data = json.loads(source.read_text())
times = data["days"]


def fit_loglinear(x, y):
    xbar, ybar = mean(x), mean(y)
    slope = sum((a-xbar)*(b-ybar) for a,b in zip(x,y))/sum((a-xbar)**2 for a in x)
    return ybar-slope*xbar, slope


def prediction_errors(times, values, logarithmic):
    x = [math.log(t) if logarithmic else t for t in times]
    y = [math.log(v) for v in values]
    predictions = []
    for i in range(len(x)):
        a,b = fit_loglinear(x[:i]+x[i+1:],y[:i]+y[i+1:])
        predictions.append(math.exp(a+b*x[i]))
    return {"predictions": predictions, "rmse": math.sqrt(mean((p-v)**2 for p,v in zip(predictions,values)))}


def main():
    curves = {}
    for name, values in data["series"].items():
        curves[name] = {
            "first_minus_last": values[0]-values[-1],
            "nine_hours_to_one_day_change": values[3]-values[2],
            "strict_increases": sum(b>a for a,b in zip(values,values[1:])),
            "loo_exponential": prediction_errors(times,values,False),
            "loo_power": prediction_errors(times,values,True)
        }
    # Same published aggregate, not individual-level replication.
    theoretical_fraction = 100*16.76/78.73
    assert round(theoretical_fraction,2) == 21.29
    assert all(x["first_minus_last"]>0 for x in curves.values())
    assert curves["Dros"]["nine_hours_to_one_day_change"] > 0
    # Count own decision edges in a uniform tree; distinguish side and
    # opponent branching. Recurrence is independent from the paper's prose.
    tree = []
    for depth in [16,18,20,22]:
        for branch in [1,2,3,4]:
            sides = {}
            for own_first in [True,False]:
                nodes, own = 1, 0
                for ply in range(depth):
                    if (ply%2==0)==own_first:
                        own += nodes
                    else:
                        nodes *= branch
                sides["white" if own_first else "black"] = own
            tree.append({"depth_plies":depth,"opponent_branching":branch,**sides,"total":sum(sides.values())})
    assert next(r for r in tree if r["depth_plies"]==20 and r["opponent_branching"]==1)["total"]==20
    # Nonidentification proof: both worlds agree with observed action 0;
    # the never-logged action 1 can be worse or better. No sample size fixes it.
    worlds = [{"logged_action":0,"logged_success":.7,"unlogged_success":p,"policy_gain":p-.7} for p in [.1,.9]]
    assert worlds[0]["policy_gain"]<0<worlds[1]["policy_gain"]
    # Identical predictions on logged actions (hence identical log-loss),
    # opposite policy ranking for unlogged actions.
    log_loss = -(.7*math.log(.7)+.3*math.log(.3))
    out={"schema_version":1,"scope":"C0 aggregate arithmetic and synthetic counterexamples; not human or scheduler replication",
         "input_sha256":hashlib.sha256(source.read_bytes()).hexdigest(),
         "forgetting":{"curves":curves,"interpretation":"savings only; leave-one-delay-out model comparison exploratory, four individuals, no population inference"},
         "opening":{"published_theoretical_fraction_percent_recomputed":theoretical_fraction,"tree_sensitivity":tree,"interpretation":"own move edges under idealized fixed branching; not an exact reproduction of Table 4 or an observed repertoire"},
         "off_policy":{"same_logged_log_loss":log_loss,"worlds":worlds,"interpretation":"counterexample to identifying a new policy without overlap"}}
    print(json.dumps(out,indent=2,allow_nan=False))


if __name__=="__main__":
    main()
