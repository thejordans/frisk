//! Turning free-text ingredient lines into structured data (ported from Food's
//! `src/lib/parse.ts`, itself a port of the first Rust app's parse.rs).
//!
//! Handles the ways our recipes are written:
//!   "2.5 dl 4% matlagningsgrädde"          amount first
//!   "Vispgrädde 5 dl"                      amount last
//!   "4 laxfiléer (100-125 gram st)"         note in parentheses
//!   "1 1/2 tsk salt", "½ dl", "3-4 st"     fractions and ranges
//!   "Salt & peppar", "Lite salt"           no amount ("to taste")
//! The original line is always kept by the caller, so nothing is ever lost.

use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Quantity {
    pub min: f64,
    /// Upper end of a range, `None` for a single number.
    pub max: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParsedIngredient {
    pub quantity: Option<Quantity>,
    /// Normalised unit key ("g", "dl", "msk", "burk" …), `None` for plain counts.
    pub unit: Option<String>,
    pub name: String,
    pub note: Option<String>,
}

/// Known units: spellings that may appear -> normalised key.
const UNITS: &[(&[&str], &str)] = &[
    (&["g", "gr", "gram"], "g"),
    (&["kg", "kilo", "kilogram"], "kg"),
    (&["hg", "hekto"], "hg"),
    (&["mg"], "mg"),
    (&["l", "liter", "litre"], "l"),
    (&["dl", "deciliter"], "dl"),
    (&["cl", "centiliter"], "cl"),
    (&["ml", "milliliter"], "ml"),
    (&["msk", "matsked", "matskedar", "tbsp"], "msk"),
    (&["tsk", "tesked", "teskedar", "tsp"], "tsk"),
    (&["krm", "kryddmått"], "krm"),
    (&["stänk", "dash", "dashes"], "stänk"),
    (&["skvätt", "skvättar", "splash", "splashes"], "skvätt"),
    (&["st", "styck", "stycken", "pcs", "pc"], "st"),
    (&["burk", "burkar", "can", "cans", "tin", "tins"], "burk"),
    (&["påse", "påsar", "bag", "bags"], "påse"),
    (
        &["paket", "pkt", "pack", "packs", "packet", "packets"],
        "paket",
    ),
    (&["förp", "förpackning", "förpackningar"], "förp"),
    (&["tärning", "tärningar", "cube", "cubes"], "tärning"),
    (&["knippe", "knippen", "bunch", "bunches"], "knippe"),
    (&["klyfta", "klyftor", "clove", "cloves"], "klyfta"),
    (&["skiva", "skivor", "slice", "slices"], "skiva"),
    (&["kruka", "krukor"], "kruka"),
    (&["planta", "plantor"], "planta"),
    (&["stjälk", "stjälkar", "stalk", "stalks"], "stjälk"),
    (&["klick", "klickar", "dollop", "dollops"], "klick"),
    (&["nypa", "nypor", "pinch", "pinches"], "nypa"),
    (&["näve", "nävar", "handful", "handfuls"], "näve"),
    (&["flaska", "flaskor", "bottle", "bottles"], "flaska"),
    (&["ask", "askar"], "ask"),
    (&["bit", "bitar", "piece", "pieces"], "bit"),
];

/// Every normalised unit key, in table order (g, kg, hg …).
pub fn unit_keys() -> impl Iterator<Item = &'static str> {
    UNITS.iter().map(|(_, key)| *key)
}

/// "Gram." -> Some("g"); unknown words -> None.
pub fn normalise_unit(word: &str) -> Option<&'static str> {
    let w = word.trim_end_matches('.').to_lowercase();
    UNITS
        .iter()
        .find(|(spellings, _)| spellings.contains(&w.as_str()))
        .map(|(_, key)| *key)
}

/// Every way a unit key may be written ("g" -> g, gr, gram).
pub fn unit_spellings(key: &str) -> Vec<String> {
    match UNITS.iter().find(|(_, k)| *k == key) {
        Some((spellings, _)) => spellings.iter().map(|s| s.to_string()).collect(),
        None => vec![key.to_string()],
    }
}

/// A number: 2 | 2.5 | 2,5 | 1/2 | 1 1/2 | ½ | 1½ (ASCII digits only, as in Food).
pub const NUM: &str =
    r"(?:[0-9]+\s+[0-9]+/[0-9]+|[0-9]+/[0-9]+|[0-9]*[½¼¾⅓⅔⅛]|[0-9]+(?:[.,][0-9]+)?)";

