//! The two other ways to track besides kcal, both worked out from what log entries
//! already store (their frozen nutrition and facts), so switching between kcal,
//! points and balance never loses or changes any history. Ported from Food's
//! `src/lib/balance.ts` (Food's ARCHITECTURE, "Tracking" and "Kostråd").
//!
//! - **Points** ("Poäng"): energy, plus a little for saturated fat and sugar, minus
//!   a little for protein and fibre. Vegetables, fruit and legumes cost nothing.
//! - **Balance** ("Balans"): built on Livsmedelsverket's dietary advice: "Mer av",
//!   "Mindre av" and "Näring", a bar per piece of advice or nutrient, each with its
//!   tips; the weekly advice (fish, legumes, red meat, plants) counts 7 days.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::nutrients::{Nutrition, grams_of, nutrition, resolve, scaled, val};
use super::quality::{Person, free_sugar, is_treat, micro_refs, micros};
use super::recipe_nutrition::{LineOverride, NData, NGrocery, Picks, counted_as};
use super::week::add_days;
use crate::Id;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Group {
    Veg,
    Fruit,
    Legumes,
    Potato,
    Wholegrain,
    Grain,
    Nuts,
    Fish,
    Poultry,
    RedMeat,
    ProcessedMeat,
    Dairy,
    Egg,
    Fat,
    Sweets,
    Snack,
    Herb,
    Drink,
    Alcohol,
}

