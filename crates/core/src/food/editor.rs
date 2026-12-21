//! The recipe editor's text format: ingredients and steps are written one per
//! line and turned into structured rows (and back). Ported from Food's
//! `src/lib/editor.ts` (from the first Rust app's editor.rs); Food's second,
//! English text box is gone (one language per recipe).
//!
//! ```text
//! ## Smörkräm            <- "## " starts a section
//! 250 g smör
//! 1 dl florsocker (sållat)
//! > Tips: …              <- steps only: "> " is a tip, not a numbered step
//! ```
//!
//! Numbered steps ("1. …", "2) …"): when any line starts with a number, the
//! numbers decide where a step starts and the lines after it (up to the next
//! number, tip or heading) belong to that step. Without numbers every line is a step.

use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};

use super::groceries::Grocery;
use super::parse::parse_ingredient;
use crate::Id;

/// One ingredient line of a recipe.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct IngredientRow {
    pub section: Option<String>,
    pub quantity_min: Option<f64>,
    pub quantity_max: Option<f64>,
    pub unit: Option<String>,
    pub name: String,
    pub note: Option<String>,
    /// The line as written.
    pub original: String,
    /// Store section for the shopping list (None = the library's, else guessed).
    pub shop_section: Option<String>,
    /// The library entry it is; its name is the line's name.
    pub grocery_id: Option<Id>,
    /// A new library entry, made from the editor when the recipe is saved.
    pub new_grocery: Option<Grocery>,
    /// The library's plural ("Gula lökar"), read with the line, for showing it.
    pub plural: Option<String>,
    /// Another recipe used as this ingredient ("Potatismos"); the amount is in its yield.
    pub sub_recipe: Option<Id>,
    /// The line (index in this list) this one can replace; it comes right after it.
    pub alternative_of: Option<usize>,
}

/// One step (or tip) of a recipe's method.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct StepRow {
    pub section: Option<String>,
    pub text: String,
    /// False for a tip ("> …").
    pub numbered: bool,
}

fn heading(line: &str) -> Option<&str> {
    let h = line.strip_prefix("##")?.trim();
    (!h.is_empty()).then_some(h)
}

fn lines(text: &str) -> impl Iterator<Item = &str> {
    text.lines().map(str::trim).filter(|l| !l.is_empty())
}

pub fn parse_ingredients(text: &str) -> Vec<IngredientRow> {
    let mut rows = vec![];
    let mut section: Option<String> = None;
    for line in lines(text) {
        if let Some(h) = heading(line) {
            section = Some(h.to_string());
            continue;
        }
        let p = parse_ingredient(line);
        rows.push(IngredientRow {
            section: section.clone(),
            quantity_min: p.quantity.map(|q| q.min),
            quantity_max: p.quantity.and_then(|q| q.max),
            unit: p.unit,
            name: p.name,
            note: p.note,
            original: line.to_string(),
            ..Default::default()
        });
    }
    rows
}

static NUMBERED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[0-9]+[.)]\s*").unwrap());

/// "3. Mix it" / "3) Mix it" -> "Mix it" (people paste numbered lists).
pub fn strip_number(line: &str) -> &str {
    match NUMBERED.find(line) {
        Some(m) => &line[m.end()..],
        None => line,
    }
}

enum StepLine {
    Heading(String),
    Tip(String),
    Step(String),
}

/// Steps text as headings, tips and steps. With numbers, the lines after a
/// numbered line join it (kept on their own lines); without, every line is a step.
fn step_lines(text: &str) -> Vec<StepLine> {
    let all: Vec<&str> = lines(text).collect();
    let numbered = all.iter().any(|l| NUMBERED.is_match(l));
    let mut out = vec![];
    let mut open = false; // the last item is a numbered step that following lines may join
    for line in all {
        if let Some(h) = heading(line) {
            out.push(StepLine::Heading(h.to_string()));
            open = false;
        } else if line.starts_with('>') {
            let tip = line.trim_start_matches('>').trim();
            if !tip.is_empty() {
                out.push(StepLine::Tip(tip.to_string()));
            }
            open = false;
        } else if numbered && !NUMBERED.is_match(line) && open {
            if let Some(StepLine::Step(t)) = out.last_mut() {
                t.push('\n');
                t.push_str(line);
            }
        } else {
            let t = strip_number(line);
            if t.is_empty() {
                continue;
            }
            out.push(StepLine::Step(t.to_string()));
            open = numbered && NUMBERED.is_match(line);
        }
    }
    out
}

