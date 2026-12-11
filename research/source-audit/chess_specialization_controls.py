"""Published aggregate arithmetic and hypothetical planning, not empirical replication."""
import json
import math
from statistics import NormalDist

# Selected printed group totals, Bilalic et al. (2009) tables 3 and 4.
# Recall is transformed units, NOT raw percentage points; solution error pawn units.
recall={"french":{"french":75,"sicilian":70},"sicilian":{"french":69,"sicilian":79}}
error={"french":{"french":.49,"sicilian":.48},"sicilian":{"french":.97,"sicilian":.13}}
def own_other(data):
    own=(data["french"]["french"]+data["sicilian"]["sicilian"])/2
    other=(data["french"]["sicilian"]+data["sicilian"]["french"])/2
    return {"own":own,"other":other,"own_minus_other":own-other}
def eta(f,df1,df2):return f*df1/(f*df1+df2)
def sample_n(delta,sd,power=.9,alpha=.05):
    z=NormalDist()
    return math.ceil(((z.inv_cdf(1-alpha/2)+z.inv_cdf(power))*sd/delta)**2)
def main():
    rr=own_other(recall);ee=own_other(error)
    assert rr["own_minus_other"]==7.5 and abs(ee["own_minus_other"]+.415)<1e-12
    effects={"recall_interaction":eta(46.96,1,156),"solution_interaction":eta(13.87,1,64)}
    assert round(effects["recall_interaction"],2)==.23
    assert round(effects["solution_interaction"],2)==.18
    # Synthetic planning sensitivity for learner-level paired proportions.
    plan=[]
    for sd in (.15,.25,.35):
        for delta in (.05,.08,.10):
            n=sample_n(delta,sd)
            plan.append({"sd":sd,"target_absolute_difference":delta,"completers":n,"enrolled_at_20pct_missing":math.ceil(n/.8)})
    print(json.dumps({"scope":"C0 printed-summary arithmetic, not raw recall percent or inferential replication; hypothetical paired-design planning only",
                      "source":"10.1111/j.1551-6709.2009.01030.x","recall_transformed":rr,"solution_error_pawns":ee,
                      "partial_eta_squared":effects,"power_sensitivity":{"power":.9,"two_sided_alpha":.05,"rows":plan}},indent=2))
if __name__=="__main__":main()
