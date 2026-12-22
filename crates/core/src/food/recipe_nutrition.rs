//! A recipe's nutrition: each line's amount in grams times its library entry's
//! values per 100 g, summed and divided by the servings. Recipes used as
//! ingredients count per one of their own servings, levels down. Ported from
//! Food's `src/lib/recipeNutrition.ts` (Food's ARCHITECTURE, "Recipe nutrition").

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use super::nutrients::{
    Nutrition, NutritionEntry, NutritionSource, add_into, grams_of, resolve, scaled, val,
};
use super::sv;
use crate::Id;

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct NLine {
    pub position: i64,
    pub quantity_min: Option<f64>,
    pub quantity_max: Option<f64>,
    pub unit: Option<String>,
    pub grocery_id: Option<Id>,
    pub sub_recipe_id: Option<Id>,
    /// Position of the line this one can replace.
    pub alternative_of: Option<i64>,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct NRecipe {
    pub id: Id,
    /// Base servings ("3" of "3–4"); None = per whole recipe.
    pub servings: Option<f64>,
    pub lines: Vec<NLine>,
}

/// A library entry as nutrition needs it.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct NGrocery {
    #[serde(flatten)]
    pub entry: NutritionEntry,
    pub name: String,
    /// A kind of its parent.
    pub is_kind: bool,
    /// What kind of food, and a plant's colour (balance).
    pub food_group: Option<String>,
    pub color: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct NData {
    pub recipes: HashMap<Id, NRecipe>,
    pub groceries: HashMap<Id, NGrocery>,
}

impl NData {
    pub fn entry(&self, id: &str) -> Option<&NutritionEntry> {
        self.groceries.get(id).map(|g| &g.entry)
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Picks {
    /// A person's usual kind of an entry (Mjölk -> Lättmjölk), every recipe, levels down too.
    pub usual: HashMap<Id, Id>,
    /// This recipe only: the kind picked for the line at a position.
    pub kind_at: HashMap<i64, Id>,
    /// This recipe only: which of a line's alternatives was used (main position -> chosen).
    pub alt_at: HashMap<i64, i64>,
    /// One log entry only: what a line was made with instead, per main line
    /// position: an ingredient and its grams for the whole recipe. 0 g = left out.
    pub line_at: HashMap<i64, LineOverride>,
    /// One log entry only: ingredients added to the recipe, grams for the whole recipe.
    pub extra: Vec<LineOverride>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LineOverride {
    /// None only with 0 g: a line that isn't a library entry left out.
    pub grocery_id: Option<Id>,
    pub grams: f64,
    /// The unit it was typed in, to show it in again; the grams are what counts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
}

/// Position given to added ingredients (extra[i]) in the results, after every real line.
pub const EXTRA_AT: i64 = 10_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LineStatus {
    /// Amount × values.
    Counted,
    /// Counts as nothing (spices, water).
    Zero,
    /// Not a library entry.
    Text,
    /// "salt efter smak".
    NoAmount,
    /// The library lacks values.
    NoValues,
    /// The library lacks a weight for the unit.
    NoWeight,
    /// Another recipe.
    Sub,
    /// Left out of this log entry.
    Removed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LineResult {
    /// Position of the main line (alternatives are counted in its place).
    pub position: i64,
    /// Position of the line actually counted (an alternative when one was picked).
    pub used: i64,
    /// The library entry counted (a kind of the line's entry when one was picked).
    pub grocery_id: Option<Id>,
    pub status: LineStatus,
    pub grams: Option<f64>,
    /// A recipe used here that has lines it couldn't count.
    pub partial: bool,
    pub kcal: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct RecipeResult {
    /// The whole recipe.
    pub total: Nutrition,
    /// Per serving; the whole recipe when it has no servings.
    pub per_serving: Nutrition,
    pub lines: Vec<LineResult>,
    /// Lines that count (counted, zero, sub) of the lines that have something to count.
    pub counted: usize,
    pub of: usize,
}

/// The middle of a range ("100–125 g" counts as 112.5 g).
fn mid(l: &NLine) -> Option<f64> {
    let min = l.quantity_min?;
    Some(l.quantity_max.map_or(min, |max| (min + max) / 2.0))
}

/// Is `a` the entry `b` itself or anywhere under it in the tree?
pub fn is_under(groceries: &HashMap<Id, NGrocery>, a: &str, b: &str) -> bool {
    let mut seen = HashSet::new();
    let mut at = groceries.get(a);
    while let Some(g) = at {
        if g.entry.id == b {
            return true;
        }
        if !seen.insert(&g.entry.id) {
            return false;
        }
        at = g.entry.parent_id.as_ref().and_then(|p| groceries.get(p));
    }
    false
}

/// Is `kind` the entry itself or a kind of it (each step up marked `is_kind`)?
pub fn is_kind_of(groceries: &HashMap<Id, NGrocery>, kind: &str, of: &str) -> bool {
    let mut seen = HashSet::new();
    let mut at = groceries.get(kind);
    while let Some(g) = at {
        if g.entry.id == of {
            return true;
        }
        if !seen.insert(&g.entry.id) || !g.is_kind {
            return false;
        }
        at = g.entry.parent_id.as_ref().and_then(|p| groceries.get(p));
    }
    false
}

/// The kinds of an entry, nearest first and by name (Mjölk: Lättmjölk, Mellanmjölk …).
pub fn kinds_of<'a>(groceries: &'a HashMap<Id, NGrocery>, id: &str) -> Vec<&'a NGrocery> {
    fn walk<'a>(
        all: &'a HashMap<Id, NGrocery>,
        p: &str,
        depth: usize,
        out: &mut Vec<&'a NGrocery>,
    ) {
        if depth > 8 {
            return;
        }
        let mut kids: Vec<&NGrocery> = all
            .values()
            .filter(|x| x.entry.parent_id.as_deref() == Some(p) && x.is_kind)
            .collect();
        kids.sort_by(|a, b| sv::cmp(&a.name, &b.name));
        for g in kids {
            out.push(g);
            walk(all, &g.entry.id, depth + 1, out);
        }
    }
    let mut out = vec![];
    walk(groceries, id, 0, &mut out);
    out
}

/// The entry a line counts as: a kind picked here, else the person's usual kind, else its own.
pub fn counted_as(
    data: &NData,
    grocery: &str,
    picked: Option<&str>,
    usual: &HashMap<Id, Id>,
) -> Id {
    if let Some(p) = picked.filter(|p| is_kind_of(&data.groceries, p, grocery)) {
        return p.to_string();
    }
    if let Some(u) = usual
        .get(grocery)
        .filter(|u| is_kind_of(&data.groceries, u, grocery))
    {
        return u.clone();
    }
    grocery.to_string()
}

fn result(
    position: i64,
    used: i64,
    grocery_id: Option<Id>,
    status: LineStatus,
    grams: Option<f64>,
    kcal: Option<f64>,
) -> LineResult {
    LineResult {
        position,
        used,
        grocery_id,
        status,
        grams,
        partial: false,
        kcal,
    }
}

/// A line changed in the log sheet: an ingredient and its grams (0 = left out), added to `total`.
fn count_grams(
    data: &NData,
    o: &LineOverride,
    total: &mut Nutrition,
    position: i64,
    used: i64,
) -> LineResult {
    let Some(gid) = o.grocery_id.clone().filter(|_| o.grams > 0.0) else {
        return result(
            position,
            used,
            o.grocery_id.clone(),
            LineStatus::Removed,
            Some(0.0),
            Some(0.0),
        );
    };
    let res = resolve(&gid, |i| data.entry(i));
    match (res.source, res.nutrition) {
        (Some(NutritionSource::Zero), _) => result(
            position,
            used,
            Some(gid),
            LineStatus::Zero,
            Some(o.grams),
            Some(0.0),
        ),
        (Some(_), Some(per100)) => {
            let n = scaled(&per100, o.grams);
            add_into(total, &n);
            result(
                position,
                used,
                Some(gid),
                LineStatus::Counted,
                Some(o.grams),
                Some(val(&n, "kcal")),
            )
        }
        _ => result(
            position,
            used,
            Some(gid),
            LineStatus::NoValues,
            Some(o.grams),
            None,
        ),
    }
}

pub fn recipe_nutrition(data: &NData, id: &str, picks: &Picks) -> RecipeResult {
    count(data, id, picks, 0)
}

fn count(data: &NData, id: &str, picks: &Picks, depth: usize) -> RecipeResult {
    let Some(r) = data.recipes.get(id) else {
        return RecipeResult::default();
    };
    let mut total = Nutrition::new();
    let mut lines = vec![];
    let at: HashMap<i64, &NLine> = r.lines.iter().map(|l| (l.position, l)).collect();
    for main in &r.lines {
        if main.alternative_of.is_some_and(|a| at.contains_key(&a)) {
            continue;
        }
        let want = picks
            .alt_at
            .get(&main.position)
            .copied()
            .unwrap_or(main.position);
        let l = match at.get(&want) {
            Some(c) if c.position == main.position || c.alternative_of == Some(main.position) => c,
            _ => main,
        };
        let (position, used) = (main.position, l.position);
        if let Some(o) = picks.line_at.get(&main.position) {
            lines.push(count_grams(data, o, &mut total, position, used));
            continue;
        }
        let q = mid(l);
        if let Some(sub_id) = &l.sub_recipe_id {
            let Some(q) = q.filter(|_| depth < 5) else {
                lines.push(result(
                    position,
                    used,
                    None,
                    LineStatus::NoAmount,
                    None,
                    None,
                ));
                continue;
            };
            let sub = count(
                data,
                sub_id,
                &Picks {
                    usual: picks.usual.clone(),
                    ..Default::default()
                },
                depth + 1,
            );
            for (k, v) in &sub.per_serving {
                *total.entry(k.clone()).or_insert(0.0) += v * q;
            }
            let mut lr = result(
                position,
                used,
                None,
                LineStatus::Sub,
                None,
                Some(val(&sub.per_serving, "kcal") * q),
            );
            lr.partial = sub.counted < sub.of;
            lines.push(lr);
            continue;
        }
        let Some(gid) = &l.grocery_id else {
            lines.push(result(position, used, None, LineStatus::Text, None, None));
            continue;
        };
        let g = counted_as(
            data,
            gid,
            picks.kind_at.get(&main.position).map(String::as_str),
            &picks.usual,
        );
        let Some(q) = q else {
            lines.push(result(
                position,
                used,
                Some(g),
                LineStatus::NoAmount,
                None,
                None,
            ));
            continue;
        };
        let res = resolve(&g, |i| data.entry(i));
        let per100 = match (res.source, res.nutrition) {
            (Some(NutritionSource::Zero), _) => {
                lines.push(result(
                    position,
                    used,
                    Some(g),
                    LineStatus::Zero,
                    None,
                    Some(0.0),
                ));
                continue;
            }
            (Some(_), Some(n)) => n,
            _ => {
                lines.push(result(
                    position,
                    used,
                    Some(g),
                    LineStatus::NoValues,
                    None,
                    None,
                ));
                continue;
            }
        };
        let Some(grams) = grams_of(q, l.unit.as_deref(), &res.units) else {
            lines.push(result(
                position,
                used,
                Some(g),
                LineStatus::NoWeight,
                None,
                None,
            ));
            continue;
        };
        let n = scaled(&per100, grams);
        add_into(&mut total, &n);
        lines.push(result(
            position,
            used,
            Some(g),
            LineStatus::Counted,
            Some(grams),
            Some(val(&n, "kcal")),
        ));
    }
    for (i, o) in picks.extra.iter().enumerate() {
        let p = EXTRA_AT + i as i64;
        lines.push(count_grams(data, o, &mut total, p, p));
    }
    let servings = r.servings.filter(|s| *s > 0.0).unwrap_or(1.0);
    let per_serving = total
        .iter()
        .map(|(k, v)| (k.clone(), v / servings))
        .collect();
    let relevant: Vec<&LineResult> = lines
        .iter()
        .filter(|x| {
            !matches!(
                x.status,
                LineStatus::NoAmount | LineStatus::Text | LineStatus::Removed
            )
        })
        .collect();
    let counted = relevant
        .iter()
        .filter(|x| {
            matches!(
                x.status,
                LineStatus::Counted | LineStatus::Zero | LineStatus::Sub
            )
        })
        .count();
    let of = relevant.len();
    RecipeResult {
        total,
        per_serving,
        lines,
        counted,
        of,
    }
}

/// What a card shows: per serving, rounded, with how much of the recipe could be counted.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NutritionSummary {
    pub kcal: f64,
    pub protein: f64,
    pub fat: f64,
    pub carbs: f64,
    /// Grams of alcohol (drinks); None when there is none.
    pub alcohol: Option<f64>,
    pub counted: usize,
    pub of: usize,
}

pub fn summary(r: &RecipeResult) -> Option<NutritionSummary> {
    let p = &r.per_serving;
    if r.counted == 0 || !p.contains_key("kcal") {
        return None;
    }
    let one = |k: &str| (val(p, k) * 10.0).round() / 10.0;
    Some(NutritionSummary {
        kcal: val(p, "kcal").round(),
        protein: one("protein"),
        fat: one("fat"),
        carbs: one("carbs"),
        alcohol: (val(p, "alcohol") != 0.0).then(|| one("alcohol")),
        counted: r.counted,
        of: r.of,
    })
}

#[cfg(test)]
mod tests {
    use super::super::nutrients::{Units, nutrition};
    use super::*;
    use pretty_assertions::assert_eq;

    fn g(
        id: &str,
        name: &str,
        parent: Option<&str>,
        n: Option<Nutrition>,
        src: Option<NutritionSource>,
        units: Units,
        is_kind: bool,
    ) -> (Id, NGrocery) {
        let entry = NutritionEntry {
            id: id.into(),
            parent_id: parent.map(Into::into),
            nutrition: n,
            nutrition_source: src,
            units,
        };
        (
            id.into(),
            NGrocery {
                entry,
                name: name.into(),
                is_kind,
                ..Default::default()
            },
        )
    }
    fn groceries() -> HashMap<Id, NGrocery> {
        let lmv = Some(NutritionSource::Lmv);
        let none = Units::new;
        HashMap::from([
            g(
                "1",
                "Mjölk",
                None,
                Some(nutrition([("kcal", 60.0), ("protein", 3.4)])),
                lmv,
                nutrition([("dl", 100.0)]),
                false,
            ),
            g(
                "2",
                "Lättmjölk",
                Some("1"),
                Some(nutrition([("kcal", 40.0), ("protein", 3.6)])),
                lmv,
                none(),
                true,
            ),
            g(
                "3",
                "Mellanmjölk",
                Some("1"),
                Some(nutrition([("kcal", 50.0)])),
                lmv,
                none(),
                true,
            ),
            g(
                "4",
                "Salt",
                None,
                None,
                Some(NutritionSource::Zero),
                none(),
                false,
            ),
            g(
                "5",
                "Ägg",
                None,
                Some(nutrition([("kcal", 140.0)])),
                lmv,
                none(),
                false,
            ),
            g(
                "6",
                "Torrjäst",
                None,
                Some(nutrition([("kcal", 300.0)])),
                lmv,
                none(),
                false,
            ),
            g(
                "7",
                "Jäst",
                None,
                Some(nutrition([("kcal", 100.0)])),
                lmv,
                none(),
                false,
            ),
            g("8", "Gochujang", None, None, None, none(), false),
            g(
                "9",
                "Socker",
                None,
                Some(nutrition([("kcal", 400.0)])),
                lmv,
                nutrition([("dl", 85.0)]),
                false,
            ),
            g(
                "10",
                "Vaniljsocker",
                Some("9"),
                Some(nutrition([("kcal", 390.0)])),
                lmv,
                none(),
                false,
            ),
        ])
    }
    fn line(
        position: i64,
        min: Option<f64>,
        max: Option<f64>,
        unit: Option<&str>,
        grocery: Option<&str>,
        sub: Option<&str>,
        alt: Option<i64>,
    ) -> NLine {
        NLine {
            position,
            quantity_min: min,
            quantity_max: max,
            unit: unit.map(Into::into),
            grocery_id: grocery.map(Into::into),
            sub_recipe_id: sub.map(Into::into),
            alternative_of: alt,
            name: "x".into(),
        }
    }
    fn lines() -> Vec<NLine> {
        vec![
            line(0, Some(3.0), None, Some("dl"), Some("1"), None, None), // 3 dl mjölk = 180 kcal
            line(1, Some(1.0), None, Some("tsk"), Some("4"), None, None), // salt, counts as 0
            line(2, None, None, None, Some("4"), None, None),            // salt efter smak
            line(3, Some(2.0), None, None, Some("5"), None, None),       // 2 ägg, no weight
            line(4, Some(10.0), None, Some("g"), Some("6"), None, None), // 10 g torrjäst = 30 kcal
            line(
                5,
                Some(20.0),
                Some(30.0),
                Some("g"),
                Some("7"),
                None,
                Some(4),
            ), // or 25 g jäst = 25 kcal
            line(6, Some(1.0), None, Some("msk"), Some("8"), None, None), // no values
            line(7, Some(1.0), None, None, None, Some("20"), None), // 1 portion potatismos = 170 kcal
            line(8, None, None, None, None, None, None),            // just text
        ]
    }
    fn data() -> NData {
        let potatismos = vec![line(0, Some(1.0), None, Some("dl"), Some("9"), None, None)]; // 340 kcal for 2
        NData {
            groceries: groceries(),
            recipes: HashMap::from([
                (
                    "10".into(),
                    NRecipe {
                        id: "10".into(),
                        servings: Some(4.0),
                        lines: lines(),
                    },
                ),
                (
                    "20".into(),
                    NRecipe {
                        id: "20".into(),
                        servings: Some(2.0),
                        lines: potatismos,
                    },
                ),
            ]),
        }
    }
    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 0.005
    }
    fn kcal(r: &RecipeResult) -> f64 {
        val(&r.total, "kcal")
    }

    #[test]
    fn counts_a_line_changed_for_one_log_entry_and_added_ones() {
        let picks = Picks {
            line_at: HashMap::from([
                (
                    0,
                    LineOverride {
                        grocery_id: Some("2".into()),
                        grams: 500.0,
                        unit: None,
                    },
                ),
                (
                    3,
                    LineOverride {
                        grocery_id: Some("5".into()),
                        grams: 100.0,
                        unit: None,
                    },
                ),
                (
                    4,
                    LineOverride {
                        grocery_id: Some("6".into()),
                        grams: 0.0,
                        unit: None,
                    },
                ),
            ]),
            extra: vec![LineOverride {
                grocery_id: Some("9".into()),
                grams: 10.0,
                unit: None,
            }],
            ..Default::default()
        };
        let r = recipe_nutrition(&data(), "10", &picks);
        assert!(close(kcal(&r), 200.0 + 140.0 + 170.0 + 40.0));
        let at = |p: i64| r.lines.iter().find(|l| l.position == p).unwrap();
        assert_eq!(
            (at(0).status, at(0).grocery_id.as_deref(), at(0).kcal),
            (LineStatus::Counted, Some("2"), Some(200.0))
        );
        assert_eq!(at(3).status, LineStatus::Counted);
        assert_eq!((at(4).status, at(4).kcal), (LineStatus::Removed, Some(0.0)));
        assert_eq!(
            (at(EXTRA_AT).status, at(EXTRA_AT).grams),
            (LineStatus::Counted, Some(10.0))
        );
        assert_eq!((r.counted, r.of), (5, 6));
    }

    #[test]
    fn sums_the_lines_it_can_count_and_divides_by_the_servings() {
        let r = recipe_nutrition(&data(), "10", &Picks::default());
        assert!(close(kcal(&r), 180.0 + 30.0 + 170.0));
        assert!(close(val(&r.per_serving, "kcal"), 95.0));
        use LineStatus::*;
        assert_eq!(
            r.lines
                .iter()
                .map(|l| (l.position, l.status))
                .collect::<Vec<_>>(),
            vec![
                (0, Counted),
                (1, Zero),
                (2, NoAmount),
                (3, NoWeight),
                (4, Counted),
                (6, NoValues),
                (7, Sub),
                (8, Text)
            ]
        );
        assert_eq!((r.counted, r.of), (4, 6));
    }

    #[test]
    fn counts_an_alternative_when_picked_and_ignores_other_picks() {
        let r = recipe_nutrition(
            &data(),
            "10",
            &Picks {
                alt_at: HashMap::from([(4, 5)]),
                ..Default::default()
            },
        );
        let l = r.lines.iter().find(|l| l.position == 4).unwrap();
        assert_eq!((l.used, l.grams, l.kcal), (5, Some(25.0), Some(25.0)));
        assert!(close(kcal(&r), 180.0 + 25.0 + 170.0));
        assert!(close(
            kcal(&recipe_nutrition(
                &data(),
                "10",
                &Picks {
                    alt_at: HashMap::from([(4, 0)]),
                    ..Default::default()
                }
            )),
            380.0
        ));
    }

    #[test]
    fn uses_a_kind_picked_here_or_the_usual_kind() {
        let kind = |k: &[(i64, &str)], u: &[(&str, &str)]| {
            let picks = Picks {
                kind_at: k.iter().map(|(p, g)| (*p, g.to_string())).collect(),
                usual: u
                    .iter()
                    .map(|(a, b)| (a.to_string(), b.to_string()))
                    .collect(),
                ..Default::default()
            };
            kcal(&recipe_nutrition(&data(), "10", &picks))
        };
        assert!(close(kind(&[(0, "2")], &[]), 120.0 + 30.0 + 170.0));
        assert!(close(kind(&[], &[("1", "3")]), 150.0 + 30.0 + 170.0));
        assert!(close(kind(&[(0, "2")], &[("1", "3")]), 320.0));
    }

    #[test]
    fn stops_at_five_levels_of_recipes_inside_recipes() {
        let d = NData {
            groceries: groceries(),
            recipes: HashMap::from([(
                "1".into(),
                NRecipe {
                    id: "1".into(),
                    servings: Some(1.0),
                    lines: vec![line(0, Some(1.0), None, Some("dl"), None, Some("1"), None)],
                },
            )]),
        };
        let _ = recipe_nutrition(&d, "1", &Picks::default());
    }

    #[test]
    fn summarises_per_serving_for_the_cards() {
        assert_eq!(
            summary(&recipe_nutrition(&data(), "10", &Picks::default())),
            Some(NutritionSummary {
                kcal: 95.0,
                protein: 2.6,
                fat: 0.0,
                carbs: 0.0,
                alcohol: None,
                counted: 4,
                of: 6
            })
        );
        let d = NData {
            groceries: groceries(),
            recipes: HashMap::from([(
                "1".into(),
                NRecipe {
                    id: "1".into(),
                    servings: Some(2.0),
                    lines: vec![lines()[2].clone()],
                },
            )]),
        };
        assert_eq!(summary(&recipe_nutrition(&d, "1", &Picks::default())), None);
    }

    #[test]
    fn kinds_are_only_what_is_marked_as_one() {
        let d = data();
        assert_eq!(
            kinds_of(&d.groceries, "1")
                .iter()
                .map(|x| x.name.as_str())
                .collect::<Vec<_>>(),
            vec!["Lättmjölk", "Mellanmjölk"]
        );
        assert_eq!(counted_as(&d, "1", Some("2"), &HashMap::new()), "2");
        assert_eq!(
            counted_as(
                &d,
                "1",
                Some("9"),
                &HashMap::from([("1".into(), "9".into())])
            ),
            "1"
        );
        assert!(kinds_of(&d.groceries, "9").is_empty());
        assert_eq!(
            counted_as(
                &d,
                "9",
                Some("10"),
                &HashMap::from([("9".into(), "10".into())])
            ),
            "9"
        );
        assert!(is_under(&d.groceries, "10", "9"));
    }

    #[test]
    fn keeps_alcohol_in_the_summary() {
        let (gid, gin) = g(
            "20",
            "Gin",
            None,
            Some(nutrition([("kcal", 263.0), ("alcohol", 37.5)])),
            Some(NutritionSource::Lmv),
            nutrition([("dl", 95.0)]),
            false,
        );
        let d = NData {
            groceries: HashMap::from([(gid, gin)]),
            recipes: HashMap::from([(
                "30".into(),
                NRecipe {
                    id: "30".into(),
                    servings: Some(1.0),
                    lines: vec![line(0, Some(4.0), None, Some("cl"), Some("20"), None, None)],
                },
            )]),
        };
        let s = summary(&recipe_nutrition(&d, "30", &Picks::default())).unwrap();
        assert!((s.alcohol.unwrap() - 14.3).abs() < 0.5);
        assert!((super::super::tools::standard_glasses(s.alcohol.unwrap()) - 1.19).abs() < 0.05);
        assert_eq!(
            summary(&recipe_nutrition(&data(), "10", &Picks::default()))
                .unwrap()
                .alcohol,
            None
        );
    }
}