impl Group {
    /// "red_meat" -> RedMeat.
    pub fn parse(s: &str) -> Option<Group> {
        serde_json::from_value(Value::String(s.into())).ok()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Color {
    Red,
    Orange,
    Green,
    Purple,
    White,
}

pub const COLORS: [Color; 5] = [
    Color::Red,
    Color::Orange,
    Color::Green,
    Color::Purple,
    Color::White,
];

impl Color {
    pub fn parse(s: &str) -> Option<Color> {
        serde_json::from_value(Value::String(s.into())).ok()
    }
}

/// These cost no points.
pub const ZERO_GROUPS: [Group; 3] = [Group::Veg, Group::Fruit, Group::Legumes];
/// Plants, for "different plants this week".
const PLANT_GROUPS: [Group; 6] = [
    Group::Veg,
    Group::Fruit,
    Group::Legumes,
    Group::Wholegrain,
    Group::Nuts,
    Group::Herb,
];

/// What an entry was made of, frozen when logged.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Facts {
    /// Grams per food group.
    pub g: BTreeMap<Group, f64>,
    /// Library ids of the plants in it.
    pub plants: Vec<Id>,
    pub colors: Vec<Color>,
    /// The values of its 0-point food, taken off before counting points.
    pub zero: Nutrition,
}

impl Facts {
    pub fn grams(&self, g: Group) -> f64 {
        self.g.get(&g).copied().unwrap_or(0.0)
    }
}

/// Adds `b` × times into `a`.
pub fn add_facts(a: &mut Facts, b: &Facts, times: f64) {
    for (k, v) in &b.g {
        if *v != 0.0 {
            *a.g.entry(*k).or_insert(0.0) += v * times;
        }
    }
    for p in &b.plants {
        if !a.plants.contains(p) {
            a.plants.push(p.clone());
        }
    }
    for c in &b.colors {
        if !a.colors.contains(c) {
            a.colors.push(*c);
        }
    }
    for (k, v) in &b.zero {
        *a.zero.entry(k.clone()).or_insert(0.0) += v * times;
    }
}

/// A library entry eaten: `grams` of it, with its values per 100 g when known.
pub fn grocery_facts(g: &NGrocery, grams: f64, per100: Option<&Nutrition>) -> Facts {
    let mut f = Facts::default();
    let group = g.food_group.as_deref().and_then(Group::parse);
    if let Some(gr) = group.filter(|_| grams > 0.0) {
        f.g.insert(gr, grams);
    }
    if is_plant(group, per100) {
        f.plants.push(g.entry.id.clone());
        if let Some(c) = g.color.as_deref().and_then(Color::parse) {
            f.colors.push(c);
        }
    }
    if let Some(p) = per100.filter(|p| is_zero_point(group, Some(p))) {
        f.zero = scaled(p, grams);
    }
    f
}

/// A plant: vegetables, fruit, legumes, nuts, herbs and spices (not salt, by its
/// values), and wholegrain by its values (≥ 50 % wholegrain), whatever its group.
pub fn is_plant(group: Option<Group>, per100: Option<&Nutrition>) -> bool {
    let v = |k: &str| per100.map_or(0.0, |p| val(p, k));
    if v("wholegrain") >= 50.0 {
        return true;
    }
    match group {
        Some(Group::Herb) => v("salt") < 50.0,
        Some(g) => PLANT_GROUPS.contains(&g),
        None => false,
    }
}

/// 0 points: vegetables, fruit and legumes, only when their values agree (hardly
/// any added sugar, saturated fat or salt).
pub fn is_zero_point(group: Option<Group>, per100: Option<&Nutrition>) -> bool {
    let (Some(g), Some(p)) = (group, per100) else {
        return false;
    };
    ZERO_GROUPS.contains(&g)
        && free_sugar(p) <= 1.0
        && val(p, "satfat") <= 1.5
        && val(p, "salt") <= 0.5
}

/// A recipe eaten: `servings` of it, with the kinds and alternatives picked.
pub fn recipe_facts(data: &NData, id: &str, servings: f64, picks: &Picks) -> Facts {
    facts_at(data, id, servings, picks, 0)
}

fn facts_at(data: &NData, id: &str, servings: f64, picks: &Picks, depth: usize) -> Facts {
    let mut out = Facts::default();
    let Some(r) = data.recipes.get(id).filter(|_| depth <= 5) else {
        return out;
    };
    let per = match r.servings {
        Some(s) if s > 0.0 => servings / s,
        _ => servings,
    };
    let entry_facts = |gid: &str, grams: f64, out: &mut Facts| {
        let Some(g) = data.groceries.get(gid) else {
            return;
        };
        let res = resolve(gid, |i| data.entry(i));
        let per100 = if res.source == Some(super::nutrients::NutritionSource::Zero) {
            Some(nutrition([("kcal", 0.0)]))
        } else {
            res.nutrition.clone()
        };
        add_facts(out, &grocery_facts(g, grams, per100.as_ref()), per);
    };
    let override_facts = |o: &LineOverride, out: &mut Facts| {
        if let Some(gid) = o.grocery_id.as_deref().filter(|_| o.grams > 0.0) {
            entry_facts(gid, o.grams, out);
        }
    };
    let at: BTreeMap<i64, _> = r.lines.iter().map(|l| (l.position, l)).collect();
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
        if let Some(o) = picks.line_at.get(&main.position) {
            override_facts(o, &mut out);
            continue;
        }
        let q = l
            .quantity_min
            .map(|min| l.quantity_max.map_or(min, |max| (min + max) / 2.0));
        if let Some(sub) = &l.sub_recipe_id {
            if let Some(q) = q {
                let f = facts_at(
                    data,
                    sub,
                    q,
                    &Picks {
                        usual: picks.usual.clone(),
                        ..Default::default()
                    },
                    depth + 1,
                );
                add_facts(&mut out, &f, per);
            }
            continue;
        }
        let Some(gid) = &l.grocery_id else { continue };
        let gid = counted_as(
            data,
            gid,
            picks.kind_at.get(&main.position).map(String::as_str),
            &picks.usual,
        );
        if !data.groceries.contains_key(&gid) {
            continue;
        }
        // a line without an amount ("en näve koriander") still counts as a plant and a colour
        let res = resolve(&gid, |i| data.entry(i));
        let grams = q
            .and_then(|q| grams_of(q, l.unit.as_deref(), &res.units))
            .unwrap_or(0.0);
        entry_facts(&gid, grams, &mut out);
    }
    for o in &picks.extra {
        override_facts(o, &mut out);
    }
    out
}

// ------------------------------------------------------------------ points

pub const KCAL_PER_POINT: f64 = 35.0;

/// Points for values eaten (0-point food taken off first); never below 0.
pub fn points(n: &Nutrition, zero: &Nutrition) -> f64 {
    let v = |k: &str| (val(n, k) - val(zero, k)).max(0.0);
    let p = v("kcal") / KCAL_PER_POINT + v("satfat") / 4.0 + v("sugars") / 8.0
        - v("protein") / 10.0
        - v("fiber") / 8.0;
    p.round().max(0.0)
}

