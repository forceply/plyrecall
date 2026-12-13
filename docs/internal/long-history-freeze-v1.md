# Long-history engineering freeze v1
Before measurement: fixed synthetic trace, not a human-learning model or scientific
competition. Same hosted Linux reference and Rust 1.97.1 locked release build.
All four product options at 10k and 100k events; 1M Linux graph-oblivious and
H3 graph diagnostic (the other two share the same respective history adapter).
Fixed 16 legal position responses, repeated sessions, incorrect/assisted responses,
pauses, revisions and explicit scope migration. One transaction per event, no
batching the timed commits. Report actual event extent, raw warm samples (32),
startup/full audit and anchored restore, checkpoint and edit, DB/WAL bytes,
peak RSS, and exact full-replay vs restored decisions/counts. No history deletion.
Linux 100k gates: warm p95 <=50ms, durable answer p95 <=100ms, peak RSS <=256MiB,
checkpoint <=5s, anchored restoration <=5s, full replay <=30s.
1M diagnostic: 600s per case, 512MiB working-set goal, report failures without
relaxation. 10k same gates as 100k. Preserve original 10k-response gates in
existing product benchmark. Compare 100k-response diagnostic with original,
including construction and fixture allocation; no arbitrary mandatory reduction.
Physical power loss is not simulated. Short deterministic event trace, not a
claim about long-term cognition. Hosted hardware recorded by job receipts.
