//! Ingredients referenced from the method text, so the amounts in the steps
//! follow the servings (ported from Food's `src/lib/refs.ts`).
//!
//! ```text
//! "Smält {smör} i en kastrull."   -> "Smält 50 g smör i en kastrull."   (scaled)
//! "Vispa {ägg|äggen} pösigt."      -> "Vispa 3 äggen …" (own words after the amount)
//! "Häll i {mjölk|} och rör."       -> "Häll i 5 dl och rör."             (amount only)
//! "Strö över {salt#2}"             -> the second ingredient called "salt"
//! "Häll i {mjölk*1/2}"             -> half of the milk: "Häll i 2½ dl mjölk"
//! ```
//!
//! A line with alternatives is referenced by its main line; the recipe page shows
//! the one picked there. An old "{grädde+}" reads as "{grädde}". A reference names
//! the ingredient (case doesn't matter), so it survives reordering; the name is
//! written the way the sentence needs it ("Smör" -> "smör" mid-sentence, a capital
//! when it starts one; "BBQ-sås" stays). A reference that matches nothing is shown
//! as its plain text. Food also matched English names; Frisk's content has one
//! name per ingredient.

use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};

use super::format::{Lang, js_number, quantity, unit_label};
use super::parse::{NUM, normalise_unit, parse_number};
use super::shopping::{to_base, unit_family};

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct RefIngredient {
    pub name: String,
    pub quantity_min: Option<f64>,
    pub quantity_max: Option<f64>,
    pub unit: Option<String>,
    /// The library's plural, for 2 or more without a unit ("3 gula lökar").
    pub plural: Option<String>,
    /// The line (index) this one is an alternative of.
    pub alternative_of: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ref {
    /// Index into the ingredient list, `None` when nothing matches.
    pub i: Option<usize>,
    /// Own words after the amount; "" = amount only; `None` = the ingredient's name.
    pub label: Option<String>,
    /// The part of the ingredient meant here (1 = all of it; {mjölk*1/2} = half).
    pub part: f64,
    /// The text inside the braces.
    pub raw: String,
    /// The reference starts a sentence (start of the step, or after . ! ? :).
    pub start: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Segment {
    Text(String),
    Ref(Ref),
}

static REF: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\{([^{}|#*\n]+?)(?:#([0-9]+))?(?:\*([0-9.,/½¼¾⅓⅔]+))?(\+)?(?:\|([^{}\n]*))?\}")
        .unwrap()
});
static SPACES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").unwrap());
static SENTENCE_END: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[.!?:\n]\s*$").unwrap());

fn key(s: &str) -> String {
    SPACES
        .replace_all(&s.trim().to_lowercase(), " ")
        .into_owned()
}

/// Index of the nth (1-based) ingredient with this name.
pub fn find_ingredient(list: &[RefIngredient], name: &str, nth: usize) -> Option<usize> {
    let k = key(name);
    list.iter()
        .enumerate()
        .filter(|(_, g)| key(&g.name) == k)
        .nth(nth.max(1) - 1)
        .map(|(i, _)| i)
}

/// The old "+" (the line and all its alternatives) is dropped from the raw text.
fn strip_plus(raw: &str) -> String {
    let bytes: Vec<char> = raw.chars().collect();
    for (n, c) in bytes.iter().enumerate() {
        if *c == '+' && (n + 1 == bytes.len() || bytes[n + 1] == '|') {
            let mut s: String = bytes[..n].iter().collect();
            s.extend(&bytes[n + 1..]);
            return s;
        }
    }
    raw.to_string()
}

pub fn split_refs(text: &str, list: &[RefIngredient]) -> Vec<Segment> {
    let mut out = vec![];
    let mut last = 0;
    for m in REF.captures_iter(text) {
        let whole = m.get(0).unwrap();
        if whole.start() > last {
            out.push(Segment::Text(text[last..whole.start()].to_string()));
        }
        let nth = m.get(2).map_or(1, |n| n.as_str().parse().unwrap_or(1));
        let part = m
            .get(3)
            .and_then(|p| parse_number(p.as_str()))
            .unwrap_or(1.0);
        let before = &text[..whole.start()];
        let start = before.trim().is_empty() || SENTENCE_END.is_match(before);
        let inner = &whole.as_str()[1..whole.as_str().len() - 1];
        out.push(Segment::Ref(Ref {
            i: find_ingredient(list, &m[1], nth),
            label: m.get(5).map(|l| l.as_str().trim().to_string()),
            part: if part > 0.0 { part } else { 1.0 },
            raw: strip_plus(inner),
            start,
        }));
        last = whole.end();
    }
    if last < text.len() {
        out.push(Segment::Text(text[last..].to_string()));
    }
    out
}

pub fn has_refs(text: &str) -> bool {
    REF.is_match(text)
}

/// What to write in the text to point at ingredient i: its name, plus #n if the name repeats.
pub fn ref_for(list: &[RefIngredient], i: usize) -> String {
    let k = key(&list[i].name);
    let nth = list[..=i].iter().filter(|g| key(&g.name) == k).count();
    let n = if nth > 1 {
        format!("#{nth}")
    } else {
        String::new()
    };
    format!("{{{}{n}}}", list[i].name.trim())
}

/// The text with its references pointing at the same lines (by index) after the lines
/// got other names: "{Gullök*1/2|löken}" -> "{Gul lök*1/2|löken}". Also when the number
/// after a name changes because two lines now share it.
pub fn rename_refs(text: &str, was: &[String], is: &[String]) -> String {
    let list = |names: &[String]| -> Vec<RefIngredient> {
        names
            .iter()
            .map(|n| RefIngredient {
                name: n.clone(),
                ..Default::default()
            })
            .collect()
    };
    let (was, is) = (list(was), list(is));
    split_refs(text, &was)
        .into_iter()
        .map(|s| match s {
            Segment::Text(t) => t,
            Segment::Ref(r) => match r.i {
                Some(i) if i < is.len() && key(&ref_for(&was, i)) != key(&ref_for(&is, i)) => {
                    let to = ref_for(&is, i);
                    let rest = r.raw.find(['*', '|']).map_or("", |at| &r.raw[at..]);
                    format!("{}{rest}}}", &to[..to.len() - 1])
                }
                _ => format!("{{{}}}", r.raw),
            },
        })
        .collect()
}

/// What a reference to line `i` shows, scaled by `factor`.
pub fn ref_shown(list: &[RefIngredient], i: usize, r: &Ref, factor: f64, lang: Lang) -> String {
    ref_text(&list[i], r.label.as_deref(), factor * r.part, lang, r.start)
}

/// The reference as the recipe page shows it when an alternative is picked there:
/// a reference to a line whose alternative is used points at that alternative, by
/// its own name (own words were written for the main line; "only the amount" is
/// kept). `used(i)` gives the line used in place of line i.
pub fn follow_pick(r: &Ref, used: impl Fn(usize) -> usize) -> Ref {
    let Some(i) = r.i else { return r.clone() };
    let j = used(i);
    if j == i {
        return r.clone();
    }
    let label = (r.label.as_deref() == Some("")).then(String::new);
    Ref {
        i: Some(j),
        label,
        ..r.clone()
    }
}

/// English words that keep their capital ("Japanese soy sauce").
static PROPER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:American|Cajun|Caesar|Chinese|Dijon|French|Greek|Indian|Italian|Japanese|Korean|Mexican|Spanish|Swedish|Thai|Turkish|Worcestershire)\b").unwrap()
});

