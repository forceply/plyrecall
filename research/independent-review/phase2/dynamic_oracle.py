#!/usr/bin/env python3
"""Independent small finite partially observed oracle. No production code imported.

Observable public state (elapsed, active spent, success credits, review counts).
Latent type is fixed within an episode, prior rational. A review yields a binary
observation; type-dependent Bernoulli probability depends on public state.
Terminal score is exact type-dependent weighted credit/retention. This toy
model does not represent human memory or the candidate API.
"""
from dataclasses import dataclass
from fractions import Fraction as Q
from functools import lru_cache
from itertools import product
import json
import random


@dataclass(frozen=True)
class Act:
    credit: int
    need: int = 0
    cost: int = 1
    interruption: int = 0
    deadline: int = 99
    prob: tuple = (Q(1, 2), Q(1, 2))
    repeat_gain: Q = Q(0)
    wait_gain: Q = Q(0)
    cap: int = 2


@dataclass(frozen=True)
class Case:
    name: str
    acts: tuple
    budget: int
    horizon: int
    goals: tuple  # (required bits, type0 value, type1 value)
    prior: Q = Q(1, 2)
    initial: int = 0

    def start(self):
        return (0, 0, self.initial, (0,) * len(self.acts))


def feasible(c, s):
    t, b, credit, n = s
    if t < c.horizon:
        yield -1
    for i, a in enumerate(c.acts):
        if (b + a.cost <= c.budget and t + a.cost + a.interruption <= min(c.horizon, a.deadline)
                and credit & a.need == a.need and n[i] < a.cap):
            yield i


def next_state(c, s, i, outcome):
    t, b, credit, n = s
    if i == -1:
        return t+1, b, credit, n
    a = c.acts[i]
    n = list(n)
    n[i] += 1
    return t+a.cost+a.interruption, b+a.cost, credit | (a.credit if outcome else 0), tuple(n)


def probs(c, s, i):
    a = c.acts[i]
    return tuple(max(Q(0), min(Q(1), p + a.repeat_gain*s[3][i] + a.wait_gain*s[0])) for p in a.prob)


def reward(c, s):
    return tuple(sum((Q(g[1+j]) for g in c.goals if s[2] & g[0] == g[0]), Q(0)) for j in range(2))


def posterior_oracle(c, prior=None):
    """Belief-state DP, exactly normalized posterior after each observation."""
    @lru_cache(None)
    def v(s, p):
        r = reward(c, s)
        best = p*r[0] + (1-p)*r[1]
        for i in feasible(c, s):
            if i == -1:
                cand = v(next_state(c, s, i, 0), p)
            else:
                a, b = probs(c, s, i)
                cand = Q(0)
                for y, a1, b1 in ((1, a, b), (0, 1-a, 1-b)):
                    mass = p*a1+(1-p)*b1
                    if mass:
                        cand += mass*v(next_state(c,s,i,y), p*a1/mass)
            best = max(best, cand)
        return best
    return v(c.start(), c.prior if prior is None else prior)


def tree_oracle(c):
    """Enumerate deterministic contingent policy trees as type-specific alpha
    vectors. Componentwise dominated vectors are safely removable for every
    nonnegative belief. No posterior computation or Bellman expectation used."""
    @lru_cache(None)
    def vectors(s):
        t,b,credit,n = s
        terminal = tuple(sum(Q(g[j+1]) for g in c.goals if (credit | g[0]) == credit) for j in (0,1))
        out = {terminal}
        if t+1 <= c.horizon:
            out.update(vectors((t+1,b,credit,n)))
        for i,a in enumerate(c.acts):
            if b+a.cost > c.budget or t+a.cost+a.interruption > c.horizon or t+a.cost+a.interruption > a.deadline:
                continue
            if a.need | credit != credit or n[i] >= a.cap:
                continue
            counts = n[:i]+(n[i]+1,)+n[i+1:]
            nt,nb = t+a.cost+a.interruption,b+a.cost
            no = vectors((nt,nb,credit,counts))
            yes = vectors((nt,nb,credit|a.credit,counts))
            ps = [min(Q(1), max(Q(0), x+a.repeat_gain*n[i]+a.wait_gain*t)) for x in a.prob]
            for f,g in product(no,yes):
                out.add(tuple((1-ps[j])*f[j]+ps[j]*g[j] for j in (0,1)))
        return tuple(sorted(x for x in out if not any(y!=x and all(yy>=xx for yy,xx in zip(y,x)) for y in out)))
    vec = vectors(c.start())
    return max(c.prior*x+(1-c.prior)*y for x,y in vec)


