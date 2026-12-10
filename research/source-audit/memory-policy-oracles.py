"""Independent mathematical diagnostics, no imported models or empirical claims."""
import itertools
import json
import math
from fractions import Fraction as F
from functools import lru_cache

# Static Beta uncertainty. u = elapsed/reference time, fixed latent probability.
def moment(a,b,u):
    return math.exp(math.lgamma(a+u)+math.lgamma(a+b)-math.lgamma(a)-math.lgamma(a+b+u))

def posterior(a,b,u,v,y):
    m=moment(a,b,u)
    return moment(a,b,u+v)/m if y else (moment(a,b,v)-moment(a,b,u+v))/(1-m)

def integrate(a,b,u,v,y,n=4096):
    # Simpson quadrature on smooth integer-shape synthetic beta densities.
    norm=math.exp(math.lgamma(a+b)-math.lgamma(a)-math.lgamma(b))
    num=den=0.
    for k in range(n+1):
        p=k/n
        w=1 if k in (0,n) else 4 if k%2 else 2
        density=norm*p**(a-1)*(1-p)**(b-1)
        likelihood=p**u if y else 1-p**u
        den+=w*density*likelihood
        num+=w*density*likelihood*p**v
    return num/den

def bayes():
    max_error=0.
    cases=0
    for a,b in [(2,2),(3,5),(8,3),(10,10)]:
        for k in range(1,8):
            expected=math.prod((a+j)/(a+b+j) for j in range(k))
            assert abs(moment(a,b,k)-expected)<1e-12
        for u,v in itertools.product((.25,1.,3.),repeat=2):
            m=moment(a,b,u)
            good=posterior(a,b,u,v,True)
            bad=posterior(a,b,u,v,False)
            prior=moment(a,b,v)
            assert bad<prior<good
            assert abs(m*good+(1-m)*bad-prior)<1e-12
            for y in (False,True):
                err=abs(posterior(a,b,u,v,y)-integrate(a,b,u,v,y))
                max_error=max(max_error,err)
                assert err<2e-6
                cases+=1
    a=b=2
    example={str(u):{"integrated":moment(a,b,u),"plugin":(.5)**u} for u in (.25,1.,2.,4.)}
    assert example["0.25"]["integrated"]<example["0.25"]["plugin"]
    assert example["2.0"]["integrated"]>example["2.0"]["plugin"]
    return {"posterior_cases":cases,"max_quadrature_error":max_error,"beta_2_2":example}

# PPE-style documented activation. All times explicitly in seconds.
def ppe(events,now,b=.08,m=.12,c=.1,x=.6):
    assert events and sorted(set(events))==list(events) and now>events[-1]
    ages=[now-t for t in events]
    weights=[t**(-x) for t in ages]
    T=sum(t*w for t,w in zip(ages,weights))/sum(weights)
    lags=[v-u for u,v in zip(events,events[1:])]
    d=b+m*sum(1/math.log(l+math.e) for l in lags)/len(lags) if lags else b
    return {"decay":d,"weighted_age":T,"activation":len(events)**c*T**(-d)}

def ppe_examples():
    massed=ppe([0,10,20],3620)
    spaced=ppe([0,3600,7200],10800)
    # Both histories have a last lag of 3600 seconds, earlier lags differ.
    assert spaced["decay"]<massed["decay"]
    wrong=ppe([0,3600/86400,7200/86400],10800/86400)
    assert abs(wrong["activation"]-spaced["activation"])>.01
    return {"massed":massed,"spaced":spaced,"unit_mismatch_days_instead_of_seconds":wrong}

# Invented worlds with same observable level state and different transitions.
# decay of unreviewed item, success gain, failure gain, cross-item shift on review.
WORLDS={"reinforcement":(1,2,1,0),"error_feedback":(1,1,3,0),
        "interference":(1,2,1,-1),"positive_transfer":(1,2,1,2)}
