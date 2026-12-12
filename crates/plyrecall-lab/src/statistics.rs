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
/// Multiclass predictive scores. Not a binary recall score or policy utility.
/// Brier is the sum across classes per observation (range 0..=2);
/// tie-aware top-1 gives 1/k credit if the target belongs to k exact maxima.
/// ECE uses max probability and that fractional top-1 correctness.
#[derive(Debug, PartialEq)]
pub struct MulticlassMetrics {
    pub brier: f64,
    pub log_loss: f64,
    pub top1_fractional: f64,
    pub calibration_error: f64,
    pub count: usize,
}
pub fn multiclass_metrics(
    rows: &[(&[f64], usize)],
    bins: usize,
    mass_tolerance: f64,
) -> Result<MulticlassMetrics, &'static str> {
    if rows.is_empty()
        || bins == 0
        || bins > 1000
        || !mass_tolerance.is_finite()
        || !(0.0..=1e-3).contains(&mass_tolerance)
    {
        return Err("invalid multiclass metrics configuration");
    }
    let mut brier = 0.0;
    let mut loss = 0.0;
    let mut top1 = 0.0;
    let mut calibration = vec![(0.0, 0.0); bins];
    for &(ps, target) in rows {
        if ps.is_empty()
            || target >= ps.len()
            || ps
                .iter()
                .any(|p| !p.is_finite() || !(0.0..=1.0).contains(p))
            || (ps.iter().sum::<f64>() - 1.0).abs() > mass_tolerance
        {
            return Err("invalid multiclass outcome");
        }
        brier += ps
            .iter()
            .enumerate()
            .map(|(i, p)| (p - f64::from(u8::from(i == target))).powi(2))
            .sum::<f64>();
        loss -= ps[target].max(1e-15).ln();
        let confidence = ps.iter().copied().fold(0.0_f64, f64::max);
        let ties = ps.iter().filter(|&&p| p == confidence).count();
        let correct = if ps[target] == confidence {
            1.0 / ties as f64
        } else {
            0.0
        };
        top1 += correct;
        let b = ((confidence * bins as f64) as usize).min(bins - 1);
        calibration[b].0 += confidence;
        calibration[b].1 += correct;
    }
    let n = rows.len() as f64;
    Ok(MulticlassMetrics {
        brier: brier / n,
        log_loss: loss / n,
        top1_fractional: top1 / n,
        calibration_error: calibration.iter().map(|(p, y)| (p - y).abs()).sum::<f64>() / n,
        count: rows.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn multiclass_exact_uniform_and_bad_mass() {
        let m = multiclass_metrics(&[(&[0.5, 0.5], 0), (&[0.5, 0.5], 1)], 10, 1e-9).unwrap();
        assert_eq!(m.brier, 0.5);
        assert_eq!(m.top1_fractional, 0.5);
        assert_eq!(m.calibration_error, 0.0);
        assert!((m.log_loss - std::f64::consts::LN_2).abs() < 1e-12);
        let m = multiclass_metrics(&[(&[1.0, 0.0], 0)], 10, 1e-9).unwrap();
        assert_eq!(m.brier, 0.0);
        assert_eq!(m.log_loss, 0.0);
        assert_eq!(m.top1_fractional, 1.0);
        assert!(multiclass_metrics(&[(&[0.2, 0.2], 0)], 10, 1e-9).is_err());
        assert!(multiclass_metrics(&[(&[1.0, 0.0], 2)], 10, 1e-9).is_err());
        assert!(multiclass_metrics(&[(&[f64::NAN, 0.0], 0)], 10, 1e-9).is_err());
    }
    #[test]
    fn known_values_and_rejection() {
        let m = prediction_metrics(&[(0.5, true), (0.5, false)], 10).unwrap();
        assert_eq!(m.brier, 0.25);
        assert_eq!(m.calibration_error, 0.0);
        assert!((m.log_loss - std::f64::consts::LN_2).abs() < 1e-12);
        assert!(prediction_metrics(&[(f64::NAN, true)], 10).is_err());
    }
}
