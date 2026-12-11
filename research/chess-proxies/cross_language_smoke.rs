// Compiled only in a disposable CI checkout of Agent D's frozen revision.
use plyrecall_lab::chess_behavior::{ChessRequest, ChessResponse, CozyLegalOracle, ExternalChessBehavior, evaluate};
use plyrecall_lab::external::Bridge;
fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    let rows: Vec<ChessRequest> = serde_json::from_str(&std::fs::read_to_string(&args[2]).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let mut predictor = ExternalChessBehavior(Bridge::launch("python3", &[&args[1], "uniform"])?);
    for req in &rows {
        let result = evaluate(&CozyLegalOracle, &mut predictor, req, "uniform-legal-v1", 1e-9)?;
        let ChessResponse::Supported { probabilities, .. } = result else { return Err("unexpected unsupported".into()); };
        if probabilities.len() != req.legal_moves.len() || probabilities.iter().any(|p| (p-1.0/req.legal_moves.len() as f64).abs()>1e-12) {
            return Err("uniform probabilities wrong".into());
        }
    }
    let mut invalid=rows[0].clone();
    invalid.legal_moves.pop();
    if evaluate(&CozyLegalOracle,&mut predictor,&invalid,"uniform-legal-v1",1e-9).is_ok() { return Err("accepted incomplete legal set".into()); }
    let mut invalid=rows[1].clone();
    invalid.history.pop();
    if evaluate(&CozyLegalOracle,&mut predictor,&invalid,"uniform-legal-v1",1e-9).is_ok() { return Err("accepted wrong history".into()); }
    println!("cross-language Rust Cozy oracle / Python uniform adapter: {} fixtures passed, two invalid requests rejected",rows.len());
    Ok(())
}
