//! Herramienta AWG: tabla de calibres de cobre.
pub struct AwgRow {
    pub label: String,
    pub d_mm: f64,
    pub area_mm2: f64,
    pub ohm_per_km: f64,
}

/// n = -3 (0000) ... 40. Fórmula estándar: d = 0.127 mm * 92^((36-n)/39).
pub fn awg_row(n: i32) -> AwgRow {
    let d = 0.127 * 92f64.powf((36.0 - n as f64) / 39.0);
    let area = std::f64::consts::PI / 4.0 * d * d;
    let label = match n {
        -3 => "0000 (4/0)".to_string(),
        -2 => "000 (3/0)".to_string(),
        -1 => "00 (2/0)".to_string(),
        0 => "0 (1/0)".to_string(),
        _ => n.to_string(),
    };
    // Cobre a 20 °C: rho = 1.724e-8 ohm·m  ->  R[ohm/km] = 17.24 / area[mm²]
    AwgRow {
        label,
        d_mm: d,
        area_mm2: area,
        ohm_per_km: 17.24 / area,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn awg_valores_conocidos() {
        let r = awg_row(10);
        assert!((r.d_mm - 2.588).abs() < 0.01);
        assert!((r.ohm_per_km - 3.28).abs() < 0.1);
        assert!((awg_row(0).d_mm - 8.252).abs() < 0.02);
    }
}
