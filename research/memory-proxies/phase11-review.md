# Phase 11 review — hierarchical item heterogeneity and retrieval-slip models

Code 4030258; pre-result correction fc282cb130d93d33cb1bcabd2f678d5f6ed876cb. Superseded run 48681912263 canceled after identifying invalid history counts in padded generated positions; no outcome results used. Corrected run 48681991459 passed four unit tests, both cohorts and artifact checksum. Source rights and hashes per phase5/7, both CC BY 4.0. Two independent study cohorts but both previously inspected: no fresh confirmatory sample. Recognition 7,018 learner-item histories, 38 global fit learners (50,607 rows), 15 holdout learners; cued recall 3,032 learner-block-item histories, 34 fit learners (12,671 rows), 16 holdout learners. Global fits include other learners' entire scored protocol, including final/immediate outcomes; personalization sees only heldout early prefix. No exact long-test timestamps in cued recall, no delayed replay. Phase7 timing and scoring exclusions retained; logged non-scored exposure counts treated as fixed context, not generated. Action timing and item selection depend on observed outcomes. These are conditional replay diagnostics, not on-policy simulations or identification of interventions.

Five candidate model families plus two negative controls. 7-node Gaussian quadrature, latent learner-item random intercept, penalized learner offsets, feedback-dependent versus exposure-only state, optional chance floor and fitted slip ceiling. Fixed penalties, no test tuning. The statistical latent intercept is not identified as psychological difficulty. All candidate fits converged (history baseline already at optimum with zero iterations); no individual effects, weights, raw rows or IDs exported. 100 common-uniform replications per history. Nine targets differ from phase9's eleven: late, final, short/long, policy arms, persistence, recovery, cold. Short means under 1 hour recognition, under 1 minute cued recall. Full nominal paired learner-cluster 95% residual interval must be inside +/-5pp for descriptive pass. Conditional denominators differ by simulated/observed state; no multiplicity adjustment, uncertainty conditional on fit and logged paths.

## Results: recognition

| Model | Personal | Final log loss | Final simulated | Recovery simulated | targets matched |
|---|---|---:|---:|---:|---:|
| History | no | .35412 | .8563 | .6413 | 8/9 |
| History | yes | .35401 | .8783 | .6750 | 8/9 |
| Hierarchical history | no | .34852 | .8707 | .7085 | 8/9 |
| Hierarchical history | yes | .34856 | .8802 | .7251 | 8/9 |
| Hierarchical exposure | no | .35757 | .8682 | .8319 | 7/9 |
| Hierarchical exposure | yes | .35822 | .8791 | .8414 | 6/9 |
| Hierarchical exposure+slip | no | .35750 | .8678 | .8296 | 7/9 |
| Hierarchical exposure+slip | yes | .35821 | .8785 | .8392 | 7/9 |
| Hierarchical history+slip | no | .34868 | .8679 | .6979 | 8/9 |
| Hierarchical history+slip | yes | .34862 | .8788 | .7147 | 8/9 |
| Constant | no | .37895 | .8631 | .8618 | 3/9 |
| Reversed | no | 2.12781 | .3959 | .3813 | 0/9 |

Human final .8757, recovery .7768. Personal hierarchical history improves recovery by 5.01pp relative to matched personal history baseline, still underestimates by 5.17pp (residual CI [-9.43,-1.19]pp). Exposure-only models overestimate recovery, so replacing all feedback-dependent state changes with exposure counts does not resolve mechanism. Personal hierarchical history teacher-forced recovery .7702, generated .7251, indicating generated-state drift remains. All variants fail recovery. Population hierarchical history final LL .34852 vs .35412 (paired delta CI [-.00939,-.00160]); personal variant CI [-.01161,.00112] includes zero. Slip estimates near zero in recognition (~.00009–.00012 upper error probability), conditional on chosen floor/likelihood and model, not proof of absence of retrieval slips. No model beats all targets.

## Results: cued recall

| Model | Personal | Final log loss | Final simulated | Recovery simulated | targets matched |
|---|---|---:|---:|---:|---:|
| History | no | .31909 | .9185 | .8731 | 1/9 |
| History | yes | .31695 | .9096 | .8613 | 3/9 |
| Hierarchical history | no | .32623 | .9255 | .8983 | 1/9 |
| Hierarchical history | yes | .32265 | .9159 | .8863 | 2/9 |
| Hierarchical exposure | no | .35334 | .9126 | .8670 | 2/9 |
| Hierarchical exposure | yes | .35199 | .9085 | .8612 | 3/9 |
| Hierarchical exposure+slip | no | .34693 | .9152 | .8701 | 1/9 |
| Hierarchical exposure+slip | yes | .34588 | .9123 | .8647 | 2/9 |
| Hierarchical history+slip | no | .30564 | .9253 | .8861 | 1/9 |
| Hierarchical history+slip | yes | .30252 | .9203 | .8773 | 1/9 |
| Constant | no | .34361 | .8502 | .8474 | 2/9 |
| Reversed | no | 2.83753 | .2191 | .1793 | 0/9 |

Human immediate .8923 and recovery .8980. Best final LL personal history+slip .30252 vs history baseline .31909 (paired CI [-.03101,-.00353]) but matches only 1/9 trajectory targets; personal history/exposure each match 3/9, no general simulator admission. Population hierarchical history recovery .8983 nearly exact in mean but CI [-4.81,+6.38]pp crosses margin. Fitted slip about 3.04% in history variant, 1.09% exposure variant; model-specific parameters, not independent psychological measurements. No variant matches recovery criterion in either domain. Cued recall includes speaking and typing, not blind-specific. Need independent intervention, task-specific update models, explicit feedback/exposure/cost semantics, new holdout custody. No merge/archive.