/// An ingredient's name as a sentence needs it: a capital only when it starts the
/// sentence. Only a capital followed by a small letter is changed ("Smör" ->
/// "smör"); "BBQ-sås", "Ö" and words like "Japanese" stay.
pub fn in_sentence(name: &str, start: bool) -> String {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    let rest = chars.as_str();
    if start {
        return first.to_uppercase().chain(rest.chars()).collect();
    }
    let second_lower = rest.chars().next().is_some_and(char::is_lowercase);
    if first.is_uppercase() && second_lower && !PROPER.is_match(name) {
        return first.to_lowercase().chain(rest.chars()).collect();
    }
    name.to_string()
}

/// The words a reference stands for, scaled by `factor`; `start` = it begins a sentence.
pub fn ref_text(
    g: &RefIngredient,
    label: Option<&str>,
    factor: f64,
    lang: Lang,
    start: bool,
) -> String {
    // own words (after |) are shown as written; the ingredient's name follows the sentence
    let named = label.unwrap_or(&g.name);
    let Some(min) = g.quantity_min else {
        return if label.is_some() {
            named.to_string()
        } else {
            in_sentence(named, start)
        };
    };
    let max = g.quantity_max.map(|m| m * factor);
    let amount = quantity(min * factor, max, g.unit.as_deref(), lang);
    let plural = max.unwrap_or(min * factor) > 1.0;
    let many = if plural && g.unit.is_none() && label.is_none() {
        g.plural.as_deref()
    } else {
        None
    };
    let name = if label.is_some() {
        named.to_string()
    } else {
        in_sentence(many.unwrap_or(named), false)
    };
    let unit = g.unit.as_deref().map_or(String::new(), |u| {
        format!(" {}", unit_label(u, lang, plural))
    });
    let name = if name.is_empty() {
        name
    } else {
        format!(" {name}")
    };
    format!("{amount}{unit}{name}")
}

