//! Conversión de texto <-> valores con sufijos.
//!
//! Convención de ENTRADA de eCalc (según el requisito del proyecto):
//!   k -> x1.000        m o M -> x1.000.000
//!   G -> x1e9          u -> x1e-6     n -> x1e-9     p -> x1e-12
//! Para valores menores que 1 en milis (mH, mA...) escribe el decimal (0.01)
//! o usa notación científica (1e-2).
//! Los sufijos de unidad (Ω, ohm, F, H, V, Hz) al final se ignoran.

pub fn parse_value(s: &str) -> Result<f64, String> {
    let s = s.trim().replace(',', ".");
    if s.is_empty() {
        return Err("El valor está vacío".into());
    }
    let mut end = 0usize;
    let mut i = s.len();
    while i > 0 {
        if s.is_char_boundary(i) && s[..i].parse::<f64>().is_ok() {
            end = i;
            break;
        }
        i -= 1;
    }
    if end == 0 {
        return Err(format!("'{s}' no es un número válido"));
    }
    let num: f64 = s[..end].parse().map_err(|_| "Número inválido".to_string())?;
    if !num.is_finite() {
        return Err(format!("'{s}' no es un número válido"));
    }
    let rest = s[end..].trim();
    Ok(num * suffix_multiplier(rest)?)
}

fn suffix_multiplier(rest: &str) -> Result<f64, String> {
    if rest.is_empty() {
        return Ok(1.0);
    }
    let low = rest.to_lowercase();
    if low.starts_with("meg") {
        return Ok(1e6);
    }
    let c = low.chars().next().unwrap();
    Ok(match c {
        'k' => 1e3,
        'm' => 1e6,
        'g' => 1e9,
        'u' | 'µ' | 'μ' => 1e-6,
        'n' => 1e-9,
        'p' => 1e-12,
        'o' | 'ω' | 'f' | 'h' | 'v' | 'a' | 'w' => 1.0,
        _ => return Err(format!("Sufijo '{rest}' no reconocido (usa k, m, u, n, p)")),
    })
}

pub fn trim_num(x: f64, dec: usize) -> String {
    let mut s = format!("{:.*}", dec, x);
    if s.contains('.') {
        while s.ends_with('0') {
            s.pop();
        }
        if s.ends_with('.') {
            s.pop();
        }
    }
    if s == "-0" {
        s = "0".into();
    }
    s
}

const SI: [(f64, &str); 8] = [
    (1e9, "G"),
    (1e6, "M"),
    (1e3, "k"),
    (1.0, ""),
    (1e-3, "m"),
    (1e-6, "µ"),
    (1e-9, "n"),
    (1e-12, "p"),
];

/// Formato de ingeniería SI para mostrar (p.ej. 4700 -> "4.7 kΩ").
pub fn fmt_eng(v: f64, unit: &str) -> String {
    if !v.is_finite() {
        return format!("{v} {unit}");
    }
    if v == 0.0 {
        return format!("0 {unit}");
    }
    let a = v.abs();
    let mut sc = SI[SI.len() - 1];
    for &(s, p) in SI.iter() {
        if a >= s * 0.9999999 {
            sc = (s, p);
            break;
        }
    }
    format!("{} {}{}", trim_num(v / sc.0, 4), sc.1, unit)
}

/// Texto para el cuadro de edición, compatible con `parse_value`.
pub fn fmt_input(v: f64) -> String {
    if v == 0.0 || !v.is_finite() {
        return "0".into();
    }
    let a = v.abs();
    if a >= 1e9 {
        format!("{}G", trim_num(v / 1e9, 6))
    } else if a >= 1e6 {
        format!("{}M", trim_num(v / 1e6, 6))
    } else if a >= 1e3 {
        format!("{}k", trim_num(v / 1e3, 6))
    } else if a >= 1e-3 {
        trim_num(v, 9)
    } else if a >= 1e-6 * 0.9999999 {
        format!("{}u", trim_num(v / 1e-6, 6))
    } else if a >= 1e-9 * 0.9999999 {
        format!("{}n", trim_num(v / 1e-9, 6))
    } else {
        format!("{}p", trim_num(v / 1e-12, 6))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parse_basico() {
        assert_eq!(parse_value("10").unwrap(), 10.0);
        assert_eq!(parse_value("4.7k").unwrap(), 4700.0);
        assert_eq!(parse_value("2m").unwrap(), 2e6);
        assert_eq!(parse_value("2M").unwrap(), 2e6);
        assert_eq!(parse_value("1,5kΩ").unwrap(), 1500.0);
        assert!((parse_value("10u").unwrap() - 1e-5).abs() < 1e-18);
        assert_eq!(parse_value("1e-2").unwrap(), 0.01);
        assert!(parse_value("abc").is_err());
        assert!(parse_value("").is_err());
    }
    #[test]
    fn ida_y_vuelta() {
        for v in [10.0, 4700.0, 2e6, 1e-5, 0.01, 2.2e-9, 3.3e9] {
            let r = parse_value(&fmt_input(v)).unwrap();
            assert!(((r - v) / v).abs() < 1e-9, "{v} -> {r}");
        }
    }
    #[test]
    fn eng() {
        assert_eq!(fmt_eng(4700.0, "Ω"), "4.7 kΩ");
        assert_eq!(fmt_eng(0.01, "H"), "10 mH");
        assert_eq!(fmt_eng(1e-5, "F"), "10 µF");
    }
}
