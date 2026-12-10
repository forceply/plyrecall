# Model inventory and independent evaluation plan

Prediction estimates P(recall | observed history, context); scheduling chooses next time/item under time and learning objectives. Neither implies the other. All code rights and dataset/weights rights are separate. No upstream model code imported in this pilot.

| Candidate | Prediction vs policy | Disposition |
|---|---|---|
| Leitner | box transitions and policy, not calibrated probability | later fit common box-based probability mapping on review logs |
| SM-2 | interval policy, ease and repetitions | later fit independent interval/ease probability baseline; original description https://www.supermemo.com/en/archives1990-2015/english/ol/sm2 |
| FSRS-6 / FSRS-7 | DSR prediction and separate interval selection | pin exact equations, code and optimizer versions; public benchmark https://github.com/open-spaced-repetition/srs-benchmark is author-associated and uses restricted review data. No independent score yet |
| Personalized FSRS | learner-specific fit, potential recency weighting | same chronological prefix, shrinkage vs population model, evaluate cold start and selection |
| HLR | exponential probability with learned half-life | Settles & Meeder (2016) https://aclanthology.org/P16-1174/; MIT implementation https://github.com/duolingo/halflife-regression; dataset separate, no exact reproduction |
| Ebisu | Bayesian recall posterior and interval prediction | https://github.com/fasiha/ebisu; verify exact version and license, compare uncertainty and lapses |
| ACT-R | decaying traces, activation and stochastic retrieval/latency | https://pubmed.ncbi.nlm.nih.gov/18590367/; pilot fixed-power trace plus logistic readout only; no complete cognitive architecture or latency mechanism |
| Logistic / exponential / power trace | independent simple probabilistic baselines | implemented in pilot; train-only fit |
| GRU/LSTM | recurrent prediction | later fixed size, same splits and tuning budget; no checkpoint or data rights assumed |
| Hierarchical models | learner/item random effects and sequence/context dependence | later partial pooling with out-of-sample new learner/item checks |
| CHREST | chunks/templates and chess expertise | https://www.chrest.info/software.html; not a demonstrated opening-retention model; coordinate C |
| Time-variant ACT-R / dual timescale | candidate multi-day vs within-session model | Sense et al. https://doi.org/10.1038/s41539-026-00447-1 reports failure of single decay to fit both scales; no independent result |
| Pavlik/Eglington | activation + practice time | https://doi.org/10.1038/s41539-020-00074-4; prioritize randomized conditions and time-cost validation |

Model-family independence means different functional assumptions, not independent human datasets. The pilot fits passive word exposures, so exact review-rating schedulers are not admissible on that outcome. No parameter transfer to chess. Full benchmark requires rights-cleared multi-day histories with repeated successes/failures, training-only personalization, and external intervention datasets.