/// The text with every reference written out (for search, previews, sharing).
pub fn render_refs(text: &str, list: &[RefIngredient], factor: f64, lang: Lang) -> String {
    split_refs(text, list)
        .into_iter()
        .map(|s| match s {
            Segment::Text(t) => t,
            Segment::Ref(r) => match r.i {
                None => r.raw,
                Some(i) => ref_shown(list, i, &r, factor, lang),
            },
        })
        .collect()
}

/// "1/2", "1/3", "3/4" … for common parts, else a decimal like 0.4.
fn part_text(p: f64) -> String {
    for d in [2.0, 3.0, 4.0, 5.0, 6.0, 8.0] {
        let n = (p * d).round();
        if n > 0.0 && (n / d - p).abs() < 0.01 {
            return format!("{}/{}", n as i64, d as i64);
        }
    }
    js_number((p * 100.0).round() / 100.0)
}

fn fold(s: &str) -> String {
    key(s)
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .collect()
}

const WORD: &str = r"(?:[\p{L}][\p{L}%/-]*|[0-9]+(?:[.,][0-9]+)?%)"; // "4%" in "2,5 dl 4% matlagningsgrädde"

// an amount, perhaps a unit, then up to four words: "ca 300 gram kallt vatten till"
static AMOUNT: LazyLock<fancy_regex::Regex> = LazyLock::new(|| {
    fancy_regex::Regex::new(&format!(
        r"(?<![\p{{L}}0-9.,/])(?:ca\.?\s+)?({NUM})(?:\s*[-–]\s*({NUM}))?\s*(?:({WORD})\.?\s+)?({WORD}(?:\s+{WORD}){{0,3}})"
    ))
    .unwrap()
});

struct Match {
    i: usize,
    label: Option<String>,
    after: String,
}

/// Turns amounts written out in a step into references to the ingredients they
/// are about: "Stek 600 gram kyckling" with "600 g kyckling" becomes "Stek {kyckling}".
/// - words in between are kept as own words: "300 gram kallt vatten" -> {vatten|kallt vatten};
/// - a shorter or differently spaced name works: "kyckling" for "kycklingbröst",
///   "teriyaki sås" for "teriyakisås", "chili" for "röd chili";
/// - part of an ingredient becomes a part: "3 dl mjölk" of 6 dl -> {mjölk*1/2|mjölk}
///   (units convert). More than the recipe has is left alone.
///
/// Returns the new text and how many amounts were linked.
pub fn auto_link(text: &str, list: &[RefIngredient]) -> (String, usize) {
    let mut count = 0;
    let names: Vec<String> = list.iter().map(|g| g.name.trim().to_string()).collect();
    let linked: String = split_refs(text, &[])
        .into_iter()
        .map(|s| match s {
            // existing references are kept as they are
            Segment::Ref(r) => format!("{{{}}}", r.raw),
            Segment::Text(part) => AMOUNT
                .replace_all(&part, |c: &fancy_regex::Captures| {
                    let whole = c.get(0).unwrap().as_str().to_string();
                    let Some(lo) = parse_number(&c[1]) else {
                        return whole;
                    };
                    let hi = c.get(2).and_then(|m| parse_number(m.as_str()));
                    let unit_word = c.get(3).map(|m| m.as_str());
                    let unit = unit_word.and_then(normalise_unit);
                    let mut words: Vec<&str> = c[4].split_whitespace().collect();
                    if let (Some(w), None) = (unit_word, unit) {
                        words.insert(0, w); // "2 vitlöksklyftor": no unit, the word is a name
                    }
                    // an ingredient with the same name and amount wins over a part of another
                    let mut best: Option<(Match, String)> = None;
                    for m in match_words(&words, &names) {
                        let g = &list[m.i];
                        let Some(gmin) = g.quantity_min else { continue };
                        let u = if unit.is_none() && g.unit.as_deref() == Some("st") {
                            Some("st")
                        } else {
                            unit
                        };
                        if unit_family(u) != unit_family(g.unit.as_deref()) {
                            continue;
                        }
                        let want = to_base(hi.unwrap_or(lo), u);
                        let have = to_base(g.quantity_max.unwrap_or(gmin), g.unit.as_deref());
                        if want > have * 1.0001 {
                            continue;
                        }
                        if want >= have * 0.9999 {
                            if hi.is_none() && g.quantity_max.is_some() {
                                continue;
                            }
                            best = Some((m, String::new()));
                            break;
                        }
                        // a range in the text must be the same range; a part is a single amount
                        if hi.is_none() && best.is_none() {
                            best = Some((m, format!("*{}", part_text(want / have))));
                        }
                    }
                    let Some((m, part)) = best else { return whole };
                    count += 1;
                    let r = ref_for(list, m.i);
                    let label = m.label.map_or(String::new(), |l| format!("|{l}"));
                    let after = if m.after.is_empty() {
                        String::new()
                    } else {
                        format!(" {}", m.after)
                    };
                    format!("{}{part}{label}}}{after}", &r[..r.len() - 1])
                })
                .into_owned(),
        })
        .collect();
    (with_alternatives(&linked, list), count)
}