pub fn parse_steps(text: &str) -> Vec<StepRow> {
    let mut rows = vec![];
    let mut section = None;
    for l in step_lines(text) {
        match l {
            StepLine::Heading(h) => section = Some(h),
            StepLine::Tip(t) => rows.push(StepRow {
                section: section.clone(),
                text: t,
                numbered: false,
            }),
            StepLine::Step(t) => rows.push(StepRow {
                section: section.clone(),
                text: t,
                numbered: true,
            }),
        }
    }
    rows
}

// ------------------------------------------------------------------ back to text

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct EditorText {
    pub ingredients: String,
    pub steps: String,
}

pub fn to_text(ingredients: &[IngredientRow], steps: &[StepRow]) -> EditorText {
    let mut ing = String::new();
    let mut current: Option<Option<&str>> = None;
    for g in ingredients {
        if current != Some(g.section.as_deref()) {
            if let Some(s) = &g.section {
                ing += &format!("## {s}\n");
            }
            current = Some(g.section.as_deref());
        }
        ing += &g.original;
        ing.push('\n');
    }

    // A step over several lines only survives as text with numbers in front of every step.
    let with_numbers = steps.iter().any(|s| s.text.contains('\n'));
    let mut st = String::new();
    let mut n = 0;
    current = None;
    for s in steps {
        if current != Some(s.section.as_deref()) {
            if let Some(sec) = &s.section {
                st += &format!("## {sec}\n");
            }
            current = Some(s.section.as_deref());
        }
        let prefix = if !s.numbered {
            "> ".to_string()
        } else if with_numbers {
            n += 1;
            format!("{n}. ")
        } else {
            String::new()
        };
        st += &format!("{prefix}{}\n", s.text);
    }
    EditorText {
        ingredients: ing,
        steps: st,
    }
}

// ------------------------------------------------------------------ structured ingredients

/// A number as a cook writes it in Swedish: 2, 2,5, ½, 1½ (what the parser reads back).
pub fn number_text(n: f64) -> String {
    let whole = n.trunc();
    let frac = ((n - whole) * 1000.0).round() / 1000.0;
    let glyph = match frac {
        0.25 => Some("¼"),
        0.5 => Some("½"),
        0.75 => Some("¾"),
        _ => None,
    };
    let w = super::format::js_number(whole);
    match glyph {
        Some(g) if whole == 0.0 => g.to_string(),
        Some(g) => format!("{w}{g}"),
        None => super::format::js_number((n * 1000.0).round() / 1000.0).replace('.', ","),
    }
}

/// The line for a structured ingredient: "2-3 dl mjölk (gärna standard)".
pub fn ingredient_line(
    quantity_min: Option<f64>,
    quantity_max: Option<f64>,
    unit: Option<&str>,
    name: &str,
    note: Option<&str>,
) -> String {
    let mut parts = vec![];
    if let Some(min) = quantity_min {
        parts.push(match quantity_max {
            Some(max) if max > min => format!("{}-{}", number_text(min), number_text(max)),
            _ => number_text(min),
        });
        if let Some(u) = unit.filter(|u| !u.is_empty()) {
            parts.push(u.to_string());
        }
    }
    parts.push(name.trim().to_string());
    if let Some(n) = note.map(str::trim).filter(|n| !n.is_empty()) {
        parts.push(format!("({n})"));
    }
    parts.join(" ")
}

/// A heading of the ingredient list with references to its ingredients.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DraftSection {
    pub name: Option<String>,
    pub refs: Vec<String>,
}

