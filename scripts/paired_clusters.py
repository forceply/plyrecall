"""Exploratory paired inference on independent clusters, never on repeated rows."""
import math
import statistics
from collections import defaultdict
from research_lab import paired_interval


def summarize(diffs, alpha, margin):
    if len(diffs) < 2:
        return {"status": "insufficient-independent-clusters", "clusters": len(diffs)}
    ci = paired_interval(diffs, alpha=alpha)
    return {"status": "exploratory", "clusters": len(diffs), "mean_effect": statistics.fmean(diffs),
            "interval": ci, "worst_cluster_effect": min(diffs), "best_cluster_effect": max(diffs),
            "equivalence_margin": margin,
            "interval_inside_margin": None if margin is None else ci[0] > -margin and ci[1] < margin}


def compare(rows, *, subgroups, margin=None, alpha=.05, other_comparisons=1):
    """Each row is an explicitly matched pair of finite outcome values.
    Equal-cluster estimand: mean of cluster-average paired differences, not the
    row-weighted mean. All observed subgroup labels must be declared in advance.
    Intervals use paired percentile cluster bootstrap, exploratory only.
    """
    if (not isinstance(subgroups, (tuple, list)) or len(subgroups) > 64
            or any(not isinstance(s, str) or not s or s == "overall" for s in subgroups)
            or len(set(subgroups)) != len(subgroups)):
        raise ValueError("invalid predeclared subgroups")
    if (not math.isfinite(alpha) or not 0 < alpha < 1
            or type(other_comparisons) is not int or not 1 <= other_comparisons <= 1000
            or margin is not None and (not math.isfinite(margin) or margin <= 0)):
        raise ValueError("invalid inference configuration")
    declared = set(subgroups)
    pools = {"overall": defaultdict(list), **{s: defaultdict(list) for s in subgroups}}
    seen = set()
    for r in rows:
        if not isinstance(r, dict) or set(r) != {"cluster", "unit", "subgroup", "baseline", "candidate"}:
            raise ValueError("invalid paired row schema")
        cluster, unit, group = (r[k] for k in ("cluster", "unit", "subgroup"))
        if any(not isinstance(v, str) or not v for v in (cluster, unit, group)):
            raise ValueError("invalid pair identity")
        if group not in declared or (cluster, unit) in seen:
            raise ValueError("undeclared subgroup or duplicate paired unit")
        seen.add((cluster, unit))
        a, b = r["baseline"], r["candidate"]
        if any(type(v) not in (int, float) or not math.isfinite(v) for v in (a, b)):
            raise ValueError("nonfinite or missing pair outcome")
        d = b - a
        if not math.isfinite(d):
            raise ValueError("nonfinite difference")
        pools["overall"][cluster].append(d)
        pools[group][cluster].append(d)
    if not seen:
        raise ValueError("empty paired cohort")
    adjusted = alpha / ((1 + len(subgroups)) * other_comparisons)
    # Bound the bootstrap at a practical resolution: very small adjusted alpha
    # cannot be estimated meaningfully with this fixed replicate budget.
    if adjusted * 4000 / 2 < 1:
        raise ValueError("multiplicity exceeds exploratory bootstrap resolution")
    report = {}
    for group, clusters in pools.items():
        means = [statistics.fmean(clusters[c]) for c in sorted(clusters)]
        report[group] = summarize(means, adjusted, margin)
        report[group]["paired_rows"] = sum(map(len, clusters.values()))
    return {"estimand": "equal-cluster mean of candidate-minus-baseline paired differences",
            "nominal_alpha": alpha, "bonferroni_alpha": adjusted,
            "multiplicity": (1 + len(subgroups)) * other_comparisons,
            "inference": "exploratory percentile bootstrap; no causal or confirmatory claim", "groups": report}
