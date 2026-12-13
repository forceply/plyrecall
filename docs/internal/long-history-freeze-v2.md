# Long-history engineering freeze v2 (candidate after run 49051652271)
V1 evidence is retained unchanged. Numerical 10k/100k Linux gates and original
repertoire-size gates are unchanged. Same 16 legal responses and repeated
44-event sessions, explicit migration, incorrect answers, hints, pauses and
scope change. Exact event extent (one final non-observation boundary if needed).
10k/100k fixture setup is individually durable, just as in v1.
All four 1M diagnostics additionally use validated streaming bulk import in a
single setup transaction, explicitly NOT a million individually durable commits.
The optional engineering-fixtures feature is not enabled in BlindBase. Timed
next-action, answer and custody receipt publication are still ordinary per-event
operations. Report setup mode, exact event count, raw samples, ordinary custody
startup, anchored restore, full original-event recovery, edit, checkpoint,
database/WAL extent, and peak process memory (includes full-oracle allocations).
Freeze v1 thresholds retained: <=50ms p95 next, <=100ms p95 durable answer,
<=256 MiB peak, <=5s checkpoint and anchored restore, <=30s full replay at 10k/100k.
Add <=100ms p95 answer plus owner receipt, <=5s ordinary custody startup at
10k/100k. 1M is diagnostic, 600s per case, <=512 MiB goal, not a release gate.
Separate hosted Linux job per policy to avoid sequential diagnostic blockage.
No scientific comparison or coefficients changed. Full replay oracle compares
the original public scheduler interface, not merely the restored projection.