static LEADING: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"(?is)^(?:ca\.?\s+|cirka\s+|c:a\s+)?(?<min>{NUM})(?:\s*[-–]\s*(?<max>{NUM}))?\s*(?<rest>.*)$"
    ))
    .unwrap()
});
static TRAILING: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"(?is)^(?<name>.*?[^0-9])\s+(?:ca\.?\s+)?(?<min>{NUM})(?:\s*[-–]\s*(?<max>{NUM}))?\s*(?<unit>[a-zåäö.]+)?$"
    ))
    .unwrap()
});
static PAREN_NOTE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?s)^(?<main>.*?)\s*\((?<note>[^()]*)\)\s*$").unwrap());
static STRICT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[0-9]+(?:\.[0-9]+)?$").unwrap());

fn fraction(c: char) -> Option<f64> {
    Some(match c {
        '½' => 0.5,
        '¼' => 0.25,
        '¾' => 0.75,
        '⅓' => 1.0 / 3.0,
        '⅔' => 2.0 / 3.0,
        '⅛' => 0.125,
        _ => return None,
    })
}

fn strict_number(s: &str) -> Option<f64> {
    if STRICT.is_match(s) {
        s.parse().ok()
    } else {
        None
    }
}

/// Parse a number token like "2,5", "1 1/2", "½", "1½".
pub fn parse_number(input: &str) -> Option<f64> {
    let s = input.trim();
    let last = s.chars().last()?;
    if let Some(f) = fraction(last) {
        let whole = s[..s.len() - last.len_utf8()].trim();
        let w = if whole.is_empty() {
            0.0
        } else {
            strict_number(whole)?
        };
        return Some(w + f);
    }
    if let Some(space) = s.find(' ') {
        let w = strict_number(&s[..space])?;
        let f = parse_number(&s[space + 1..])?;
        return Some(w + f);
    }
    if let Some(slash) = s.find('/') {
        let a = strict_number(&s[..slash])?;
        let b = strict_number(&s[slash + 1..])?;
        return if b == 0.0 { None } else { Some(a / b) };
    }
    strict_number(&s.replacen(',', ".", 1))
}

fn quantity(min: &str, max: Option<&str>) -> Option<Quantity> {
    let lo = parse_number(min)?;
    Some(Quantity {
        min: lo,
        max: max.and_then(parse_number),
    })
}

fn strip_dashes(line: &str) -> &str {
    let mut s = line;
    while let Some(rest) = s.strip_prefix("- ") {
        s = rest;
    }
    s
}

pub fn parse_ingredient(input: &str) -> ParsedIngredient {
    let line = strip_dashes(input.trim()).trim();

    // Trailing "(…)" is a note: "4 laxfiléer (100-125 gram st)"
    let mut main = line;
    let mut note = None;
    if let Some(c) = PAREN_NOTE.captures(line)
        && !c["main"].is_empty()
    {
        main = c.name("main").unwrap().as_str();
        note = Some(c["note"].trim().to_string());
    }

    // Amount first. "10% fetaost" is a fat content, not an amount.
    if let Some(c) = LEADING.captures(main)
        && !c["rest"].starts_with('%')
        && let Some(q) = quantity(&c["min"], c.name("max").map(|m| m.as_str()))
    {
        let rest = c["rest"].trim();
        let (unit, name) = match rest.find(char::is_whitespace) {
            Some(ws) => match normalise_unit(&rest[..ws]) {
                Some(u) => (Some(u), rest[ws..].trim()),
                None => (None, rest),
            },
            // "2 dl" with no name is odd but possible; a lone word is a name
            None => match normalise_unit(rest) {
                Some(u) => (Some(u), ""),
                None => (None, rest),
            },
        };
        if !name.is_empty() {
            return ParsedIngredient {
                quantity: Some(q),
                unit: unit.map(str::to_string),
                name: name.to_string(),
                note,
            };
        }
    }

    // Amount last: "Vispgrädde 5 dl", "Kyckling 600 gram"
    if let Some(c) = TRAILING.captures(main) {
        let unit_word = c.name("unit").map(|m| m.as_str());
        let unit = unit_word.and_then(normalise_unit);
        // Only when the trailing word is a real unit (or there is none), so
        // "Tomater i bitar 2" style text isn't mangled.
        if (unit_word.is_none() || unit.is_some())
            && let Some(q) = quantity(&c["min"], c.name("max").map(|m| m.as_str()))
        {
            return ParsedIngredient {
                quantity: Some(q),
                unit: unit.map(str::to_string),
                name: c["name"].trim().to_string(),
                note,
            };
        }
    }

    ParsedIngredient {
        quantity: None,
        unit: None,
        name: main.trim().to_string(),
        note,
    }
}

