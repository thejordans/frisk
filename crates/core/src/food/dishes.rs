//! Eating out: places (restaurants, cafés, chains) and their dishes, with values
//! per portion; and "built from ingredients": a dish counted from what is on the
//! plate, or a composed ingredient (Kebabsås, a ready meal without a label)
//! counted from its parts, with the same code as a recipe of one serving. Ported
//! from Food's `src/lib/dishes.ts` and `parts.ts` (Food's ARCHITECTURE,
//! "Restaurant meals", "Built from ingredients").

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::balance::{Facts, recipe_facts};
use super::nutrients::{Nutrition, grams_of, resolve};
use super::recipe_nutrition::{
    LineResult, LineStatus, NData, NLine, NRecipe, Picks, recipe_nutrition,
};
use crate::Id;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DishSource {
    /// The menu says so.
    Menu,
    /// Counted from its parts.
    Built,
    /// Our estimate.
    Guess,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Dish {
    pub id: Id,
    pub place_id: Id,
    pub name: String,
    /// Per portion.
    pub nutrition: Nutrition,
    pub source: DishSource,
    pub note: Option<String>,
    /// Built: the restaurant adjustment is on, and its parts for a portion.
    pub restaurant_extra: bool,
    pub parts: Vec<Part>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub id: Id,
    pub name: String,
    pub note: Option<String>,
    pub dishes: Vec<Dish>,
}

/// What a dish may say per portion (more than a label, less than a full analysis).
pub const DISH_KEYS: [&str; 8] = [
    "kcal", "protein", "fat", "satfat", "carbs", "sugars", "fiber", "salt",
];

fn tidy(v: f64) -> f64 {
    if v == 0.0 || !v.is_finite() {
        return v;
    }
    let d = 3 - v.abs().log10().floor() as i32;
    let f = 10f64.powi(d);
    (v * f).round() / f
}

/// Values per portion from JSON: known keys, numbers ≥ 0, a portion under 10 000
/// kcal; kcal is needed.
pub fn read_portion(v: &Value) -> Option<Nutrition> {
    let o = v.as_object()?;
    let mut out = Nutrition::new();
    for k in DISH_KEYS {
        let max = if k == "kcal" { 10_000.0 } else { 2_000.0 };
        if let Some(x) = o
            .get(k)
            .and_then(Value::as_f64)
            .filter(|x| x.is_finite() && *x >= 0.0 && *x < max)
        {
            out.insert(k.into(), tidy(x));
        }
    }
    out.contains_key("kcal").then_some(out)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DishHit {
    pub dish: Dish,
    pub place_id: Id,
    pub place_name: String,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct OutResults {
    pub dishes: Vec<DishHit>,
    pub places: Vec<Place>,
}

/// Searching eating out: every word in the dish's name or its place's name ("thai
/// pad", "max vego"). Dishes first (shortest names first), then places.
pub fn search_out(places: &[Place], q: &str, limit: usize) -> OutResults {
    let w: Vec<String> = q
        .to_lowercase()
        .split_whitespace()
        .map(str::to_string)
        .collect();
    if w.is_empty() {
        return OutResults::default();
    }
    let hit = |text: &str| {
        let t = text.to_lowercase();
        w.iter().all(|x| t.contains(x))
    };
    let mut dishes: Vec<DishHit> = places
        .iter()
        .flat_map(|p| p.dishes.iter().map(move |d| (p, d)))
        .filter(|(p, d)| hit(&format!("{} {}", d.name, p.name)))
        .map(|(p, d)| DishHit {
            dish: d.clone(),
            place_id: p.id.clone(),
            place_name: p.name.clone(),
        })
        .collect();
    dishes.sort_by_key(|d| d.dish.name.chars().count());
    dishes.truncate(limit);
    let places = places
        .iter()
        .filter(|p| hit(&p.name))
        .take(limit)
        .cloned()
        .collect();
    OutResults { dishes, places }
}

// ------------------------------------------------------------------ built from ingredients

/// One part: a library entry or (dishes only) one of our recipes, with an amount.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Part {
    pub grocery_id: Option<Id>,
    pub sub_recipe_id: Option<Id>,
    /// In the unit; a recipe's in its servings.
    pub quantity: Option<f64>,
    pub unit: Option<String>,
    pub name: String,
}

/// The id the parts are counted under (never a real recipe's).
pub const PARTS_ID: &str = "parts";
/// At most this many parts.
pub const MAX_PARTS: usize = 40;

/// The restaurant adjustment: what a restaurant kitchen adds on top of a dish
/// cooked like ours, about 1 msk oil (≈ 120 kcal, 13 g fat) and 1 g salt a portion.
pub fn restaurant_extra() -> Nutrition {
    super::nutrients::nutrition([
        ("kcal", 120.0),
        ("fat", 13.0),
        ("satfat", 1.0),
        ("salt", 1.0),
    ])
}

pub fn parts_recipe(parts: &[Part]) -> NRecipe {
    NRecipe {
        id: PARTS_ID.into(),
        servings: None,
        lines: parts
            .iter()
            .enumerate()
            .map(|(i, p)| NLine {
                position: i as i64,
                quantity_min: p.quantity,
                quantity_max: None,
                unit: p.unit.clone(),
                grocery_id: p.grocery_id.clone(),
                sub_recipe_id: p.sub_recipe_id.clone(),
                alternative_of: None,
                name: p.name.clone(),
            })
            .collect(),
    }
}

/// The library and recipes with the parts among them, as the recipe `PARTS_ID`.
pub fn with_parts(data: &NData, parts: &[Part]) -> NData {
    let mut d = data.clone();
    d.recipes.insert(PARTS_ID.into(), parts_recipe(parts));
    d
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PartsResult {
    /// All the parts together.
    pub total: Nutrition,
    /// Per part, in order.
    pub lines: Vec<LineResult>,
    pub counted: usize,
    pub of: usize,
    /// What the parts weigh together, g; `None` when one has no weight.
    pub grams: Option<f64>,
}

/// Counts the parts against the library (and the recipes in `data`).
pub fn count_parts(data: &NData, parts: &[Part]) -> PartsResult {
    count_in(&with_parts(data, parts), parts)
}

/// `count_parts` where the parts are in `d` already, as the recipe `PARTS_ID`.
fn count_in(d: &NData, parts: &[Part]) -> PartsResult {
    let r = recipe_nutrition(d, PARTS_ID, &Picks::default());
    let mut grams = Some(0.0);
    for l in &r.lines {
        let add = match (l.grams, l.status, &l.grocery_id) {
            (Some(g), _, _) => Some(g),
            // water, spices: no values, but they weigh
            (None, LineStatus::Zero, Some(gid)) => {
                let p = &parts[l.position as usize];
                p.quantity.and_then(|q| {
                    grams_of(q, p.unit.as_deref(), &resolve(gid, |i| d.entry(i)).units)
                })
            }
            _ => None,
        };
        grams = grams.zip(add).map(|(a, b)| a + b);
        if grams.is_none() {
            break;
        }
    }
    PartsResult {
        total: r.total,
        lines: r.lines,
        counted: r.counted,
        of: r.of,
        grams: if parts.is_empty() { None } else { grams },
    }
}

/// A built dish's values per portion: its parts, plus the restaurant adjustment
/// when on (the keys a dish keeps).
pub fn dish_portion(total: &Nutrition, extra: bool) -> Nutrition {
    let x = restaurant_extra();
    let mut out = Nutrition::new();
    for k in DISH_KEYS {
        let have = total.get(k);
        let add = if extra { x.get(k) } else { None };
        if have.is_some() || add.is_some() {
            out.insert(k.into(), tidy(have.unwrap_or(&0.0) + add.unwrap_or(&0.0)));
        }
    }
    out
}

/// A dish and what is on the plate.
pub struct Built {
    pub id: Id,
    pub extra: bool,
    pub parts: Vec<Part>,
}

/// Many built dishes at once: values and facts per portion, by id. One where nothing
/// counts is left out.
pub fn count_built(data: &NData, dishes: &[Built]) -> HashMap<Id, (Nutrition, Facts)> {
    if dishes.is_empty() {
        return HashMap::new();
    }
    // beside the recipes, under names no recipe has
    let mut d = data.clone();
    let name = |id: &str| format!("{PARTS_ID}/{id}");
    for x in dishes {
        d.recipes.insert(name(&x.id), parts_recipe(&x.parts));
    }
    dishes
        .iter()
        .filter_map(|x| {
            let r = recipe_nutrition(&d, &name(&x.id), &Picks::default());
            r.total.get("kcal")?;
            let f = tidy_facts(recipe_facts(&d, &name(&x.id), 1.0, &Picks::default()));
            Some((x.id.clone(), (dish_portion(&r.total, x.extra), f)))
        })
        .collect()
}

fn tidy_facts(mut f: Facts) -> Facts {
    for v in f.g.values_mut().chain(f.zero.values_mut()) {
        *v = tidy(*v);
    }
    f
}

/// A composed ingredient's values per 100 g: the parts' total over what they weigh
/// (`weight`, the finished weight when given, else their own).
pub fn per100(total: &Nutrition, grams: Option<f64>, weight: Option<f64>) -> Option<Nutrition> {
    let w = weight
        .filter(|w| *w > 0.0)
        .or(grams)
        .filter(|w| *w != 0.0)?;
    if !total.contains_key("kcal") {
        return None;
    }
    Some(
        total
            .iter()
            .map(|(k, v)| (k.clone(), tidy(v * 100.0 / w)))
            .collect(),
    )
}

/// An ingredient made of others (Kebabsås).
#[derive(Debug, Clone, PartialEq)]
pub struct Composed {
    pub id: Id,
    pub parts: Vec<Part>,
    /// What it weighs when done, if not what its parts weigh.
    pub weight: Option<f64>,
}

/// The entries that decide an entry's values: itself, and those above it up to the
/// first with values of its own.
fn value_chain(data: &NData, id: &str) -> Vec<Id> {
    let mut out: Vec<Id> = vec![];
    let mut at = data.entry(id);
    while let Some(e) = at {
        if out.contains(&e.id) {
            break;
        }
        out.push(e.id.clone());
        if e.nutrition_source.is_some() {
            break;
        }
        at = e.parent_id.as_deref().and_then(|p| data.entry(p));
    }
    out
}

/// Would something made of `parts` get its values from `target`, levels down?
pub fn needs(data: &NData, composed: &[Composed], parts: &[Part], target: &str) -> bool {
    let mut todo: Vec<Id> = parts.iter().filter_map(|p| p.grocery_id.clone()).collect();
    let mut seen = HashSet::new();
    while let Some(id) = todo.pop() {
        for x in value_chain(data, &id) {
            if x == target {
                return true;
            }
            if seen.insert(x.clone())
                && let Some(c) = composed.iter().find(|c| c.id == x)
            {
                todo.extend(c.parts.iter().filter_map(|p| p.grocery_id.clone()));
            }
        }
    }
    false
}

/// Gives the composed ingredients values per 100 g from what their parts have now,
/// those that others are made of first. One that can't be counted (a part is gone, or
/// they are made of each other, which only a merge between devices can bring about)
/// keeps the values it was saved with.
pub fn compose(data: &mut NData, composed: &[Composed]) {
    fn visit(i: usize, data: &mut NData, all: &[Composed], state: &mut [bool]) {
        if std::mem::replace(&mut state[i], true) {
            return;
        }
        let c = &all[i];
        for p in c.parts.iter().filter_map(|p| p.grocery_id.as_deref()) {
            for x in value_chain(data, p) {
                if let Some(j) = all.iter().position(|o| o.id == x) {
                    visit(j, data, all, state);
                }
            }
        }
        let here = |p: &Part| {
            p.grocery_id
                .as_ref()
                .is_some_and(|g| data.groceries.contains_key(g))
        };
        if !c.parts.iter().all(here) {
            return;
        }
        data.recipes.insert(PARTS_ID.into(), parts_recipe(&c.parts));
        let r = count_in(data, &c.parts);
        if let Some(n) = per100(&r.total, r.grams, c.weight)
            && let Some(g) = data.groceries.get_mut(&c.id)
        {
            g.entry.nutrition = Some(n);
        }
    }
    let mut state = vec![false; composed.len()];
    for i in 0..composed.len() {
        visit(i, data, composed, &mut state);
    }
    data.recipes.remove(PARTS_ID);
}

/// What a portion of these parts brings to Balans, as a recipe would.
pub fn parts_facts(data: &NData, parts: &[Part]) -> Facts {
    if parts.is_empty() {
        return Facts::default();
    }
    tidy_facts(recipe_facts(
        &with_parts(data, parts),
        PARTS_ID,
        1.0,
        &Picks::default(),
    ))
}

#[cfg(test)]
mod tests {
    use super::super::nutrients::{NutritionEntry, NutritionSource, Units, nutrition};
    use super::super::recipe_nutrition::NGrocery;
    use super::*;
    use pretty_assertions::assert_eq;
    use serde_json::json;

    fn dish(id: &str, place: &str, name: &str, kcal: f64) -> Dish {
        Dish {
            id: id.into(),
            place_id: place.into(),
            name: name.into(),
            nutrition: nutrition([("kcal", kcal)]),
            source: DishSource::Guess,
            note: None,
            restaurant_extra: false,
            parts: vec![],
        }
    }
    fn places() -> Vec<Place> {
        vec![
            Place {
                id: "1".into(),
                name: "Thai Garden".into(),
                note: None,
                dishes: vec![
                    dish("1", "1", "Pad thai med kyckling", 750.0),
                    dish("2", "1", "Grön curry", 680.0),
                ],
            },
            Place {
                id: "2".into(),
                name: "Max".into(),
                note: None,
                dishes: vec![
                    dish("3", "2", "Originalburgare", 520.0),
                    dish("5", "2", "Vegoburgare", 480.0),
                ],
            },
            Place {
                id: "3".into(),
                name: "Pizzeria Venezia".into(),
                note: None,
                dishes: vec![],
            },
        ]
    }

    #[test]
    fn reads_values_per_portion_kcal_needed() {
        assert_eq!(
            read_portion(
                &json!({ "kcal": 750, "protein": 32.5, "fat": -1, "salt": "x", "vitc": 3 })
            ),
            Some(nutrition([("kcal", 750.0), ("protein", 32.5)]))
        );
        assert_eq!(read_portion(&json!({ "protein": 30 })), None);
        assert_eq!(read_portion(&Value::Null), None);
        assert_eq!(read_portion(&json!({ "kcal": 20000 })), None);
    }

    #[test]
    fn searches_dishes_and_places_by_every_word() {
        let r = search_out(&places(), "thai", 12);
        assert_eq!(
            r.dishes
                .iter()
                .map(|d| d.dish.name.as_str())
                .collect::<Vec<_>>(),
            vec!["Grön curry", "Pad thai med kyckling"]
        );
        assert_eq!(
            r.places.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(),
            vec!["Thai Garden"]
        );
        assert_eq!(
            search_out(&places(), "max vego", 12)
                .dishes
                .iter()
                .map(|d| d.dish.id.as_str())
                .collect::<Vec<_>>(),
            vec!["5"]
        );
        assert_eq!(
            search_out(&places(), "venezia", 12)
                .places
                .iter()
                .map(|p| p.id.as_str())
                .collect::<Vec<_>>(),
            vec!["3"]
        );
        assert_eq!(search_out(&places(), " ", 12), OutResults::default());
    }

    fn g(
        id: &str,
        name: &str,
        n: Option<Nutrition>,
        src: Option<NutritionSource>,
        units: Units,
    ) -> (Id, NGrocery) {
        (
            id.into(),
            NGrocery {
                entry: NutritionEntry {
                    id: id.into(),
                    parent_id: None,
                    nutrition: n,
                    nutrition_source: src,
                    units,
                },
                name: name.into(),
                ..Default::default()
            },
        )
    }
    fn data() -> NData {
        let lmv = Some(NutritionSource::Lmv);
        NData {
            groceries: HashMap::from([
                g(
                    "1",
                    "Ris",
                    Some(nutrition([
                        ("kcal", 130.0),
                        ("carbs", 28.0),
                        ("protein", 2.7),
                    ])),
                    lmv,
                    Units::new(),
                ),
                g(
                    "2",
                    "Kyckling",
                    Some(nutrition([
                        ("kcal", 110.0),
                        ("protein", 23.0),
                        ("fat", 2.0),
                    ])),
                    lmv,
                    Units::new(),
                ),
                g(
                    "3",
                    "Vatten",
                    None,
                    Some(NutritionSource::Zero),
                    nutrition([("dl", 100.0)]),
                ),
                g(
                    "4",
                    "Majonnäs",
                    Some(nutrition([("kcal", 700.0), ("fat", 77.0)])),
                    Some(NutritionSource::Label),
                    Units::new(),
                ),
                g(
                    "5",
                    "Ägg",
                    Some(nutrition([("kcal", 140.0)])),
                    lmv,
                    Units::new(),
                ),
            ]),
            recipes: HashMap::from([(
                "7".into(),
                NRecipe {
                    id: "7".into(),
                    servings: Some(4.0),
                    lines: vec![NLine {
                        position: 0,
                        quantity_min: Some(400.0),
                        unit: Some("g".into()),
                        grocery_id: Some("2".into()),
                        name: "Kyckling".into(),
                        ..Default::default()
                    }],
                },
            )]),
        }
    }
    fn part(grocery: Option<&str>, q: Option<f64>, unit: Option<&str>, sub: Option<&str>) -> Part {
        Part {
            grocery_id: grocery.map(Into::into),
            sub_recipe_id: sub.map(Into::into),
            quantity: q,
            unit: unit.map(Into::into),
            name: "x".into(),
        }
    }
    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn sums_the_parts_and_their_weight() {
        let r = count_parts(
            &data(),
            &[
                part(Some("1"), Some(250.0), Some("g"), None),
                part(Some("2"), Some(150.0), Some("g"), None),
            ],
        );
        assert!(close(r.total["kcal"], 325.0 + 165.0));
        assert_eq!((r.grams, r.counted), (Some(400.0), 2));
    }

    #[test]
    fn weighs_what_counts_as_nothing_too() {
        let r = count_parts(
            &data(),
            &[
                part(Some("4"), Some(30.0), Some("g"), None),
                part(Some("3"), Some(0.5), Some("dl"), None),
            ],
        );
        assert_eq!(r.grams, Some(80.0));
        assert!(close(r.total["kcal"], 210.0));
        assert!(close(
            per100(&r.total, r.grams, None).unwrap()["kcal"],
            262.5
        ));
        assert!(close(
            per100(&r.total, r.grams, Some(50.0)).unwrap()["kcal"],
            420.0
        ));
        assert_eq!(per100(&Nutrition::new(), Some(100.0), None), None);
        assert_eq!(per100(&nutrition([("kcal", 10.0)]), None, None), None);
    }

    #[test]
    fn counts_a_recipe_per_serving_but_then_has_no_weight() {
        let r = count_parts(&data(), &[part(None, Some(1.0), None, Some("7"))]);
        assert!(close(r.total["kcal"], 110.0));
        assert_eq!(r.grams, None);
    }

    #[test]
    fn says_which_part_has_no_weight() {
        let r = count_parts(&data(), &[part(Some("5"), Some(2.0), Some("st"), None)]);
        assert_eq!(
            (r.lines[0].status, r.counted, r.grams),
            (LineStatus::NoWeight, 0, None)
        );
    }

    #[test]
    fn adds_the_restaurant_adjustment_when_on() {
        let r = count_parts(&data(), &[part(Some("2"), Some(100.0), Some("g"), None)]);
        assert_eq!(
            dish_portion(&r.total, false),
            nutrition([("kcal", 110.0), ("protein", 23.0), ("fat", 2.0)])
        );
        assert_eq!(
            dish_portion(&r.total, true),
            nutrition([
                ("kcal", 230.0),
                ("protein", 23.0),
                ("fat", 15.0),
                ("satfat", 1.0),
                ("salt", 1.0)
            ])
        );
    }
}