def cases():
    yield Case("repeat", (Act(1),), 2, 2, ((1,1,1),)), Q(3,4)
    yield Case("wait-improves", (Act(1,prob=(Q(0),Q(0)),wait_gain=Q(1,2)),), 1,3,((1,1,1),)), Q(1)
    yield Case("deadline-inclusive", (Act(1,cost=2,deadline=2,prob=(Q(1),Q(1))),),2,2,((1,1,1),)), Q(1)
    yield Case("interruption-misses-deadline", (Act(1,cost=2,interruption=1,deadline=2,prob=(Q(1),Q(1))),),2,3,((1,1,1),)), Q(0)
    yield Case("interruption-not-active", (Act(1,cost=1,interruption=1,prob=(Q(1),Q(1))),),1,2,((1,1,1),)), Q(1)
    yield Case("prerequisite-complement", (Act(1,prob=(Q(1),Q(1))),Act(2,need=1,prob=(Q(1),Q(1)))),2,2,((3,5,5),)), Q(5)
    yield Case("duplicate-credit", (Act(1,prob=(Q(1),Q(1))),Act(1,prob=(Q(1),Q(1)))),2,2,((1,1,1),)), Q(1)
    yield Case("hidden-type-gap", (Act(1,prob=(Q(1),Q(0))),Act(2,prob=(Q(0),Q(1)))),1,1,((1,1,1),(2,1,1))), Q(1,2)
    yield Case("observation-adaptation", (Act(0,prob=(Q(1),Q(0))),Act(1,prob=(Q(1),Q(0)),cost=2),Act(2,prob=(Q(0),Q(1)),cost=2)),3,3,((1,1,1),(2,1,1))), Q(1)
    yield Case("initial-credit", (Act(2,need=1,prob=(Q(1),Q(1))),),1,1,((3,2,4),),initial=1), Q(3)
    yield Case("null", (Act(0),Act(0)),3,3,((0,2,4),)), Q(3)
    rng=random.Random(2026121201)
    for k in range(80):
        a=tuple(Act(1<<rng.randrange(2),need=rng.choice((0,0,1)),cost=rng.randrange(1,3),
                    interruption=rng.randrange(2),deadline=rng.randrange(1,5),
                    prob=tuple(Q(rng.randrange(5),4) for _ in range(2)),
                    repeat_gain=Q(rng.randrange(-1,2),4),wait_gain=Q(rng.randrange(-1,2),4))
                for _ in range(2))
        c=Case(f"generated-{k}",a,rng.randrange(1,4),rng.randrange(1,5),
               ((1,1,2),(2,2,1),(3,3,3)),Q(rng.randrange(5),4),rng.randrange(2))
        yield c,None


def run():
    rows=[]
    for c, expected in cases():
        x=posterior_oracle(c)
        y=tree_oracle(c)
        upper=c.prior*posterior_oracle(c,Q(1))+(1-c.prior)*posterior_oracle(c,Q(0))
        assert x==y, (c.name,x,y)
        assert x<=upper, (c.name,x,upper)
        if expected is not None:
            assert x==expected,(c.name,x,expected)
        if c.name=="hidden-type-gap":
            assert upper==1 and x==Q(1,2)
        rows.append(dict(name=c.name, posterior=str(x), tree=str(y), privileged_upper_bound=str(upper), hand_expected=str(expected) if expected is not None else None))
    # Complementary set objective is not submodular: marginal benefit of b
    # is zero at empty set, one at a; duplicate path credit is union cardinality.
    f=lambda m:int(m&3==3)
    assert f(2)-f(0)<f(3)-f(1)
    assert len(set((1,2))|set((2,3)))==3
    print(json.dumps(dict(scope="toy rational finite partially observed oracle; not candidate parity",cases=len(rows),hand_cases=11,random_cases=80,results=rows),indent=2))


if __name__=="__main__":
    run()