ACTIONS=(0,1,2)  # review item 0, review item 1, idle
STATES=list(itertools.product(range(5),repeat=2))
START=(1,3)
H=4
def cap(x):return max(0,min(4,x))
def recall(level):return F(level+1,6)
def reward(state):return sum(map(recall,state))/2
def transitions(world,state,action):
    decay,good,bad,cross=WORLDS[world]
    if action==2:
        return [(F(1),tuple(cap(x-decay) for x in state))]
    p=recall(state[action])
    result=[]
    for prob,gain in [(p,good),(1-p,bad)]:
        s=list(state)
        s[action]=cap(s[action]+gain)
        s[1-action]=cap(s[1-action]-decay+cross)
        result.append((prob,tuple(s)))
    assert sum(p for p,_ in result)==1
    return result

@lru_cache(None)
def bellman(world,state,h):
    if h==0:return reward(state),None
    scores=[sum(p*bellman(world,s,h-1)[0] for p,s in transitions(world,state,a)) for a in ACTIONS]
    best=max(scores)
    return best,scores.index(best)

def tree_two(world,state):
    # Enumerate all 3*3*3 contingent trees, independent of Bellman recursion.
    vals=[]
    for a,b,c in itertools.product(ACTIONS,repeat=3):
        edges=transitions(world,state,a)
        total=F(0)
        for (p,s),next_action in zip(edges,(b,c)):
            total+=p*sum(q*reward(t) for q,t in transitions(world,s,next_action))
        vals.append(total)
    return max(vals)

def fixed(world,seq,state=START):
    dist={state:F(1)}
    for a in seq:
        nxt={}
        for s,p in dist.items():
            for q,t in transitions(world,s,a):
                nxt[t]=nxt.get(t,F(0))+p*q
        assert sum(nxt.values())==1
        dist=nxt
    return sum(p*reward(s) for s,p in dist.items())

@lru_cache(None)
def transfer(actual,planned,state,h):
    if not h:return reward(state)
    a=bellman(planned,state,h)[1]
    return sum(p*transfer(actual,planned,s,h-1) for p,s in transitions(actual,state,a))

@lru_cache(None)
def greedy(world,state,h):
    if not h:return reward(state)
    a=min((0,1),key=lambda k:state[k])
    return sum(p*greedy(world,s,h-1) for p,s in transitions(world,state,a))

def policies():
    for w,s in itertools.product(WORLDS,STATES):
        assert bellman(w,s,2)[0]==tree_two(w,s)
    seqs=list(itertools.product(ACTIONS,repeat=H))
    values={w:{seq:fixed(w,seq) for seq in seqs} for w in WORLDS}
    robust=max(seqs,key=lambda seq:min(values[w][seq] for w in WORLDS))
    matrix={}
    for w in WORLDS:
        opt=bellman(w,START,H)[0]
        best_fixed=max(values[w].values())
        assert opt>=best_fixed and opt>=greedy(w,START,H)
        actual={p:transfer(w,p,START,H) for p in WORLDS}
        assert actual[w]==opt and all(v<=opt for v in actual.values())
        matrix[w]={"optimal":float(opt),"optimal_first_action":bellman(w,START,H)[1],
            "greedy_weakest":float(greedy(w,START,H)),"best_fixed":float(best_fixed),
            "fixed_maximin":float(values[w][robust]),
            "transferred_policies":{p:float(v) for p,v in actual.items()},
            "regrets":{p:float(opt-v) for p,v in actual.items()}}
    assert any(v>0 for r in matrix.values() for v in r["regrets"].values())
    return {"world_parameters":WORLDS,"start":START,"slots":H,"exact_tree_checks":len(WORLDS)*len(STATES),
            "fixed_schedules_per_world":len(seqs),"robust_fixed_schedule":robust,"matrix":matrix}

if __name__=="__main__":
    print(json.dumps({"scope":"C0 exact/synthetic mathematical controls; no actual human or chess policy effect",
                      "beta":bayes(),"ppe":ppe_examples(),"policy":policies()},indent=2,allow_nan=False))
