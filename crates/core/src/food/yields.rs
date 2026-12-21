//! What a recipe makes: a number (or range) and a unit from a fixed list, so the
//! unit can be shown in either language; other units are kept as free text
//! (ported from Food's `src/lib/yields.ts`).

use std::sync::LazyLock;

use regex::Regex;

use super::format::{Lang, js_number};

/// key -> [sv singular, sv plural, en singular, en plural]
pub const YIELD_UNITS: &[(&str, [&str; 4])] = &[
    ("portion", ["portion", "portioner", "serving", "servings"]),
    ("st", ["st", "st", "piece", "pieces"]), // buns, cookies, pizzas, pieces of a cake …
    ("skiva", ["skiva", "skivor", "slice", "slices"]),
    ("plat", ["plåt", "plåtar", "baking tray", "baking trays"]),
    ("form", ["form", "formar", "tin", "tins"]),
    ("glas", ["glas", "glas", "glass", "glasses"]),
    ("kopp", ["kopp", "koppar", "cup", "cups"]),
    ("burk", ["burk", "burkar", "jar", "jars"]),
    ("l", ["liter", "liter", "litre", "litres"]),
    ("dl", ["dl", "dl", "dl", "dl"]),
];

/// The unit in the given language; free text as written; no unit = servings.
pub fn yield_label(unit: Option<&str>, lang: Lang, plural: bool) -> String {
    let key = unit.unwrap_or("portion");
    match YIELD_UNITS.iter().find(|(k, _)| *k == key) {
        None => key.to_string(),
        Some((_, w)) => w[match lang {
            Lang::Sv => 0,
            Lang::En => 2,
        } + usize::from(plural)]
        .to_string(),
    }
}

/// "4 portioner", "3–4 servings", "16 st".
pub fn yield_text(
    min: Option<f64>,
    max: Option<f64>,
    unit: Option<&str>,
    lang: Lang,
) -> Option<String> {
    let min = min?;
    let num = |n: f64| {
        let s = js_number((n * 10.0).round() / 10.0);
        if lang == Lang::Sv {
            s.replace('.', ",")
        } else {
            s
        }
    };
    let amount = match max {
        Some(max) if max > min => format!("{}–{}", num(min), num(max)),
        _ => num(min),
    };
    Some(format!(
        "{amount} {}",
        yield_label(unit, lang, max.unwrap_or(min) != 1.0)
    ))
}

static AMOUNT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*([0-9]+(?:[.,][0-9]+)?)\s*(?:[-–]\s*([0-9]+(?:[.,][0-9]+)?))?\s*$").unwrap()
});

/// "4", "3-4", "2,5" -> (min, max); `None` when it isn't a number.
pub fn parse_yield_amount(s: &str) -> Option<(f64, Option<f64>)> {
    let c = AMOUNT.captures(s)?;
    let n = |m: &str| m.replace(',', ".").parse::<f64>().ok();
    let min = n(&c[1])?;
    let max = match c.get(2) {
        Some(m) => Some(n(m.as_str())?),
        None => None,
    };
    if min <= 0.0 || max.is_some_and(|m| m < min) {
        return None;
    }
    Some((min, max.filter(|m| *m > min)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_number_or_a_range() {
        assert_eq!(parse_yield_amount("4"), Some((4.0, None)));
        assert_eq!(parse_yield_amount("3-4"), Some((3.0, Some(4.0))));
        assert_eq!(parse_yield_amount(" 2,5 "), Some((2.5, None)));
        assert_eq!(parse_yield_amount("4-4"), Some((4.0, None)));
        assert_eq!(parse_yield_amount("fyra"), None);
        assert_eq!(parse_yield_amount("4-2"), None);
    }

    #[test]
    fn names_the_unit_in_the_language() {
        assert_eq!(
            yield_text(Some(3.0), Some(4.0), Some("portion"), Lang::Sv).unwrap(),
            "3–4 portioner"
        );
        assert_eq!(
            yield_text(Some(1.0), None, Some("portion"), Lang::En).unwrap(),
            "1 serving"
        );
        assert_eq!(
            yield_text(Some(16.0), None, Some("st"), Lang::En).unwrap(),
            "16 pieces"
        );
        assert_eq!(
            yield_text(Some(2.5), None, None, Lang::Sv).unwrap(),
            "2,5 portioner"
        );
        assert_eq!(yield_label(None, Lang::Sv, true), "portioner");
        assert_eq!(
            yield_label(Some("små bakelser"), Lang::En, true),
            "små bakelser"
        );
    }
}
