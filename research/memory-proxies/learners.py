"""Assumption-only learner prototypes. No calibrated parameter claims."""
from dataclasses import dataclass, field
import math

DAY=86400.
def sigmoid(x): return 1/(1+math.exp(-max(-35.,min(35.,x))))
def logit(p):
    p=min(1-1e-12,max(1e-12,p))
    return math.log(p/(1-p))

@dataclass(frozen=True)
class Params:
    initial_half_life: float=3600.
    retrieval_gain: float=1.8
    failure_gain: float=1.25
    exposure_gain: float=1.15
    spacing_gain: float=.7
    fast_decay: float=1800.
    slow_decay: float=DAY*5
    fatigue: float=0.
    interference: float=0.
    transfer: float=0.
    speed: float=1.
    ability: float=0.
    def __post_init__(self):
        if min(self.initial_half_life,self.fast_decay,self.slow_decay,self.speed)<=0:
            raise ValueError("nonpositive scale")

@dataclass
class Item:
    last: float|None=None
    half_life: float=3600.
    fast: float=0.
    slow: float=0.
    attempts: int=0

@dataclass
class Learner:
    family: str
    params: Params=field(default_factory=Params)
    items: dict=field(default_factory=dict)
    time: float=0.
    study_seconds: float=0.
    session_seconds: float=0.
    def __post_init__(self):
        if self.family not in ("half_life_growth","dual_trace","null","reverse"):
            raise ValueError("unknown model")
    def advance(self,t):
        if not math.isfinite(t) or t<self.time: raise ValueError("time reversal")
        if t-self.time>=3600: self.session_seconds=0.
        self.time=t
    def item(self,key):
        return self.items.get(key,Item(half_life=self.params.initial_half_life))
    def predict(self,key,related=(),distractors=0):
        s=self.item(key); p=self.params
        dt=0. if s.last is None else self.time-s.last
        if self.family=="null": return .5
        if self.family=="reverse": return .1+.8*(1-math.exp(-dt/DAY))
        if s.last is None: base=.05
        elif self.family=="half_life_growth": base=math.exp(-math.log(2)*dt/s.half_life)
        else:
            activation=s.fast*math.exp(-dt/p.fast_decay)+s.slow*math.exp(-dt/p.slow_decay)
            base=sigmoid(activation-3.)
        # Assumed, explicitly not estimated contextual effects.
        relation=sum(self.item(k).attempts>0 for k in related if k!=key)
        return sigmoid(logit(base)+p.ability+p.transfer*relation-p.interference*distractors-p.fatigue*self.session_seconds/60.)
    def review(self,key,kind,related=(),distractors=0,uniform=None):
        if kind not in ("retrieve","expose"): raise ValueError("unknown event")
        if kind=="retrieve" and (uniform is None or not 0<=uniform<1): raise ValueError("paired uniform required")
        s=self.item(key); p=self.params; pr=self.predict(key,related,distractors)
        success=None if kind=="expose" else uniform<pr
        duration=(3. if kind=="expose" else 2.+4.*(1-pr)+(0. if success else 2.))/p.speed
        # Distinct virtual clock and total actual study budget; end-of-review learning.
        start=self.time; self.advance(start+duration); self.study_seconds+=duration; self.session_seconds+=duration
        self._update(key,s,kind,success)
        return {"p_before":pr,"success":success,"duration_seconds":duration}
    def observe_at(self,key,now,recalled):
        """Host has sampled recall and accounted for study cost."""
        if type(recalled) is not bool: raise ValueError("observed recall must be boolean")
        self.advance(now)
        self._update(key,self.item(key),"retrieve",recalled)
    def _update(self,key,s,kind,success):
        p=self.params
        dt=0. if s.last is None else self.time-s.last
        spaced=1-math.exp(-dt/max(s.half_life,1.))
        gain=p.exposure_gain if kind=="expose" else p.retrieval_gain if success else p.failure_gain
        if self.family=="half_life_growth":
            s.half_life=min(DAY*3650,max(1.,s.half_life*gain*(1+p.spacing_gain*spaced)))
        elif self.family=="dual_trace":
            s.fast=s.fast*math.exp(-dt/p.fast_decay)+2.*gain
            s.slow=s.slow*math.exp(-dt/p.slow_decay)+.5*gain*(1+p.spacing_gain*(1-math.exp(-dt/p.fast_decay)))
        s.last=self.time; s.attempts+=1; self.items[key]=s