/// The daily budget: your own, else from the kcal goal (2 100 kcal = 60 points).
pub fn points_budget(kcal_goal: Option<f64>, own: Option<f64>) -> f64 {
    match own {
        Some(o) if o > 0.0 => o.round(),
        _ => (kcal_goal.filter(|k| *k != 0.0).unwrap_or(2000.0) / KCAL_PER_POINT).round(),
    }
}

// ------------------------------------------------------------------ balance

/// What a person aims for ("Balansmål"); the suggestions are the defaults. Stored
/// as JSON with Food's names (camelCase).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Targets {
    /// Vegetables and fruit, grams a day (Livsmedelsverket: 500).
    pub greens: f64,
    /// Plant colours a day.
    pub colors: f64,
    /// Different plants in 7 days.
    pub plants: f64,
    /// Fibre, grams a day (NNR: 25–35).
    pub fiber: f64,
    /// Days with fish in 7 days (2–3 times a week).
    pub fish: f64,
    /// Days with legumes in 7 days.
    pub legumes: f64,
    /// Wholegrain, grams a day (about 90).
    pub wholegrain: f64,
    /// Nuts, grams a day (20–30).
    pub nuts: f64,
    /// Free sugar, % of the energy goal at most (NNR: under 10).
    pub sugar_pct: f64,
    /// Saturated fat, % of the energy goal at most (NNR: under 10).
    pub satfat_pct: f64,
    /// Salt, grams a day at most (6).
    pub salt: f64,
    /// Alcohol, grams a day at most (0: the bar empties at 24 g).
    pub alcohol: f64,
    /// Red meat and chark, raw grams a week at most (350 g cooked ≈ 500 g raw).
    pub red_meat: f64,
    /// Poäng: points a day (0 = from the kcal goal).
    pub points: f64,
    /// Own reference intakes for vitamins and minerals; the rest follow NNR.
    pub micros: BTreeMap<String, f64>,
}

impl Default for Targets {
    fn default() -> Self {
        Targets {
            greens: 500.0,
            colors: 5.0,
            plants: 30.0,
            fiber: 30.0,
            fish: 2.0,
            legumes: 4.0,
            wholegrain: 90.0,
            nuts: 20.0,
            sugar_pct: 10.0,
            satfat_pct: 10.0,
            salt: 6.0,
            alcohol: 0.0,
            red_meat: 500.0,
            points: 0.0,
            micros: BTreeMap::new(),
        }
    }
}

/// Red meat and processed meat a week, raw grams.
pub const RED_MEAT_WEEK: f64 = 500.0;

/// The least and the most a target can be ("n:iron" for a nutrient's).
pub fn target_range(key: &str) -> (f64, f64) {
    match key {
        "greens" => (100.0, 1500.0),
        "colors" => (1.0, 5.0),
        "plants" => (5.0, 80.0),
        "fiber" => (10.0, 80.0),
        "fish" => (0.0, 7.0),
        "legumes" => (0.0, 7.0),
        "wholegrain" => (10.0, 200.0),
        "nuts" => (0.0, 100.0),
        "sugarPct" => (2.0, 30.0),
        "satfatPct" => (2.0, 30.0),
        "salt" => (1.0, 15.0),
        "alcohol" => (0.0, 100.0),
        "redMeat" => (0.0, 3000.0),
        "points" => (0.0, 300.0),
        _ => (0.1, 99_999.0),
    }
}

/// Targets from stored JSON: each value checked, the suggestion where missing or odd.
pub fn read_targets(v: &Value) -> Targets {
    let mut out = Targets::default();
    let Some(o) = v.as_object() else { return out };
    let get = |k: &str| {
        let (lo, hi) = target_range(k);
        o.get(k)
            .and_then(Value::as_f64)
            .filter(|x| x.is_finite() && *x >= lo && *x <= hi)
    };
    for (key, field) in [
        ("greens", &mut out.greens),
        ("colors", &mut out.colors),
        ("plants", &mut out.plants),
        ("fiber", &mut out.fiber),
        ("fish", &mut out.fish),
        ("legumes", &mut out.legumes),
        ("wholegrain", &mut out.wholegrain),
        ("nuts", &mut out.nuts),
        ("sugarPct", &mut out.sugar_pct),
        ("satfatPct", &mut out.satfat_pct),
        ("salt", &mut out.salt),
        ("alcohol", &mut out.alcohol),
        ("redMeat", &mut out.red_meat),
        ("points", &mut out.points),
    ] {
        if let Some(x) = get(key) {
            *field = x;
        }
    }
    // own vitamin and mineral intakes: only known ones, positive and sane
    if let Some(m) = o.get("micros").and_then(Value::as_object) {
        let known = micros();
        for (k, x) in m {
            if let Some(x) = x
                .as_f64()
                .filter(|x| x.is_finite() && *x > 0.0 && *x < 100000.0)
                && known.iter().any(|(m, _)| m == k)
            {
                out.micros.insert(k.clone(), x);
            }
        }
    }
    out
}

