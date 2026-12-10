# Phase 8 review — actual trained recurrent memory readouts

Aalto Nioche et al. 2021 CC BY 4.0 dataset, version record 5536917, SHA256 per phase5. Same sample and holdouts as phase5; explicitly post-pilot, not independent confirmation. Code 364e1f1, GitHub-hosted CPU run 48584714987 passed both causal-state and padding tests, complete benchmark and checksums. PyTorch 2.7.1 CPU; fixed seed, 12 epochs, 12 hidden units, single thread, no holdout-directed tuning. Raw GRU/LSTM sequence prediction precedes current feedback; first final only, no final assessment feedback assimilated. Current gap and count are visible before prediction. No IDs, future outcomes or policy tags in model inputs. Prior online histories of heldout users/items are allowed for state initialization but not global fitting. No raw data or weights published, no source vendored. PyTorch package pinned by version but not all transitive dependencies/hash locks; reproduction includes environment caveat.

| Split | GRU LL | LSTM LL | Phase5 fixed recurrent LL | FSRS7 cal LL | Null LL |
|---|---:|---:|---:|---:|---:|
| chronological | .32519 | .32572 | .32673 | .33361 | .37631 |
| first final | .34927 | .34916 | .35354 | .36804 | .39832 |
| learner final | .35376 | .34705 | .35497 | .37210 | .38163 |
| item final | .35799 | .35836 | .36811 | .37982 | .41154 |
| crossed final | .36456 | .36570 | .38082 | .38437 | .37702 |
| Leitner to model | .40484 | .38956 | .40411 | .40097 | .46241 |
| model to Leitner | .30060 | .30356 | .30461 | .32945 | .35391 |

Same heldout row counts (19953/7018/2011/1448/397/4014/3004). Compared to null, both neural families' paired learner cluster intervals exclude zero except crossed holdout (only 397 rows, 15 learners). No paired tests vs phase5 alternative models; point estimate rankings only. Not independent test sample; no multiplicity correction. First final GRU Brier .10594, AUC .76078; LSTM .10587/.76011. GRU 591 parameters, LSTM 783; full-fit wall times 4.44s and 2.28s on this runner, not robust performance benchmark. No embedded Rust implementation, no generative simulator qualification. Exact source architecture not replicated from another published model: original small GRU/LSTM research baselines using released library modules.

C0 engineering tests passed, independent reviewer pending. C1 exploratory recognition prediction only. Full personalized FSRS weight estimation, full ACT-R replication and cross-domain neural validation remain outstanding. Conditional generative learner failure from phase6 remains controlling; predictive neural gains do not overrule it. No merge/archive.