/// A first draft of the method from the ingredients ("Skapa utkast"): each heading
/// as a step heading and each ingredient as a step of its own, as a reference
/// ("{smör}"), in order, to be written into sentences.
pub fn draft_steps(sections: &[DraftSection]) -> String {
    let mut out: Vec<String> = vec![];
    for s in sections {
        if s.refs.is_empty() && s.name.is_none() {
            continue;
        }
        if let Some(name) = &s.name {
            let gap = if out.is_empty() { "" } else { "\n" };
            out.push(format!("{gap}## {name}"));
        }
        out.extend(s.refs.iter().cloned());
    }
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use super::super::parse::{ParsedIngredient, Quantity};
    use super::*;
    use pretty_assertions::assert_eq;

    #[test]
    fn ingredients_with_sections() {
        let rows =
            parse_ingredients("## Smörkräm\n250 g smör\n1 dl florsocker (sållat)\n\nLite salt");
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].section.as_deref(), Some("Smörkräm"));
        assert_eq!(rows[0].quantity_min, Some(250.0));
        assert_eq!(rows[1].name, "florsocker");
        assert_eq!(rows[1].note.as_deref(), Some("sållat"));
        assert_eq!(rows[2].name, "Lite salt");
        assert_eq!(rows[2].section.as_deref(), Some("Smörkräm"));
    }

    #[test]
    fn steps_tips_and_numbers() {
        let rows = parse_steps("## Deg\n1. Blanda allt\n> Tips: kall deg\n2) Grädda");
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].text, "Blanda allt");
        assert!(!rows[1].numbered);
        assert_eq!(rows[2].text, "Grädda");
        assert_eq!(rows[2].section.as_deref(), Some("Deg"));
    }

    #[test]
    fn numbered_steps_can_be_several_lines_long() {
        let rows =
            parse_steps("1. Skala potatisen.\nKoka den mjuk.\n2. Mosa.\n> Tips: smör\nServera");
        assert_eq!(
            rows.iter().map(|r| r.text.as_str()).collect::<Vec<_>>(),
            vec![
                "Skala potatisen.\nKoka den mjuk.",
                "Mosa.",
                "Tips: smör",
                "Servera"
            ]
        );
        assert_eq!(
            rows.iter().map(|r| r.numbered).collect::<Vec<_>>(),
            vec![true, true, false, true]
        );
    }

    #[test]
    fn without_numbers_every_line_is_a_step() {
        assert_eq!(
            parse_steps("Skala\nKoka")
                .iter()
                .map(|r| r.text.as_str())
                .collect::<Vec<_>>(),
            vec!["Skala", "Koka"]
        );
    }

    #[test]
    fn round_trips_steps_over_several_lines() {
        let st = parse_steps("## A\n1. Skala\nKoka\n> Tips\n2. Mosa");
        let t = to_text(&[], &st);
        assert_eq!(t.steps, "## A\n1. Skala\nKoka\n> Tips\n2. Mosa\n");
        assert_eq!(parse_steps(&t.steps), st);
    }

    #[test]
    fn round_trips() {
        let ing = parse_ingredients("## A\n2 dl mjölk\n## B\n1 ägg");
        let st = parse_steps("Blanda\n> Tips");
        let t = to_text(&ing, &st);
        assert_eq!(parse_ingredients(&t.ingredients), ing);
        assert_eq!(parse_steps(&t.steps), st);
    }

    #[test]
    fn writes_numbers_the_way_the_parser_reads_them() {
        assert_eq!(number_text(2.0), "2");
        assert_eq!(number_text(2.5), "2½");
        assert_eq!(number_text(0.25), "¼");
        assert_eq!(number_text(1.2), "1,2");
        assert_eq!(number_text(12.5), "12½");
    }

    #[test]
    fn writes_a_line_that_parses_back_to_the_same_thing() {
        let line = ingredient_line(
            Some(2.0),
            Some(3.0),
            Some("dl"),
            "mjölk",
            Some("gärna standard"),
        );
        assert_eq!(line, "2-3 dl mjölk (gärna standard)");
        assert_eq!(
            parse_ingredient(&line),
            ParsedIngredient {
                quantity: Some(Quantity {
                    min: 2.0,
                    max: Some(3.0)
                }),
                unit: Some("dl".into()),
                name: "mjölk".into(),
                note: Some("gärna standard".into())
            }
        );
        assert_eq!(ingredient_line(None, None, None, "salt", None), "salt");
    }

    #[test]
    fn draft_lists_headings_and_references_in_order() {
        let t = draft_steps(&[
            DraftSection {
                name: None,
                refs: vec!["{mjöl}".into(), "{ägg}".into()],
            },
            DraftSection {
                name: Some("Smörkräm".into()),
                refs: vec!["{smör}".into(), "{florsocker}".into()],
            },
        ]);
        assert_eq!(t, "{mjöl}\n{ägg}\n\n## Smörkräm\n{smör}\n{florsocker}");
        let rows: Vec<_> = parse_steps(&t)
            .into_iter()
            .map(|x| (x.section, x.text))
            .collect();
        assert_eq!(
            rows,
            vec![
                (None, "{mjöl}".into()),
                (None, "{ägg}".into()),
                (Some("Smörkräm".into()), "{smör}".into()),
                (Some("Smörkräm".into()), "{florsocker}".into())
            ]
        );
    }
}
