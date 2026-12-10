# Opening v2 completed evidence — 48567472610

Run commit f96a3f4. All four jobs completed successfully. All four sample digests match 2bb407d3f670455fcb1ec509bf03757617c1cd97104781a3afc379faa058c726, provenance checked equal. 3322 scored decisions (2000 first ten), 200 games. Aggregate JSON and deidentified metric rows retained. No model weight, PGN, identity, or checkpoint committed.

| Cohort | n | Population top1 | Maia-3 top1 | Stockfish top1 |
|---|---:|---:|---:|---:|
| All | 3322 | 26.42% | 52.89% | 27.99% |
| First ten | 2000 | 39.69% | 51.95% | 25.32% |
| Common (>=10 historical observations) | 1227 | 51.27% | 51.83% | 24.65% |
| Rare (1–9) | 449 | 40.40% | 53.23% | 26.50% |
| Unseen | 1646 | 4.09% | 53.58% | 30.87% |
| New prefix known position | 164 | 38.82% | 49.39% | 23.48% |
| Selected ply 21–40 | 724 | 4.52% | 57.18% | 35.06% |

All NLL population 2.6241, Maia-3 1.4392, Stockfish 2.8216. Paired game bootstrap Maia-3 minus population [-1.2451,-1.1268]; common subset [-0.1665,-0.1034]. Common top1 parity does not imply probability calibration parity. First ten interval [-0.7351,-0.5996]. Stockfish selected 100cp on November validation; depth 3 only, not general Stockfish claim. Median measured Maia-3 10.69ms, Stockfish 4.71ms includes board construction. Combined process RSS includes population corpus. All later selected ply positions in test were unseen by small frequency corpus: this is a coverage result, not evidence against large opening books or actual depth of theory. Personal Bayes NLL improves from 1.2150 to 0.9452 on only 17 observed prior player-position encounters; exploratory and insufficient for robust population extrapolation. Rating/time conditioning did not improve this cohort overall. No tuned mixture yet; preregister validation-only fit in a distinct future cohort. No recall inference.

Maia-2 overall top1 42.11%, top5 78.90%, NLL 1.9206, ECE 0.0643; first ten 34.50%, NLL 2.1700, paired difference vs population NLL [-0.0216,0.1546]. Common positions top1 25.51%, NLL 2.5499; unseen 52.25%; selected plies 21–40 55.52%. Median inference 21.53 ms. Maia-2 first-ten results do not justify using the model instead of opening frequencies; original rapid publication excludes these plies from training, but exact blitz checkpoint training exclusion not proven. Otter separate rapid pilot run 48568093149 pending. No final qualification.
