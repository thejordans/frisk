//! Showing amounts the way a cook would write them (ported from Food's
//! `src/lib/format.ts` and the unit labels in `i18n.ts`).

use serde::{Deserialize, Serialize};

/// The languages the app can show. Food is Swedish only; Frisk keeps English ready.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    #[default]
    Sv,
    En,
}

#[cfg(not(test))]
static LANG: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
#[cfg(test)]
thread_local!(static LANG: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });

/// The language everything is worded in: a setting of this device, told once by the
/// app. What people wrote (recipes, ingredients) is as they wrote it.
pub fn lang() -> Lang {
    #[cfg(not(test))]
    let en = LANG.load(std::sync::atomic::Ordering::Relaxed);
    #[cfg(test)]
    let en = LANG.get();
    if en { Lang::En } else { Lang::Sv }
}

pub fn set_lang(l: Lang) {
    #[cfg(not(test))]
    LANG.store(l == Lang::En, std::sync::atomic::Ordering::Relaxed);
    #[cfg(test)]
    LANG.set(l == Lang::En);
}

/// One of two wordings, in the language shown.
pub fn say(sv: &'static str, en: &'static str) -> &'static str {
    match lang() {
        Lang::Sv => sv,
        Lang::En => en,
    }
}

const GLYPHS: [(f64, &str); 5] = [
    (0.25, "¼"),
    (1.0 / 3.0, "⅓"),
    (0.5, "½"),
    (2.0 / 3.0, "⅔"),
    (0.75, "¾"),
];

/// A number as JavaScript's `String(n)` writes it: "3", "3.5", "0.1".
pub fn js_number(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e15 {
        format!("{}", v as i64)
    } else {
        format!("{v}")
    }
}

fn decimal(s: String, lang: Lang) -> String {
    match lang {
        Lang::Sv => s.replace('.', ","),
        Lang::En => s,
    }
}

/// 0.5 -> "½", 1.5 -> "1½", 2.4 -> "2,4" (sv) / "2.4" (en); grams rounded
/// (to ½ under 10, whole under 100, to 5 above).
pub fn amount(v: f64, unit: Option<&str>, lang: Lang) -> String {
    if !v.is_finite() || v <= 0.0 {
        return "0".into();
    }
    if matches!(unit, Some("g" | "ml" | "mg")) {
        let r = if v >= 100.0 {
            (v / 5.0).round() * 5.0
        } else if v >= 10.0 {
            v.round()
        } else {
            ((v * 2.0).round() / 2.0).max(0.5)
        };
        return decimal(js_number(r), lang);
    }
    let whole = v.trunc();
    let frac = v - whole;
    if frac < 0.04 {
        return js_number(whole);
    }
    if frac > 0.96 {
        return js_number(whole + 1.0);
    }
    if let Some((_, g)) = GLYPHS.iter().find(|(f, _)| (frac - f).abs() < 0.04) {
        return if whole == 0.0 {
            g.to_string()
        } else {
            format!("{}{g}", js_number(whole))
        };
    }
    decimal(format!("{:.1}", (v * 10.0).round() / 10.0), lang)
}