static ALT_RUN: LazyLock<Regex> = LazyLock::new(|| {
    let plain = r"\{[^{}|*+\n]+\}";
    Regex::new(&format!(r"{plain}(?:(?:,\s*|\s+(?:eller|or)\s+){plain})+")).unwrap()
});
static BRACED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\{([^{}]+)\}").unwrap());

/// "{grädde} eller {kokosmjölk}" where kokosmjölk is grädde's alternative -> "{grädde}":
/// the reference follows the alternative picked, so the "eller …" isn't needed.
fn with_alternatives(text: &str, list: &[RefIngredient]) -> String {
    if !list.iter().any(|g| g.alternative_of.is_some()) {
        return text.to_string();
    }
    ALT_RUN
        .replace_all(text, |c: &regex::Captures| {
            let whole = &c[0];
            let refs: Vec<Ref> = BRACED
                .captures_iter(whole)
                .filter_map(|m| {
                    match split_refs(&format!("{{{}}}", &m[1]), list)
                        .into_iter()
                        .next()
                    {
                        Some(Segment::Ref(r)) => Some(r),
                        _ => None,
                    }
                })
                .collect();
            let (main, rest) = refs.split_first().unwrap();
            let Some(mi) = main.i else {
                return whole.to_string();
            };
            if list[mi].alternative_of.is_some() {
                return whole.to_string();
            }
            let alts: Vec<usize> = (0..list.len())
                .filter(|j| list[*j].alternative_of == Some(mi))
                .collect();
            if rest.len() != alts.len() || rest.iter().zip(&alts).any(|(r, a)| r.i != Some(*a)) {
                return whole.to_string();
            }
            format!("{{{}}}", main.raw)
        })
        .into_owned()
}

