use plyrecall_lab::simulation::{Baseline, Config, SyntheticCost, SyntheticLearner, simulate};
use std::io::{self, Write};

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() == 2 && args[1] == "rng-audit" {
        use std::io::BufRead;
        let mut out = io::BufWriter::new(io::stdout().lock());
        for line in io::stdin().lock().lines() {
            let (seed, domain, item, attempt): (u64, u64, u32, u32) = serde_json::from_str(&line?)?;
            writeln!(
                out,
                "{}",
                plyrecall_lab::simulation::draw(seed, domain, item, attempt)
            )?;
        }
        out.flush()?;
        return Ok(());
    }
    if args.len() == 3 && args[1] == "oracle" {
        let instance: plyrecall_lab::oracle::Instance =
            serde_json::from_str(&std::fs::read_to_string(&args[2])?)?;
        println!("{}", serde_json::to_string(&instance.solve(4_000_000)?)?);
        return Ok(());
    }
    if args.len() == 3 && args[1] == "graph-oracle" {
        let scenario: plyrecall_lab::graph::Scenario =
            serde_json::from_str(&std::fs::read_to_string(&args[2])?)?;
        let frontier = scenario.exact_instance()?.solve(4_000_000)?;
        println!("{}", serde_json::to_string(&frontier)?);
        return Ok(());
    }
    if args.len() == 5 && args[1] == "graph-run" {
        use plyrecall_lab::graph::{self, AdjacentTransfer, NoTransfer, SyntheticEnvironment};
        let scenario: graph::Scenario = serde_json::from_str(&std::fs::read_to_string(&args[2])?)?;
        scenario.validate()?;
        let first: u64 = args[3].parse()?;
        let count: u64 = args[4].parse()?;
        if count == 0 || count > 256 {
            return Err("invalid graph experiment extent".into());
        }
        let end = first.checked_add(count).ok_or("seed overflow")?;
        let mut out = io::BufWriter::new(io::stdout().lock());
        for seed in first..end {
            for family in 0..3 {
                for novel in [false, true] {
                    for transfer in [false, true] {
                        let adjacent = AdjacentTransfer(scenario.credits);
                        let t: &dyn graph::Transfer =
                            if transfer { &adjacent } else { &NoTransfer };
                        let r = graph::simulate(
                            &scenario,
                            seed,
                            &mut SyntheticEnvironment(SyntheticLearner::new(
                                scenario.credits,
                                family,
                            )),
                            &mut graph::Baseline(novel),
                            t,
                        )?;
                        serde_json::to_writer(&mut out, &r)?;
                        writeln!(out)?;
                    }
                }
            }
        }
        out.flush()?;
        return Ok(());
    }
    if args.len() == 5 && args[1] == "isolated-policy" {
        use plyrecall_lab::external::{Bridge, ExternalPolicy};
        let config: Config = serde_json::from_str(&std::fs::read_to_string(&args[2])?)?;
        config.validate()?;
        let mut policy = ExternalPolicy::new(
            Bridge::launch_with_initial_timeout(
                &args[3],
                &[&args[4]],
                std::time::Duration::from_secs(30),
            )?,
            "isolated-policy".into(),
        );
        let run = simulate(
            &config,
            42,
            &mut SyntheticLearner::new(config.items, 0),
            &mut policy,
            &SyntheticCost,
        )?;
        let baseline = simulate(
            &config,
            42,
            &mut SyntheticLearner::new(config.items, 0),
            &mut Baseline(true),
            &SyntheticCost,
        )?;
        if run.observations != baseline.observations
            || run.probe_successes != baseline.probe_successes
            || run.study_time != baseline.study_time
            || run.elapsed_time != baseline.elapsed_time
        {
            return Err("isolated policy parity mismatch".into());
        }
        println!("Isolated external policy matched native baseline");
        return Ok(());
    }
    if args.len() == 5 && args[1] == "external-smoke" {
        use plyrecall_lab::external::{Bridge, ExternalLearner, ExternalPolicy};
        let config: Config = serde_json::from_str(&std::fs::read_to_string(&args[2])?)?;
        config.validate()?;
        let mut learner = ExternalLearner::new(
            Bridge::launch(&args[3], &[&args[4], "learner"])?,
            "external-fixture".into(),
            config.items,
        )?;
        let mut policy = ExternalPolicy::new(
            Bridge::launch(&args[3], &[&args[4], "policy"])?,
            "external-fixture-policy".into(),
        );
        let external = simulate(&config, 42, &mut learner, &mut policy, &SyntheticCost)?;
        let native = simulate(
            &config,
            42,
            &mut SyntheticLearner::new(config.items, 0),
            &mut Baseline(true),
            &SyntheticCost,
        )?;
        if external.observations != native.observations
            || external.probe_successes != native.probe_successes
            || external.expected_recall_sum != native.expected_recall_sum
        {
            return Err("external/native fixture mismatch".into());
        }
        println!("External fixture matched native observations and probes");
        return Ok(());
    }
    if args.len() == 3 && args[1] == "bridge-contract" {
        use plyrecall_lab::external::Bridge;
        use serde_json::json;
        use std::time::Duration;
        let script = "import sys,json,time\nfor line in sys.stdin:\n m=json.loads(line)\n if m['operation']=='slow': time.sleep(0.15)\n if m['operation']=='bad': m['request_id']+=1\n print(json.dumps({'schema_version':1,'request_id':m['request_id'],'payload':None}),flush=True)";
        let mut b = Bridge::launch_with_initial_timeout(
            &args[2],
            &["-u", "-c", script],
            Duration::from_millis(1),
        )?;
        if b.request("slow", json!(null)).is_ok()
            || !matches!(b.request("fast", json!(null)), Err(e) if e == "bridge is no longer usable")
        {
            return Err("timeout did not poison bridge".into());
        }
        let mut b = Bridge::launch_with_initial_timeout(
            &args[2],
            &["-u", "-c", script],
            Duration::from_secs(2),
        )?;
        if b.request("slow", json!(null))? != serde_json::Value::Null
            || b.request("fast", json!(null))? != serde_json::Value::Null
            || b.request("bad", json!(null)).is_ok()
            || !matches!(b.request("fast", json!(null)), Err(e) if e == "bridge is no longer usable")
        {
            return Err("bridge response validation mismatch".into());
        }
        println!("Cold timeout, valid exchanges and failure-closed response contract passed");
        return Ok(());
    }
    if args.len() == 5 && args[1] == "neural-interop" {
        use plyrecall_lab::chess_behavior::{
            ChessRequest, ChessResponse, CozyLegalOracle, ExternalChessBehavior, Variant, evaluate,
        };
        use plyrecall_lab::external::Bridge;
        use std::time::{Duration, Instant};
        const REVISION: &str =
            "maia3-5m-ba14208b2992d85502f5fb501934abf6aaaeb355e9f3fdf90e326911f562524f";
        let fixtures: Vec<ChessRequest> =
            serde_json::from_str(&std::fs::read_to_string(&args[2])?)?;
        if fixtures.len() < 6
            || fixtures[0].variant != Variant::Standard
            || fixtures[1].variant != Variant::Standard
            || fixtures[5].variant != Variant::Chess960
        {
            return Err("incorrect neural fixtures".into());
        }
        let cold = Instant::now();
        let mut predictor = ExternalChessBehavior(Bridge::launch_with_initial_timeout(
            &args[3],
            &[&args[4], "maia3"],
            Duration::from_secs(120),
        )?);
        let mut reversed = fixtures[1].clone();
        reversed.legal_moves.reverse();
        let mut missing = fixtures[0].clone();
        missing.mover_rating = None;
        let requests = [
            &fixtures[0],
            &fixtures[1],
            &reversed,
            &fixtures[5],
            &missing,
        ];
        let mut vectors = Vec::new();
        let mut timings = Vec::new();
        let mut unsupported = 0;
        for (i, request) in requests.iter().enumerate() {
            let start = if i == 0 { cold } else { Instant::now() };
            let response = evaluate(&CozyLegalOracle, &mut predictor, request, REVISION, 1e-6)?;
            timings.push(start.elapsed().as_secs_f64());
            match response {
                ChessResponse::Supported { probabilities, .. } if i < 3 => {
                    if !probabilities
                        .iter()
                        .any(|p| (*p - probabilities[0]).abs() > 1e-8)
                    {
                        return Err("unexpected uniform neural distribution".into());
                    }
                    vectors.push(probabilities);
                }
                ChessResponse::Unsupported { .. } if i >= 3 => unsupported += 1,
                _ => return Err("neural support scope mismatch".into()),
            }
        }
        if vectors[1]
            .iter()
            .zip(vectors[2].iter().rev())
            .any(|(a, b)| (a - b).abs() > 1e-10)
        {
            return Err("neural legal-order probability mismatch".into());
        }
        println!(
            "{}",
            serde_json::json!({"status":"passed","scope":"engineering interoperability only","model_revision":REVISION,
            "supported":vectors.len(),"unsupported":unsupported,"permutation_parity":true,
            "cold_first_exchange_seconds":timings[0],"subsequent_exchange_seconds":&timings[1..],
            "cold_timeout_seconds":120,"subsequent_timeout_seconds":5})
        );
        return Ok(());
    }
    if args.len() == 5 && args[1] == "chess-interop" {
        use plyrecall_lab::chess_behavior::{
            ChessRequest, ChessResponse, CozyLegalOracle, ExternalChessBehavior, Variant, evaluate,
        };
        use plyrecall_lab::external::Bridge;
        use std::io::BufRead;
        let mut predictor =
            ExternalChessBehavior(Bridge::launch(&args[3], &[&args[4], "uniform"])?);
        let mut counts = [0u64; 2];
        for line in io::BufReader::new(std::fs::File::open(&args[2])?).lines() {
            let request: ChessRequest = serde_json::from_str(&line?)?;
            let response = evaluate(
                &CozyLegalOracle,
                &mut predictor,
                &request,
                "uniform-legal-v1",
                1e-9,
            )?;
            let ChessResponse::Supported { probabilities, .. } = response else {
                return Err("unexpected unsupported uniform fixture".into());
            };
            let p = 1.0 / request.legal_moves.len() as f64;
            if probabilities.iter().any(|v| (v - p).abs() > 1e-12) {
                return Err("uniform fixture distribution mismatch".into());
            }
            counts[usize::from(request.variant == Variant::Chess960)] += 1;
        }
        if counts.contains(&0) {
            return Err("missing variant coverage".into());
        }
        println!(
            "{}",
            serde_json::json!({"standard":counts[0],"chess960":counts[1],"status":"passed","scope":"synthetic uniform interoperability only"})
        );
        return Ok(());
    }
    if args.len() == 4 && args[1] == "rich-smoke" {
        use plyrecall_lab::external::Bridge;
        use plyrecall_lab::memory_events::{Context, Event, RichLearner};
        use serde_json::json;
        for family in ["half_life_growth", "dual_trace", "null", "reverse"] {
            let replay = || -> Result<_, String> {
                let mut l = RichLearner::reset(
                    Bridge::launch(&args[2], &[&args[3]])?,
                    family,
                    json!({"transfer": 0.1, "interference": 0.2, "fatigue":0.01}),
                )?;
                let mut c = Context {
                    item_id: "A".into(),
                    now_seconds: 0.0,
                    related_items: vec!["B".into()],
                    distractors: 1.0,
                };
                let initial = l.probe(&c)?;
                let mut future = c.clone();
                future.now_seconds = 100.0;
                l.probe(&future)?;
                if l.probe(&c)? != initial {
                    return Err("probe mutated state".into());
                }
                let exposure = l
                    .observe(&c, Event::Exposure, 30.0, 100.0, 8.0)?
                    .ok_or("missing exposure")?;
                c.now_seconds = l.now() + 5.0;
                let retrieval = l
                    .observe(&c, Event::Retrieval { uniform: 0.25 }, 30.0, 100.0, 8.0)?
                    .ok_or("missing retrieval")?;
                c.now_seconds = l.now();
                let final_probe = l.probe(&c)?;
                if l.observe(&c, Event::Exposure, l.spent() + 1.0, 100.0, 8.0)?
                    .is_some()
                    || l.probe(&c)? != final_probe
                {
                    return Err("budget reservation mutated learner".into());
                }
                Ok((l.identity, initial, exposure, retrieval, final_probe))
            };
            if replay()? != replay()? {
                return Err("rich replay mismatch".into());
            }
            println!("rich trusted interoperability passed: {family}");
        }
        return Ok(());
    }
    if args.len() != 5 {
        return Err("usage: plyrecall-lab CONFIG FIRST_SEED COUNT FAMILY".into());
    }
    let c: Config = serde_json::from_str(&std::fs::read_to_string(&args[1])?)?;
    c.validate()?;
    let first: u64 = args[2].parse()?;
    let count: u64 = args[3].parse()?;
    let family: u32 = args[4].parse()?;
    if count == 0 || count > 10_000 || family > 2 {
        return Err("invalid run bounds".into());
    }
    let end = first.checked_add(count).ok_or("seed overflow")?;
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());
    for seed in first..end {
        for rr in [false, true] {
            let r = simulate(
                &c,
                seed,
                &mut SyntheticLearner::new(c.items, family),
                &mut Baseline(rr),
                &SyntheticCost,
            )?;
            serde_json::to_writer(&mut out, &r)?;
            writeln!(out)?;
        }
    }
    out.flush()?;
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