/// "100–125" for a range, else the amount.
pub fn quantity(min: f64, max: Option<f64>, unit: Option<&str>, lang: Lang) -> String {
    match max {
        Some(max) if max > min => {
            format!("{}–{}", amount(min, unit, lang), amount(max, unit, lang))
        }
        _ => amount(min, unit, lang),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Star {
    Full,
    Half,
    Empty,
}

/// Five stars for an average, rounded to halves; empty when unrated.
pub fn stars_of(avg: Option<f64>) -> Vec<Star> {
    let Some(avg) = avg else { return vec![] };
    let halves = (avg * 2.0).round() as i64;
    (1..=5)
        .map(|i| match halves - (i - 1) * 2 {
            n if n >= 2 => Star::Full,
            1 => Star::Half,
            _ => Star::Empty,
        })
        .collect()
}

/// Servings stepper: cookies (16) step by 4, dinners by 1.
pub fn servings_step(base: f64) -> f64 {
    if base >= 8.0 {
        (base / 4.0).round().max(1.0)
    } else {
        1.0
    }
}

const SV_PLURAL: &[(&str, &str)] = &[
    ("skvätt", "skvättar"),
    ("burk", "burkar"),
    ("påse", "påsar"),
    ("tärning", "tärningar"),
    ("klyfta", "klyftor"),
    ("skiva", "skivor"),
    ("kruka", "krukor"),
    ("stjälk", "stjälkar"),
    ("flaska", "flaskor"),
    ("bit", "bitar"),
];

const EN_UNITS: &[(&str, &str, &str)] = &[
    ("msk", "tbsp", "tbsp"),
    ("stänk", "dash", "dashes"),
    ("skvätt", "splash", "splashes"),
    ("tsk", "tsp", "tsp"),
    ("krm", "pinch", "pinches"),
    ("st", "pc", "pcs"),
    ("burk", "can", "cans"),
    ("påse", "bag", "bags"),
    ("paket", "pack", "packs"),
    ("förp", "pack", "packs"),
    ("tärning", "cube", "cubes"),
    ("knippe", "bunch", "bunches"),
    ("klyfta", "clove", "cloves"),
    ("skiva", "slice", "slices"),
    ("kruka", "pot", "pots"),
    ("planta", "plant", "plants"),
    ("stjälk", "stalk", "stalks"),
    ("klick", "dollop", "dollops"),
    ("nypa", "pinch", "pinches"),
    ("näve", "handful", "handfuls"),
    ("flaska", "bottle", "bottles"),
    ("ask", "box", "boxes"),
    ("bit", "piece", "pieces"),
];

/// A unit as shown to the reader. Swedish keys are the stored form.
pub fn unit_label(unit: &str, lang: Lang, plural: bool) -> String {
    // what a recipe makes, when logged or on a plate
    if unit == "portion" {
        return super::yields::yield_label(Some(unit), lang, plural);
    }
    match lang {
        Lang::Sv => {
            let p = plural
                .then(|| SV_PLURAL.iter().find(|(k, _)| *k == unit))
                .flatten();
            p.map_or(unit, |(_, p)| p).to_string()
        }
        Lang::En => match EN_UNITS.iter().find(|(k, _, _)| *k == unit) {
            Some((_, one, many)) => if plural { many } else { one }.to_string(),
            None => unit.to_string(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amount_formats_like_a_cook() {
        assert_eq!(amount(0.5, Some("dl"), Lang::Sv), "½");
        assert_eq!(amount(1.5, Some("dl"), Lang::Sv), "1½");
        assert_eq!(amount(2.4, Some("dl"), Lang::Sv), "2,4");
        assert_eq!(amount(2.4, Some("dl"), Lang::En), "2.4");
        assert_eq!(amount(3.0, None, Lang::Sv), "3");
        assert_eq!(amount(133.3, Some("g"), Lang::Sv), "135");
        assert_eq!(amount(67.0, Some("g"), Lang::Sv), "67");
        assert_eq!(amount(3.4, Some("g"), Lang::Sv), "3,5");
        assert_eq!(amount(0.333, Some("tsk"), Lang::Sv), "⅓");
        assert_eq!(quantity(100.0, Some(125.0), Some("g"), Lang::Sv), "100–125");
    }

    #[test]
    fn stars_round_to_halves() {
        use Star::*;
        assert_eq!(stars_of(Some(4.5)), vec![Full, Full, Full, Full, Half]);
        assert_eq!(stars_of(Some(3.2)), vec![Full, Full, Full, Empty, Empty]);
        assert_eq!(stars_of(None), vec![]);
    }

    #[test]
    fn labels_units() {
        assert_eq!(unit_label("burk", Lang::Sv, true), "burkar");
        assert_eq!(unit_label("dl", Lang::Sv, true), "dl");
        assert_eq!(unit_label("msk", Lang::En, false), "tbsp");
        assert_eq!(unit_label("klyfta", Lang::En, true), "cloves");
    }
}