/// Which ingredient the words after an amount are about. Up to two words may come
/// first ("kallt", "finhackad") and are kept as own words. Exact names win.
fn match_words(words: &[&str], names: &[String]) -> Vec<Match> {
    let mut out: Vec<Match> = vec![];
    if words.is_empty() {
        return out;
    }
    for loose in [false, true] {
        for skip in 0..=2.min(words.len() - 1) {
            for n in (1..=words.len() - skip).rev() {
                let phrase = words[skip..skip + n].join(" ");
                if phrase.chars().count() < 2 {
                    continue;
                }
                for (i, name) in names.iter().enumerate() {
                    if name.is_empty() || out.iter().any(|o| o.i == i) {
                        continue;
                    }
                    let ok = if !loose {
                        key(name) == key(&phrase) || fold(name) == fold(&phrase)
                    } else {
                        let fp = fold(&phrase);
                        fp.chars().count() >= 4
                            && (fold(name).starts_with(&fp)
                                || key(name).split(' ').next_back() == Some(key(&phrase).as_str()))
                    };
                    if !ok {
                        continue;
                    }
                    let exact = !loose && skip == 0 && key(name) == key(&phrase);
                    // words after the name were only read to look further; they go back after the reference
                    out.push(Match {
                        i,
                        label: (!exact).then(|| words[..skip + n].join(" ")),
                        after: words[skip + n..].join(" "),
                    });
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn references_follow_renamed_lines() {
        let l = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let t = "Hacka {gullök*1/2|löken}, spar {gul lök}. {Salt} och {okänd}.";
        assert_eq!(
            super::rename_refs(
                t,
                &l(&["Gullök", "Gul lök", "Salt"]),
                &l(&["Gul lök", "Gul lök", "Salt"])
            ),
            "Hacka {Gul lök*1/2|löken}, spar {Gul lök#2}. {Salt} och {okänd}."
        );
    }

    use super::*;
    use pretty_assertions::assert_eq;

    fn g(name: &str, q: Option<f64>, unit: Option<&str>) -> RefIngredient {
        RefIngredient {
            name: name.into(),
            quantity_min: q,
            unit: unit.map(Into::into),
            ..Default::default()
        }
    }
    fn list() -> Vec<RefIngredient> {
        vec![
            g("smör", Some(50.0), Some("g")),
            g("mjölk", Some(5.0), Some("dl")),
            g("ägg", Some(3.0), None),
            g("salt", None, None),
            g("brödsirap", Some(43.0), Some("g")),
            g("brödsirap", Some(43.0), Some("g")),
            g("burk majs", Some(1.0), Some("burk")),
        ]
    }
    const SV: Lang = Lang::Sv;
    fn link(text: &str, l: &[RefIngredient]) -> String {
        auto_link(text, l).0
    }

    #[test]
    fn finds_ingredients_by_name_any_case() {
        let l = list();
        assert_eq!(find_ingredient(&l, "Smör", 1), Some(0));
        assert_eq!(find_ingredient(&l, "MJÖLK", 1), Some(1));
        assert_eq!(find_ingredient(&l, "brödsirap", 2), Some(5));
        assert_eq!(find_ingredient(&l, "grädde", 1), None);
    }

    #[test]
    fn splits_text_and_references() {
        assert_eq!(
            split_refs("Smält {smör} och {ägg|äggen}.", &list()),
            vec![
                Segment::Text("Smält ".into()),
                Segment::Ref(Ref {
                    i: Some(0),
                    label: None,
                    part: 1.0,
                    raw: "smör".into(),
                    start: false
                }),
                Segment::Text(" och ".into()),
                Segment::Ref(Ref {
                    i: Some(2),
                    label: Some("äggen".into()),
                    part: 1.0,
                    raw: "ägg|äggen".into(),
                    start: false
                }),
                Segment::Text(".".into()),
            ]
        );
    }

    #[test]
    fn writes_amounts_out_scaled() {
        let l = list();
        assert_eq!(
            render_refs("Smält {smör} i {mjölk}.", &l, 1.0, SV),
            "Smält 50 g smör i 5 dl mjölk."
        );
        assert_eq!(
            render_refs("Smält {smör} i {mjölk}.", &l, 2.0, SV),
            "Smält 100 g smör i 10 dl mjölk."
        );
        assert_eq!(
            render_refs("Melt {smör}.", &l, 0.5, Lang::En),
            "Melt 25 g smör."
        );
        assert_eq!(
            render_refs("Häll i {mjölk|}, sen {salt}.", &l, 1.0, SV),
            "Häll i 5 dl, sen salt."
        );
        assert_eq!(
            render_refs("Vispa {ägg|äggulor}", &l, 1.0, SV),
            "Vispa 3 äggulor"
        );
        assert_eq!(render_refs("Lite {grädde}", &l, 1.0, SV), "Lite grädde");
    }

    #[test]
    fn points_at_the_right_one_when_names_repeat() {
        assert_eq!(ref_for(&list(), 0), "{smör}");
        assert_eq!(ref_for(&list(), 5), "{brödsirap#2}");
    }

    #[test]
    fn links_exact_amounts_with_any_spelling_of_the_unit() {
        assert_eq!(
            auto_link("Smält 50 gram smör och häll i 5 dl mjölk.", &list()),
            ("Smält {smör} och häll i {mjölk}.".to_string(), 2)
        );
        assert_eq!(link("Vispa 3 ägg.", &list()), "Vispa {ägg}.");
    }

    #[test]
    fn links_part_of_an_ingredient_and_leaves_more_than_there_is() {
        assert_eq!(
            auto_link("Ta 25 g smör", &list()),
            ("Ta {smör*1/2}".to_string(), 1)
        );
        assert_eq!(auto_link("Ta 150 g smör", &list()).1, 0);
        let mjol = [g("vetemjöl", Some(1.0), Some("kg"))];
        assert_eq!(link("Häll i 500 gram mjöl", &mjol), "Häll i 500 gram mjöl");
        assert_eq!(
            link("Häll i 500 gram vetemjöl", &mjol),
            "Häll i {vetemjöl*1/2}"
        );
    }

    #[test]
    fn keeps_words_between_amount_and_name() {
        assert_eq!(
            link(
                "Värm 300 gram kallt vatten till 37 grader.",
                &[g("vatten", Some(300.0), Some("g"))]
            ),
            "Värm {vatten|kallt vatten} till 37 grader."
        );
        assert_eq!(
            link(
                "Stek 1 finhackad rödlök tills den är mjuk.",
                &[g("rödlök", Some(1.0), None)]
            ),
            "Stek {rödlök|finhackad rödlök} tills den är mjuk."
        );
        assert_eq!(
            link(
                "med 50 gram hackad sallad, och",
                &[g("sallad", Some(50.0), Some("g"))]
            ),
            "med {sallad|hackad sallad}, och"
        );
    }

    #[test]
    fn accepts_a_shorter_or_differently_spaced_name() {
        assert_eq!(
            link(
                "Skiva upp 600 gram kyckling i filéer",
                &[g("kycklingbröst", Some(600.0), Some("g"))]
            ),
            "Skiva upp {kycklingbröst|kyckling} i filéer"
        );
        assert_eq!(
            link(
                "Häll i 100 ml teriyaki sås",
                &[g("teriyakisås", Some(100.0), Some("ml"))]
            ),
            "Häll i {teriyakisås|teriyaki sås}"
        );
        assert_eq!(
            link("strimla 1 chili.", &[g("röd chili", Some(1.0), None)]),
            "strimla {röd chili|chili}."
        );
    }

    #[test]
    fn reads_a_fat_content_as_part_of_the_name() {
        assert_eq!(
            link(
                "Häll i 2,5 dl 4% matlagningsgrädde och",
                &[g("4% matlagningsgrädde", Some(2.5), Some("dl"))]
            ),
            "Häll i {4% matlagningsgrädde} och"
        );
    }

    #[test]
    fn renders_parts_scaled() {
        assert_eq!(render_refs("{mjölk*1/2}", &list(), 2.0, SV), "5 dl mjölk");
        assert_eq!(
            render_refs("{mjölk*1/2|mjölken}", &list(), 1.0, SV),
            "2½ dl mjölken"
        );
    }

    #[test]
    fn leaves_times_temperatures_sizes_and_references_alone() {
        assert_eq!(
            auto_link("Grädda 10 min i 225 grader, 2 cm stora bitar", &list()).1,
            0
        );
        assert_eq!(link("{smör} och 5 dl mjölk", &list()), "{smör} och {mjölk}");
        assert_eq!(auto_link("Ta 150 dl mjölk", &list()).1, 0);
    }

    #[test]
    fn handles_decimals_fractions_and_st() {
        let l = [
            g("grädde", Some(2.5), Some("dl")),
            g("socker", Some(0.5), Some("dl")),
            g("st ägg", Some(2.0), Some("st")),
        ];
        assert_eq!(
            link("Vispa 2,5 dl grädde med ½ dl socker", &l),
            "Vispa {grädde} med {socker}"
        );
        assert_eq!(link("Vispa 2.5 dl grädde", &l), "Vispa {grädde}");
        let agg = [g("ägg", Some(2.0), Some("st"))];
        assert_eq!(link("Knäck 2 ägg", &agg), "Knäck {ägg}");
        assert_eq!(link("Knäck 2 st ägg", &agg), "Knäck {ägg}");
    }

    #[test]
    fn capital_letters() {
        let l = [
            g("Smör", Some(50.0), Some("g")),
            g("Salt", None, None),
            g("BBQ-sås", Some(1.0), Some("dl")),
        ];
        assert_eq!(
            render_refs("Smält {smör} i en kastrull.", &l, 1.0, SV),
            "Smält 50 g smör i en kastrull."
        );
        assert_eq!(
            render_refs("Smaka av med {salt}.", &l, 1.0, SV),
            "Smaka av med salt."
        );
        assert_eq!(
            render_refs("{salt} efter smak. {salt} igen", &l, 1.0, SV),
            "Salt efter smak. Salt igen"
        );
        assert_eq!(
            render_refs("Pensla med {bbq-sås}.", &l, 1.0, SV),
            "Pensla med 1 dl BBQ-sås."
        );
        assert_eq!(
            render_refs("Vispa {smör|Smöret}.", &l, 1.0, SV),
            "Vispa 50 g Smöret."
        );
    }

    fn yeast() -> Vec<RefIngredient> {
        let alt = |mut x: RefIngredient, of: usize| {
            x.alternative_of = Some(of);
            x
        };
        vec![
            g("Torrjäst", Some(3.5), Some("g")),
            alt(g("Jäst", Some(12.5), Some("g")), 0),
            g("Grädde", Some(3.0), Some("dl")),
            alt(g("Kokosmjölk", Some(1.0), Some("burk")), 2),
            alt(g("Mjölk", Some(3.0), Some("dl")), 2),
        ]
    }

    #[test]
    fn alternatives_in_the_method() {
        let y = yeast();
        assert_eq!(
            render_refs("Blanda i {Torrjäst}.", &y, 1.0, SV),
            "Blanda i 3,5 g torrjäst."
        );
        assert_eq!(
            render_refs("Blanda i {Torrjäst+}.", &y, 2.0, SV),
            "Blanda i 7 g torrjäst."
        );
        assert_eq!(
            render_refs("Häll i {Grädde*1/2+|vispgrädde}.", &y, 1.0, SV),
            "Häll i 1½ dl vispgrädde."
        );
        assert_eq!(ref_for(&y, 0), "{Torrjäst}");
    }

    #[test]
    fn follows_the_alternative_picked() {
        let y = yeast();
        let used = |i: usize| if i == 2 { 3 } else { i };
        let r = |text: &str| match split_refs(text, &y).remove(0) {
            Segment::Ref(r) => r,
            Segment::Text(_) => unreachable!(),
        };
        let a = follow_pick(&r("{Grädde|vispgrädden}"), used);
        assert_eq!((a.i, a.label), (Some(3), None));
        let b = follow_pick(&r("{Grädde|}"), used);
        assert_eq!((b.i, b.label.as_deref()), (Some(3), Some("")));
        assert_eq!(follow_pick(&r("{Torrjäst}"), used).i, Some(0));
        let c = follow_pick(&r("{Grädde}"), used);
        assert_eq!(
            ref_shown(&y, c.i.unwrap(), &c, 1.0, SV),
            "1 burk kokosmjölk"
        );
    }

    #[test]
    fn links_a_eller_b_to_a() {
        let y = yeast();
        assert_eq!(
            link("Blanda i 3,5 g torrjäst eller 12,5 g jäst.", &y),
            "Blanda i {Torrjäst}."
        );
        assert_eq!(
            link(
                "Häll i 3 dl grädde, 1 burk kokosmjölk eller 3 dl mjölk.",
                &y
            ),
            "Häll i {Grädde}."
        );
        assert_eq!(
            link("Häll i 3 dl grädde eller 1 burk kokosmjölk.", &y),
            "Häll i {Grädde} eller {Kokosmjölk}."
        );
    }

    #[test]
    fn proper_words_keep_their_capital() {
        let l = [
            g("Japanese soy sauce", Some(1.0), Some("msk")),
            g("Grekisk yoghurt", Some(80.0), Some("g")),
        ];
        assert_eq!(
            render_refs("Add {Japanese soy sauce}.", &l, 1.0, Lang::En),
            "Add 1 tbsp Japanese soy sauce."
        );
        assert_eq!(
            render_refs("Häll i {Grekisk yoghurt}.", &l, 1.0, SV),
            "Häll i 80 g grekisk yoghurt."
        );
    }
}