/// What a serving brings to the balance (cards, recipe and ingredient pages).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Brings {
    /// Grams of vegetables and fruit.
    pub greens: f64,
    pub colors: Vec<Color>,
    pub plants: usize,
    /// Much free sugar or saturated fat for its energy: "Unna dig".
    pub treat: bool,
}

pub fn brings(f: &Facts, n: &Nutrition) -> Brings {
    Brings {
        greens: (f.grams(Group::Veg) + f.grams(Group::Fruit)).round(),
        colors: COLORS
            .iter()
            .copied()
            .filter(|c| f.colors.contains(c))
            .collect(),
        plants: f.plants.len(),
        treat: is_treat(n),
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BalanceEntry {
    pub day: String,
    pub nutrition: Nutrition,
    pub facts: Option<Facts>,
    /// Quick entries: home, out, sweet.
    pub tag: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BarKind {
    /// The more the better, up to the target.
    More,
    /// Fine up to the limit, then less and less (0 at twice the limit).
    Less,
}

/// One measure in Balans, following one piece of Livsmedelsverket's advice (or,
/// under Näring, one nutrient). Keys: greens, wholegrain, nuts, sugar, salt,
/// satfat, alcohol, fish, legumes, red_meat, and "n:<nutrient>".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bar {
    pub key: String,
    pub kind: BarKind,
    pub value: f64,
    pub target: f64,
    /// 0–1
    pub score: f64,
    pub advice: String,
    pub tips: Vec<Tip>,
    /// Greens: the colours eaten today, and different plants in the 7 days.
    pub colors: Option<Vec<Color>>,
    pub plants: Option<usize>,
    pub plants_of: Option<f64>,
    /// Week bars: which of the 7 days had it (oldest first).
    pub days: Option<Vec<bool>>,
    /// Red meat: grams each of the 7 days (oldest first), and how much was chark.
    pub grams: Option<Vec<f64>>,
    pub processed: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Section {
    /// "more", "less" or "nutrients".
    pub key: String,
    /// Points of the day's 100.
    pub score: f64,
    pub max: f64,
    pub bars: Vec<Bar>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Tip {
    /// greens, colors, wholegrain, nuts, sugar, salt, satfat, alcohol, micro, fish,
    /// legumes, plants, red_meat, processed
    pub key: String,
    /// The bar it belongs under.
    pub bar: String,
    pub advice: String,
    /// The group whose recipes could help.
    pub group: Option<Group>,
    /// A vitamin, mineral or fibre (micro).
    pub nutrient: Option<String>,
    /// Missing colours.
    pub colors: Option<Vec<Color>>,
    pub n: Option<f64>,
    pub of: Option<f64>,
}

/// A day in Balans (0–100).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DayBalance {
    pub score: f64,
    pub sections: Vec<Section>,
    pub tips: Vec<Tip>,
    /// The 7 days the weekly bars count, oldest first.
    pub days: Vec<String>,
}

/// Whose day it is: the kcal goal (limits) and sex and age (reference intakes).
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct BalanceFor {
    pub person: Person,
    /// kcal goal (2 000 when none): free sugar and saturated fat are limited to 10 % of it.
    pub kcal: Option<f64>,
}

/// A quick "Godis & fika" entry without values counts as this much sugar.
pub const SWEET_ENTRY_SUGAR: f64 = 25.0;
/// Alcohol at which its bar is empty (two standard glasses, 12 g each).
const ALCOHOL_ZERO: f64 = 24.0;

fn more(v: f64, t: f64) -> f64 {
    if t > 0.0 {
        (v / t).clamp(0.0, 1.0)
    } else {
        1.0
    }
}
fn less(v: f64, limit: f64) -> f64 {
    if v <= limit {
        1.0
    } else {
        (1.0 - (v - limit) / limit).max(0.0)
    }
}
fn r1(n: f64) -> f64 {
    (n * 10.0).round() / 10.0
}

fn bar(key: &str, kind: BarKind, value: f64, target: f64, score: f64, advice: &str) -> Bar {
    Bar {
        key: key.into(),
        kind,
        value: r1(value),
        target: r1(target),
        score,
        advice: advice.into(),
        tips: vec![],
        colors: None,
        plants: None,
        plants_of: None,
        days: None,
        grams: None,
        processed: None,
    }
}

fn tip(key: &str, bar: &str, advice: &str) -> Tip {
    Tip {
        key: key.into(),
        bar: bar.into(),
        advice: advice.into(),
        ..Default::default()
    }
}

/// A day's balance (0–100) for a person and their targets: `entries` that day,
/// `week` the entries of the 7 days ending it. Three sections:
/// - **Mer av** (35): greens 16 (60 % grams vs 500, 20 % colours today vs 5, 20 %
///   different plants in the 7 days vs 30), wholegrain 7, nuts 4, and over the week
///   fish 4 (days vs 2) and legumes 4 (days with ≥ 30 g vs the target);
/// - **Mindre av** (30, 6 each): free sugar and saturated fat (10 % of the kcal
///   goal), salt (6 g), alcohol, red and processed meat over the week;
/// - **Näring** (35): the day's share of NNR's reference intake of 11 vitamins and
///   minerals and of fibre, by sex and age, averaged.
pub fn day_balance(
    entries: &[BalanceEntry],
    week: &[BalanceEntry],
    day: &str,
    who: &BalanceFor,
    t: &Targets,
) -> DayBalance {
    let mut f = Facts::default();
    for e in entries.iter().filter_map(|e| e.facts.as_ref()) {
        add_facts(&mut f, e, 1.0);
    }
    let days: Vec<String> = (0..7).map(|i| add_days(day, i - 6)).collect();
    let in_week: Vec<&BalanceEntry> = week
        .iter()
        .filter(|e| e.day.as_str() >= days[0].as_str() && e.day.as_str() <= day)
        .collect();
    let mut w = Facts::default();
    for e in in_week.iter().filter_map(|e| e.facts.as_ref()) {
        add_facts(&mut w, e, 1.0);
    }
    let kcal_goal = who.kcal.filter(|k| *k > 0.0).unwrap_or(2000.0);
    let enough = entries.len() >= 2;
    let sum_n = |k: &str| entries.iter().map(|e| val(&e.nutrition, k)).sum::<f64>();
    let had = |g: Group, min: f64| -> Vec<bool> {
        days.iter()
            .map(|d| {
                in_week
                    .iter()
                    .any(|e| e.day == *d && e.facts.as_ref().is_some_and(|f| f.grams(g) >= min))
            })
            .collect()
    };
    let mut tips: Vec<Tip> = vec![];

    // ---- more of
    let greens = f.grams(Group::Veg) + f.grams(Group::Fruit);
    let colors: Vec<Color> = COLORS
        .iter()
        .copied()
        .filter(|c| f.colors.contains(c))
        .collect();
    let wholegrain = sum_n("wholegrain");
    let nuts = f.grams(Group::Nuts);
    let fish_days = had(Group::Fish, 50.0);
    let legume_days = had(Group::Legumes, 30.0);
    let n_fish = fish_days.iter().filter(|x| **x).count() as f64;
    let n_legumes = legume_days.iter().filter(|x| **x).count() as f64;
    let plants = w.plants.len();
    let mut g_bar = bar(
        "greens",
        BarKind::More,
        greens,
        t.greens,
        0.6 * more(greens, t.greens)
            + 0.2 * more(colors.len() as f64, t.colors)
            + 0.2 * more(plants as f64, t.plants),
        "greens",
    );
    g_bar.colors = Some(colors.clone());
    g_bar.plants = Some(plants);
    g_bar.plants_of = Some(t.plants);
    let mut fish_bar = bar(
        "fish",
        BarKind::More,
        n_fish,
        t.fish,
        more(n_fish, t.fish),
        "fish",
    );
    fish_bar.days = Some(fish_days);
    let mut leg_bar = bar(
        "legumes",
        BarKind::More,
        n_legumes,
        t.legumes,
        more(n_legumes, t.legumes),
        "legumes",
    );
    leg_bar.days = Some(legume_days);
    let more_bars = vec![
        g_bar,
        bar(
            "wholegrain",
            BarKind::More,
            wholegrain,
            t.wholegrain,
            more(wholegrain, t.wholegrain),
            "wholegrain",
        ),
        bar(
            "nuts",
            BarKind::More,
            nuts,
            t.nuts,
            more(nuts, t.nuts),
            "nuts",
        ),
        fish_bar,
        leg_bar,
    ];
    if greens < t.greens * 0.8 {
        tips.push(Tip {
            group: Some(Group::Veg),
            n: Some(((t.greens - greens).max(0.0) / 10.0).round() * 10.0),
            of: Some(t.greens),
            ..tip("greens", "greens", "greens")
        });
    }
    if !entries.is_empty() && (colors.len() as f64) < t.colors {
        tips.push(Tip {
            colors: Some(
                COLORS
                    .iter()
                    .copied()
                    .filter(|c| !colors.contains(c))
                    .collect(),
            ),
            ..tip("colors", "greens", "greens")
        });
    }
    if enough && wholegrain < t.wholegrain * 0.67 {
        tips.push(Tip {
            n: Some(wholegrain.round()),
            of: Some(t.wholegrain),
            ..tip("wholegrain", "wholegrain", "wholegrain")
        });
    }
    if enough && t.nuts > 0.0 && nuts < t.nuts / 2.0 {
        tips.push(Tip {
            n: Some(nuts.round()),
            ..tip("nuts", "nuts", "nuts")
        });
    }
    if t.fish > 0.0 && n_fish < t.fish {
        tips.push(Tip {
            group: Some(Group::Fish),
            n: Some(n_fish),
            of: Some(t.fish),
            ..tip("fish", "fish", "fish")
        });
    }
    if t.legumes > 0.0 && n_legumes < t.legumes {
        tips.push(Tip {
            group: Some(Group::Legumes),
            n: Some(n_legumes),
            of: Some(t.legumes),
            ..tip("legumes", "legumes", "legumes")
        });
    }
    if (plants as f64) < t.plants * 0.67 {
        tips.push(Tip {
            n: Some(plants as f64),
            of: Some(t.plants),
            ..tip("plants", "greens", "greens")
        });
    }

    // ---- less of
    let sugar: f64 = entries
        .iter()
        .map(|e| {
            let n = &e.nutrition;
            n.get("freesugar")
                .or_else(|| n.get("addedsugar"))
                .copied()
                .unwrap_or_else(|| {
                    if e.tag.as_deref() == Some("sweet") {
                        n.get("sugars").copied().unwrap_or(SWEET_ENTRY_SUGAR)
                    } else {
                        0.0
                    }
                })
        })
        .sum();
    let satfat = sum_n("satfat");
    let salt = sum_n("salt");
    let alcohol = sum_n("alcohol");
    let meat = w.grams(Group::RedMeat) + w.grams(Group::ProcessedMeat);
    let processed = w.grams(Group::ProcessedMeat);
    let meat_grams: Vec<f64> = days
        .iter()
        .map(|d| {
            in_week
                .iter()
                .filter(|e| e.day == *d)
                .filter_map(|e| e.facts.as_ref())
                .map(|f| f.grams(Group::RedMeat) + f.grams(Group::ProcessedMeat))
                .sum::<f64>()
                .round()
        })
        .collect();
    let sugar_max = (kcal_goal * t.sugar_pct / 100.0 / 4.0).round();
    let satfat_max = (kcal_goal * t.satfat_pct / 100.0 / 9.0).round();
    let alcohol_score = if t.alcohol > 0.0 {
        less(alcohol, t.alcohol)
    } else {
        (1.0 - alcohol / ALCOHOL_ZERO).max(0.0)
    };
    let meat_score = if t.red_meat > 0.0 {
        less(meat, t.red_meat)
    } else {
        (1.0 - meat / RED_MEAT_WEEK).max(0.0)
    };
    let mut meat_bar = bar(
        "red_meat",
        BarKind::Less,
        meat.round(),
        t.red_meat,
        meat_score,
        "meat",
    );
    meat_bar.processed = Some(processed.round());
    meat_bar.days = Some(meat_grams.iter().map(|g| *g > 0.0).collect());
    meat_bar.grams = Some(meat_grams);
    let less_bars = vec![
        bar(
            "sugar",
            BarKind::Less,
            sugar,
            sugar_max,
            less(sugar, sugar_max),
            "sweets",
        ),
        bar(
            "satfat",
            BarKind::Less,
            satfat,
            satfat_max,
            less(satfat, satfat_max),
            "fat",
        ),
        bar(
            "salt",
            BarKind::Less,
            salt,
            t.salt,
            less(salt, t.salt),
            "salt",
        ),
        bar(
            "alcohol",
            BarKind::Less,
            alcohol,
            t.alcohol,
            alcohol_score,
            "alcohol",
        ),
        meat_bar,
    ];
    if sugar > sugar_max {
        tips.push(Tip {
            n: Some(sugar.round()),
            of: Some(sugar_max),
            ..tip("sugar", "sugar", "sweets")
        });
    }
    if satfat > satfat_max {
        tips.push(Tip {
            n: Some(satfat.round()),
            of: Some(satfat_max),
            ..tip("satfat", "satfat", "fat")
        });
    }
    if salt > t.salt {
        tips.push(Tip {
            n: Some(r1(salt)),
            ..tip("salt", "salt", "salt")
        });
    }
    if alcohol > t.alcohol {
        tips.push(Tip {
            n: Some(alcohol.round()),
            ..tip("alcohol", "alcohol", "alcohol")
        });
    }
    if meat > t.red_meat {
        tips.push(Tip {
            group: Some(Group::Legumes),
            n: Some(meat.round()),
            of: Some(t.red_meat),
            ..tip("red_meat", "red_meat", "meat")
        });
    }
    if processed > 150.0 {
        tips.push(Tip {
            n: Some(processed.round()),
            ..tip("processed", "red_meat", "meat")
        });
    }

    // ---- vitamins, minerals and fibre (unknown values add nothing)
    let mut day_n = Nutrition::new();
    for e in entries {
        super::nutrients::add_into(&mut day_n, &e.nutrition);
    }
    let mut refs: Vec<(String, f64)> = micro_refs(who.person)
        .into_iter()
        .map(|(k, v)| (k.to_string(), t.micros.get(k).copied().unwrap_or(v)))
        .collect();
    refs.push(("fiber".into(), t.fiber));
    let n_bars: Vec<Bar> = refs
        .iter()
        .map(|(k, ri)| {
            bar(
                &format!("n:{k}"),
                BarKind::More,
                val(&day_n, k),
                *ri,
                more(val(&day_n, k), *ri),
                "nutrients",
            )
        })
        .collect();
    if enough {
        let mut low: Vec<&Bar> = n_bars.iter().collect();
        low.sort_by(|a, b| a.score.total_cmp(&b.score));
        for b in low.into_iter().filter(|b| b.score < 0.5).take(4) {
            tips.push(Tip {
                nutrient: Some(b.key[2..].to_string()),
                n: Some((b.score * 100.0).round()),
                ..tip("micro", &b.key, "nutrients")
            });
        }
    }

    let mut sections_bars = [more_bars, less_bars, n_bars];
    for tp in &tips {
        if let Some(b) = sections_bars.iter_mut().flatten().find(|b| b.key == tp.bar) {
            b.tips.push(tp.clone());
        }
    }
    let [more_bars, less_bars, n_bars] = sections_bars;
    let weigh = |bars: &[Bar], weights: &[f64]| {
        bars.iter()
            .zip(weights)
            .map(|(b, w)| b.score * w)
            .sum::<f64>()
    };
    // a day with nothing logged scores 0, in every section too
    let logged = !entries.is_empty();
    let n_score = n_bars.iter().map(|b| b.score).sum::<f64>() / n_bars.len() as f64 * 35.0;
    let sections = vec![
        Section {
            key: "more".into(),
            max: 35.0,
            score: if logged {
                weigh(&more_bars, &[16.0, 7.0, 4.0, 4.0, 4.0])
            } else {
                0.0
            },
            bars: more_bars,
        },
        Section {
            key: "less".into(),
            max: 30.0,
            score: if logged {
                weigh(&less_bars, &[6.0; 5])
            } else {
                0.0
            },
            bars: less_bars,
        },
        Section {
            key: "nutrients".into(),
            max: 35.0,
            score: if logged { n_score } else { 0.0 },
            bars: n_bars,
        },
    ];
    let score = if logged {
        sections.iter().map(|s| s.score).sum::<f64>().round()
    } else {
        0.0
    };
    DayBalance {
        score,
        sections,
        tips,
        days,
    }
}

#[cfg(test)]
mod tests;
