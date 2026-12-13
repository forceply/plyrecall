# Product engineering performance freeze v1

Before first timed run: immutable workload and targets below. This is not the
v0.1 scientific evaluation. Only synthetic standard-chess lines generated
with GigaChess; no game corpus, private code or human evidence.

- Runners ubuntu-24.04, macos-latest, windows-latest, Rust 1.97.1,
  locked release build, single process per case. Hosted hardware is assigned
  by GitHub; retain runner OS/architecture and runner image receipts.
- Exact 100, 1,000, 10,000 distinct response identities, four scheduler
  configurations. Mixed legal five-response chains, explicit convergent
  move orders, goal memberships and weight/reordering edit. Linux 100,000
  graph-oblivious diagnostic excludes the shared fixture to fit the
  100,000-occurrence bound; failure retained, not acceptance gate.
- 32 sequential warm next-action (including durable prompt) and answer
  commits; precomputed trusted answer oracle outside timed regions.
  One-second synthetic observed cost, two-second steps, no sleep.
  Report raw sorted timings, nearest-rank p50/p95/p99, cold generation,
  creation, checkpoint, anchored and full replay, edit, DB bytes and
  peak process memory including fixture construction. Each case is a fresh
  child; no retries or outlier removal. Unix kernel child max RSS / Windows
  peak working set; not interchangeable resource metrics across OSs.
- Linux 10k all four: p95 next action <=50 ms, answer+durable commit <=100 ms,
  peak memory <=256 MiB. No threshold relaxation after measurement.
  macOS/Windows report same measures, not cross-platform SLA.
- Per-case timeout 180 seconds; 100k diagnostic only. Measurement does not
  establish full long-history scaling, warm line selection, real user time,
  AT usability or psychological efficacy. One short trace per case;
  independent review may require long-history workload extension.