/// "3-4 portioner" -> (3, Some("portioner")); "4" -> (4, None); "20 st" -> (20, Some("st")).
pub fn parse_yield(s: &str) -> Option<(f64, Option<String>)> {
    let c = LEADING.captures(s.trim())?;
    let n = parse_number(&c["min"])?;
    let rest = c["rest"].trim();
    Some((n, (!rest.is_empty()).then(|| rest.to_string())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

    type Parsed = (
        Option<(f64, Option<f64>)>,
        Option<String>,
        String,
        Option<String>,
    );

    fn p(line: &str) -> Parsed {
        let r = parse_ingredient(line);
        (r.quantity.map(|q| (q.min, q.max)), r.unit, r.name, r.note)
    }
    fn s(v: &str) -> Option<String> {
        Some(v.to_string())
    }

    #[test]
    fn amount_first() {
        assert_eq!(
            p("5 dl lätt chreme fraiche"),
            (
                Some((5.0, None)),
                s("dl"),
                "lätt chreme fraiche".into(),
                None
            )
        );
        assert_eq!(p("2.5 dl 4% matlagningsgrädde").0, Some((2.5, None)));
        assert_eq!(p("2,5 dl grädde").0, Some((2.5, None)));
        assert_eq!(p("400 gram valfri pastasort").1, s("g"));
        assert_eq!(p("1 msk limejuice").1, s("msk"));
    }

    #[test]
    fn plain_counts_keep_adjectives() {
        assert_eq!(
            p("1 höns/kycklingbuljongstärning"),
            (
                Some((1.0, None)),
                None,
                "höns/kycklingbuljongstärning".into(),
                None
            )
        );
        assert_eq!(
            p("2 röda lökar"),
            (Some((2.0, None)), None, "röda lökar".into(), None)
        );
    }

    #[test]
    fn notes_ranges_and_fractions() {
        assert_eq!(
            p("4 laxfiléer (100-125 gram st)"),
            (
                Some((4.0, None)),
                None,
                "laxfiléer".into(),
                s("100-125 gram st")
            )
        );
        assert_eq!(p("40 gram (ca 2 msk) kakao").0, Some((40.0, None)));
        assert_eq!(p("3-4 st tomater").0, Some((3.0, Some(4.0))));
        assert_eq!(p("1 1/2 tsk salt").0, Some((1.5, None)));
        assert_eq!(p("½ dl socker").0, Some((0.5, None)));
        assert_eq!(p("1½ dl socker").0, Some((1.5, None)));
        assert_eq!(p("ca 3 dl vatten").0, Some((3.0, None)));
    }

    #[test]
    fn amount_last() {
        assert_eq!(
            p("Vispgrädde 5 dl"),
            (Some((5.0, None)), s("dl"), "Vispgrädde".into(), None)
        );
        assert_eq!(p("Kyckling 600 gram").1, s("g"));
        assert_eq!(
            p("Soltorkade tomater 60-120 gram").0,
            Some((60.0, Some(120.0)))
        );
        assert_eq!(p("Tomatpuré 1.5 msk").0, Some((1.5, None)));
    }

    #[test]
    fn no_amount() {
        assert_eq!(
            p("Salt & peppar"),
            (None, None, "Salt & peppar".into(), None)
        );
        assert_eq!(p("Lite salt").2, "Lite salt");
        assert_eq!(
            p("Kryddor (salt och svartpeppar)"),
            (None, None, "Kryddor".into(), s("salt och svartpeppar"))
        );
        assert_eq!(p("Limejuice från 1 lime").0, None);
    }

    #[test]
    fn reads_a_percentage_as_part_of_the_name() {
        assert_eq!(
            p("10% feta-style cheese"),
            (None, None, "10% feta-style cheese".into(), None)
        );
        assert_eq!(
            p("2.5 dl 4% matlagningsgrädde"),
            (
                Some((2.5, None)),
                s("dl"),
                "4% matlagningsgrädde".into(),
                None
            )
        );
    }

    #[test]
    fn parse_yield_reads_the_base_number_and_unit() {
        assert_eq!(parse_yield("3-4 portioner"), Some((3.0, s("portioner"))));
        assert_eq!(parse_yield("4"), Some((4.0, None)));
        assert_eq!(parse_yield("16 kakor"), Some((16.0, s("kakor"))));
    }
}
