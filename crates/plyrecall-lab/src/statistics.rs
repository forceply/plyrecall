//! Descriptive prediction metrics; inference protocol is separate.
#[derive(Debug, PartialEq)]
pub struct PredictionMetrics {
    pub brier: f64,
    pub log_loss: f64,
    pub calibration_error: f64,
    pub count: usize,
}
pub fn prediction_metrics(
    rows: &[(f64, bool)],
    bins: usize,
) -> Result<PredictionMetrics, &'static str> {
    if rows.is_empty() || bins == 0 || bins > 1000 {
        return Err("invalid sample or bins");
    }
    let mut brier = 0.0;
    let mut loss = 0.0;
    let mut groups = vec![(0usize, 0.0, 0.0); bins];
    for &(p, y) in rows {
        if !p.is_finite() || !(0.0..=1.0).contains(&p) {
            return Err("invalid prediction");
        }
        let y = f64::from(u8::from(y));
        brier += (p - y).powi(2);
        let q = p.clamp(1e-15, 1.0 - 1e-15);
        loss -= y * q.ln() + (1.0 - y) * (1.0 - q).ln();
        let g = &mut groups[((p * bins as f64) as usize).min(bins - 1)];
        g.0 += 1;
        g.1 += p;
        g.2 += y;
    }
    let n = rows.len() as f64;
    let ece = groups.iter().map(|&(_, p, y)| (p - y).abs()).sum::<f64>() / n;
    Ok(PredictionMetrics {
        brier: brier / n,
        log_loss: loss / n,
        calibration_error: ece,
        count: rows.len(),
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn known_values_and_rejection() {
        let m = prediction_metrics(&[(0.5, true), (0.5, false)], 10).unwrap();
        assert_eq!(m.brier, 0.25);
        assert_eq!(m.calibration_error, 0.0);
        assert!((m.log_loss - std::f64::consts::LN_2).abs() < 1e-12);
        assert!(prediction_metrics(&[(f64::NAN, true)], 10).is_err());
    }
}
