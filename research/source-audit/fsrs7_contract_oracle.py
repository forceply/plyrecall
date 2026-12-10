"""Original oracle of the documented FSRS-7 formulas, synthetic parameters only.

Reference: ts-fsrs docs at 2877a0da6668b6d2f0a1fb08ff8dc418ce936b39.
No upstream implementation, default learned weights or external dependencies.
This checks selected algebraic semantics, not upstream numerical parity.
"""
import json
import math
import random

EPS=1e-5
LOW=0.0001
HIGH=36500.
# Deliberately invented coefficients. Not an FSRS parameter recommendation.
W=(1.,2.,3.,4.,5.,.1,.2,
   1.5,.2,.7,.4,1.,0.,.8,1.2,
   1.5,.2,.7,.5,1.,0.,.8,1.2,
   .5,.5,.8,.8,1.,1.,0.,0.,.5,.3,.3)


def clamp(x,lo,hi):
    return min(hi,max(lo,x))


def state_bounds(state):
    s,f,d=state
    return clamp(s,LOW,HIGH),clamp(f,LOW,HIGH),clamp(d,1.,10.)


def initial_d(w,g):
    return w[4]-math.exp(w[5]*(g-1))+1.


def initial(w,g):
    if len(w)!=34 or g not in (1,2,3,4):
        raise ValueError("requires 34 weights and valid grade")
    s=clamp(w[g-1],LOW,HIGH)
    return state_bounds((s,.8*s,initial_d(w,g)))


def curve(w,state,t):
    s,f,d=state_bounds(state)
    t=max(t,0.)
    df=-clamp(w[23]*f**(w[33]-.3),.01,.95)
    ds=-clamp(w[24],.01,.95)
    cf=math.expm1(min(math.log(w[25])/df,60.))/f
    cs=math.expm1(math.log(w[26])/ds)*math.exp((d-5)*(w[32]-.3))/s
    rf=(1+cf*t)**df
    rs=(1+cs*t)**ds
    af=w[27]*f**(-w[29])
    ass=w[28]*s**w[30]*math.exp((d-5)*(w[31]-.5))
    r=EPS+(1-2*EPS)*(af*rf+ass*rs)/(af+ass)
    slope=(1-2*EPS)*(af*df*cf*(1+cf*t)**(df-1)+ass*ds*cs*(1+cs*t)**(ds-1))/(af+ass)
    return r,rf,rs,slope


def transition(w,state,t,g,override=None):
    if len(w)!=34 or g not in (1,2,3,4):
        raise ValueError("invalid length or grade")
    s,f,d=state_bounds(state)
    r,rf,_,_=curve(w,(s,f,d),t)
    if override is not None:
        if not 0<=override<=1:raise ValueError("invalid override")
        r=override
    def step(x,q,k):
        lapse=min(x,w[k+3]*math.expm1(w[k+4]*math.log1p(x))*math.exp((1-q)*w[k+5]))
        hard=w[k+6] if g==2 else 1.
        easy=w[k+7] if g==4 else 1.
        success=x*(1+math.exp(w[k]-1.5)*(11-d)*x**(-w[k+1])*math.expm1((1-q)*w[k+2])*hard*easy)
        return lapse if g==1 else max(lapse,success)
    ns=step(s,r,7); nf=step(f,rf,15)
    if g==1:nf=min(nf,.8*ns)
    delta=-w[6]*(g-3)*(r+.1 if g==1 else 1.)
    nd=.01*initial_d(w,4)+.99*(d+(10-d)/9*delta)
    return state_bounds(tuple(round(x,8) for x in (ns,nf,nd)))


def inverse(w,state,r):
    """Reference bisection, not the upstream bounded Newton algorithm."""
    if not 0<r<1:raise ValueError("invalid target")
    target=clamp(r,.0001,.9999)
    if target==.9999:return 0.
    if curve(w,state,HIGH)[0]>target:return HIGH
    lo,hi=0.,HIGH
    for _ in range(100):
        mid=(lo+hi)/2
        if curve(w,state,mid)[0]>target:lo=mid
        else:hi=mid
    return (lo+hi)/2


def main():
    assert len(W)==34
    assert initial(W,1)==(1.,.8,5.)
    equal=(2.,2.,5.)
    # Algebraic equal trace case: raw recall at t=S is .8.
    r,rf,rs,der=curve(W,equal,2.)
    assert abs(rf-.8)<1e-12 and abs(rs-.8)<1e-12
    assert abs(r-(EPS+(1-2*EPS)*.8))<1e-12 and der<0
    assert curve(W,equal,-1)==curve(W,equal,0)
    assert abs(curve(W,equal,0)[0]-(1-EPS))<1e-12
    # Simplified lapse coefficients give exact trace outputs, and the fast cap binds.
    lapse=transition(W,(10.,20.,5.),1.,1)
    assert lapse[0]==4. and lapse[1]==3.2
    # Explicit mixed-recall override changes slow trace, not raw fast update.
    x=transition(W,(2.,1.,5.),.25,3,.2)
    y=transition(W,(2.,1.,5.),.25,3,.8)
    assert x[0]>y[0] and x[1]==y[1]
    # The grade-1 difficulty update depends on the mixed recall override.
    assert transition(W,(2.,1.,5.),.25,1,.8)[2]>transition(W,(2.,1.,5.),.25,1,.2)[2]
    assert inverse(W,equal,.99999)==0.
    assert inverse(W,(HIGH,HIGH,5.),.00001)==HIGH
    rng=random.Random(20261217); count=0; max_error=0.; max_derivative_error=0.
    for _ in range(128):
        state=(10**rng.uniform(-3,3),10**rng.uniform(-3,3),rng.uniform(1,10))
        for t in (.0001,.01,1.,10.,100.):
            r,rf,rs,dr=curve(W,state,t)
            assert EPS<r<1-EPS and dr<0
            h=t*1e-5
            fd=(curve(W,state,t+h)[0]-curve(W,state,t-h)[0])/(2*h)
            err=abs(fd-dr)/(1+abs(dr))
            max_derivative_error=max(max_derivative_error,err)
            assert err<1e-6
            for g in (1,2,3,4):
                a,b,d=transition(W,state,t,g)
                assert LOW<=a<=HIGH and LOW<=b<=HIGH and 1<=d<=10
                if g==1:
                    assert a<=state[0]+1e-8 and b<=max(LOW,.8*a)+2e-8
                else:
                    assert a>=state[0]-1e-8 and b>=state[1]-1e-8
                count+=1
        for target in (.99,.95,.9,.8,.5):
            t=inverse(W,state,target)
            if t<HIGH:
                err=abs(curve(W,state,t)[0]-target)
                max_error=max(max_error,err)
                assert err<1e-10
    print(json.dumps({"scope":"documented equations with invented weights; no upstream code/defaults, no full numerical parity",
                      "source_revision":"2877a0da6668b6d2f0a1fb08ff8dc418ce936b39",
                      "synthetic_states":128,"transitions":count,"interval_cases":640,
                      "max_inverse_residual":max_error,"max_scaled_derivative_error":max_derivative_error,
                      "equal_trace_raw_at_stability":.8,"lapse_example":lapse,
                      "mixed_override_slow_changes_fast_unchanged":True},indent=2,allow_nan=False))


if __name__=="__main__":
    main()
