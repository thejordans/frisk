//! How far, in the unit one says it in. Kept in metres, with the unit beside it so that it is
//! shown as it was written.

use crate::food::format::{Lang, js_number, lang, say};

/// (key, metres). A Swedish mil is ten kilometres.
const UNITS: [(&str, f64); 4] = [
    ("m", 1.0),
    ("km", 1000.0),
    ("mil", 10_000.0),
    ("mi", 1609.344),
];

fn metres(unit: &str) -> Option<f64> {
    UNITS.iter().find(|u| u.0 == unit).map(|u| u.1)
}

fn name(unit: &str) -> &'static str {
    match unit {
        "m" => "m",
        "mil" => "mil",
        "mi" => say("eng. mil", "miles"),
        _ => "km",
    }
}

/// The units to choose from; the Swedish mil only in Swedish.
pub fn units() -> Vec<(&'static str, &'static str)> {
    UNITS
        .iter()
        .filter(|u| u.0 != "mil" || lang() == Lang::Sv)
        .map(|u| (u.0, name(u.0)))
        .collect()
}

pub fn is_unit(unit: &str) -> bool {
    metres(unit).is_some()
}

pub fn to_metres(v: f64, unit: &str) -> Option<f64> {
    Some((v * metres(unit)? * 10.0).round() / 10.0)
}

/// In a unit, with at most two decimals.
pub fn in_unit(meters: f64, unit: &str) -> f64 {
    (meters / metres(unit).unwrap_or(1000.0) * 100.0).round() / 100.0
}

/// "5 km", "800 m", "3 eng. mil". Without a unit: metres when it is short.
pub fn text(meters: f64, unit: Option<&str>) -> String {
    let unit = unit
        .filter(|u| is_unit(u))
        .unwrap_or(if meters < 1000.0 { "m" } else { "km" });
    let n = js_number(in_unit(meters, unit));
    let n = match lang() {
        Lang::Sv => n.replace('.', ","),
        Lang::En => n,
    };
    format!("{n} {}", name(unit))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_it_was_said() {
        assert_eq!(text(5000.0, None), "5 km");
        assert_eq!(text(800.0, None), "800 m");
        for (v, unit, said) in [
            (3.0, "mi", "3 eng. mil"),
            (2.5, "mil", "2,5 mil"),
            (400.0, "m", "400 m"),
            (0.75, "km", "0,75 km"),
        ] {
            assert_eq!(text(to_metres(v, unit).unwrap(), Some(unit)), said);
        }
        assert_eq!(to_metres(1.0, "ly"), None);
    }
}
