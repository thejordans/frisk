//! Nutrition: which values we keep (per 100 g edible part), where they come from
//! in Livsmedelsverket's food database, how a recipe line's amount becomes grams,
//! and how a library entry without values of its own uses the one above it.
//! Ported from Food's `src/lib/nutrients.ts` (Food's ARCHITECTURE, "Nutrition").

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::{Deserialize, Serialize};

use super::format::Lang;
use super::parse::unit_keys;
use super::quality::free_sugar;
use crate::Id;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NutrientGroup {
    Energy,
    Macro,
    Detail,
    Vitamin,
    Mineral,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Nutrient {
    pub key: &'static str,
    pub sv: &'static str,
    pub en: &'static str,
    /// "kcal", "kJ", "g", "mg", "µg" or "%"
    pub unit: &'static str,
    pub group: NutrientGroup,
    /// Livsmedelsverket's EuroFIR code (with the unit where a code is used twice: ENERC).
    pub lmv: &'static str,
    /// Reference intake for an adult, as on food labels (EU 1169/2011, Annex XIII).
    pub ri: Option<f64>,
    /// Shown indented under another one ("varav mättat fett").
    pub of: Option<&'static str>,
}

impl Nutrient {
    /// Its name in the language shown.
    pub fn shown(&self) -> &'static str {
        super::format::say(self.sv, self.en)
    }
}

#[allow(clippy::too_many_arguments)]
const fn n(
    key: &'static str,
    sv: &'static str,
    en: &'static str,
    unit: &'static str,
    group: NutrientGroup,
    lmv: &'static str,
    ri: Option<f64>,
    of: Option<&'static str>,
) -> Nutrient {
    Nutrient {
        key,
        sv,
        en,
        unit,
        group,
        lmv,
        ri,
        of,
    }
}

use NutrientGroup::*;

/// Every value we keep, in the order they are shown.
pub const NUTRIENTS: &[Nutrient] = &[
    n(
        "kcal",
        "Energi",
        "Energy",
        "kcal",
        Energy,
        "ENERC:kcal",
        Some(2000.0),
        None,
    ),
    n(
        "kj",
        "Energi",
        "Energy",
        "kJ",
        Energy,
        "ENERC:kJ",
        Some(8400.0),
        None,
    ),
    n("fat", "Fett", "Fat", "g", Macro, "FAT", Some(70.0), None),
    n(
        "satfat",
        "varav mättat fett",
        "of which saturates",
        "g",
        Macro,
        "FASAT",
        Some(20.0),
        Some("fat"),
    ),
    n(
        "monofat",
        "varav enkelomättat fett",
        "of which mono-unsaturates",
        "g",
        Detail,
        "FAMS",
        None,
        Some("fat"),
    ),
    n(
        "polyfat",
        "varav fleromättat fett",
        "of which polyunsaturates",
        "g",
        Detail,
        "FAPU",
        None,
        Some("fat"),
    ),
    n(
        "carbs",
        "Kolhydrater",
        "Carbohydrate",
        "g",
        Macro,
        "CHO",
        Some(260.0),
        None,
    ),
    n(
        "sugars",
        "varav sockerarter",
        "of which sugars",
        "g",
        Macro,
        "SUGAR",
        Some(90.0),
        Some("carbs"),
    ),
    n(
        "addedsugar",
        "varav tillsatt socker",
        "of which added sugar",
        "g",
        Detail,
        "SUGAD",
        None,
        Some("carbs"),
    ),
    n("fiber", "Fiber", "Fibre", "g", Macro, "FIBT", None, None),
    n(
        "protein",
        "Protein",
        "Protein",
        "g",
        Macro,
        "PROT",
        Some(50.0),
        None,
    ),
    n("salt", "Salt", "Salt", "g", Macro, "NACL", Some(6.0), None),
    n(
        "wholegrain",
        "Fullkorn",
        "Wholegrain",
        "g",
        Detail,
        "WHOLET",
        None,
        None,
    ),
    n(
        "ala",
        "Omega-3 (ALA)",
        "Omega-3 (ALA)",
        "g",
        Detail,
        "F18:3",
        None,
        None,
    ),
    n(
        "epa",
        "Omega-3 (EPA)",
        "Omega-3 (EPA)",
        "g",
        Detail,
        "F20:5",
        None,
        None,
    ),
    n(
        "dha",
        "Omega-3 (DHA)",
        "Omega-3 (DHA)",
        "g",
        Detail,
        "F22:6",
        None,
        None,
    ),
    n(
        "cholesterol",
        "Kolesterol",
        "Cholesterol",
        "mg",
        Detail,
        "CHORL",
        None,
        None,
    ),
    n(
        "alcohol", "Alkohol", "Alcohol", "g", Detail, "ALC", None, None,
    ),
    n(
        "vita",
        "Vitamin A",
        "Vitamin A",
        "µg",
        Vitamin,
        "VITA",
        Some(800.0),
        None,
    ),
    n(
        "vitd",
        "Vitamin D",
        "Vitamin D",
        "µg",
        Vitamin,
        "VITD",
        Some(5.0),
        None,
    ),
    n(
        "vite",
        "Vitamin E",
        "Vitamin E",
        "mg",
        Vitamin,
        "VITE",
        Some(12.0),
        None,
    ),
    n(
        "vitc",
        "Vitamin C",
        "Vitamin C",
        "mg",
        Vitamin,
        "VITC",
        Some(80.0),
        None,
    ),
    n(
        "thiamin",
        "Tiamin (B1)",
        "Thiamin (B1)",
        "mg",
        Vitamin,
        "THIACLHCL",
        Some(1.1),
        None,
    ),
    n(
        "riboflavin",
        "Riboflavin (B2)",
        "Riboflavin (B2)",
        "mg",
        Vitamin,
        "RIBF",
        Some(1.4),
        None,
    ),
    n(
        "niacin",
        "Niacin",
        "Niacin",
        "mg",
        Vitamin,
        "NIA",
        Some(16.0),
        None,
    ),
    n(
        "vitb6",
        "Vitamin B6",
        "Vitamin B6",
        "mg",
        Vitamin,
        "VITB6",
        Some(1.4),
        None,
    ),
    n(
        "folate",
        "Folat",
        "Folate",
        "µg",
        Vitamin,
        "FOL",
        Some(200.0),
        None,
    ),
    n(
        "vitb12",
        "Vitamin B12",
        "Vitamin B12",
        "µg",
        Vitamin,
        "VITB12",
        Some(2.5),
        None,
    ),
    n(
        "calcium",
        "Kalcium",
        "Calcium",
        "mg",
        Mineral,
        "CA",
        Some(800.0),
        None,
    ),
    n(
        "iron",
        "Järn",
        "Iron",
        "mg",
        Mineral,
        "FE",
        Some(14.0),
        None,
    ),
    n(
        "magnesium",
        "Magnesium",
        "Magnesium",
        "mg",
        Mineral,
        "MG",
        Some(375.0),
        None,
    ),
    n(
        "potassium",
        "Kalium",
        "Potassium",
        "mg",
        Mineral,
        "K",
        Some(2000.0),
        None,
    ),
    n(
        "phosphorus",
        "Fosfor",
        "Phosphorus",
        "mg",
        Mineral,
        "P",
        Some(700.0),
        None,
    ),
    n(
        "zinc",
        "Zink",
        "Zinc",
        "mg",
        Mineral,
        "ZN",
        Some(10.0),
        None,
    ),
    n(
        "selenium",
        "Selen",
        "Selenium",
        "µg",
        Mineral,
        "SE",
        Some(55.0),
        None,
    ),
    n(
        "iodine",
        "Jod",
        "Iodine",
        "µg",
        Mineral,
        "ID",
        Some(150.0),
        None,
    ),
    n(
        "sodium", "Natrium", "Sodium", "mg", Mineral, "NA", None, None,
    ),
    n("water", "Vatten", "Water", "g", Other, "WATER", None, None),
    n(
        "waste",
        "Svinn (skal etc.)",
        "Waste (peel etc.)",
        "%",
        Other,
        "WASTE",
        None,
        None,
    ),
];

pub fn nutrient(key: &str) -> Option<&'static Nutrient> {
    NUTRIENTS.iter().find(|n| n.key == key)
}

/// What food can be sorted by ("Mest järn", "Minst salt"): (key, usually wanted low).
pub const SORTABLE: &[(&str, bool)] = &[
    ("kcal", true),
    ("protein", false),
    ("fiber", false),
    ("wholegrain", false),
    ("fat", true),
    ("satfat", true),
    ("carbs", false),
    ("sugars", true),
    ("salt", true),
    ("ala", false),
    ("vita", false),
    ("vitd", false),
    ("vite", false),
    ("vitc", false),
    ("folate", false),
    ("vitb12", false),
    ("calcium", false),
    ("iron", false),
    ("magnesium", false),
    ("potassium", false),
    ("zinc", false),
    ("iodine", false),
    ("selenium", false),
];

pub fn is_sortable(k: &str) -> bool {
    SORTABLE.iter().any(|(s, _)| *s == k)
}

/// Values per 100 g edible part, by `NUTRIENTS` key. A missing key is unknown, not 0.
pub type Nutrition = BTreeMap<String, f64>;

/// A value of a nutrition, 0 when unknown.
pub fn val(n: &Nutrition, key: &str) -> f64 {
    n.get(key).copied().unwrap_or(0.0)
}

/// What a package label says per 100 g, in the order labels list it (EU 1169/2011).
pub const LABEL_KEYS: [&str; 8] = [
    "kcal", "fat", "satfat", "carbs", "sugars", "fiber", "protein", "salt",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NutritionSource {
    /// Livsmedelsverket's food database.
    Lmv,
    /// A package label.
    Label,
    /// Counted, but nothing in it (salt water, a spice's pinch).
    Zero,
}

// ------------------------------------------------------------------ drinks: % vol and energy

/// Grams of ethanol per millilitre.
pub const ETHANOL_G_PER_ML: f64 = 0.789;

/// Alcohol in % vol -> grams per 100 ml (drinks count 1 dl as 100 g).
pub fn alcohol_grams(vol: f64) -> f64 {
    (vol * ETHANOL_G_PER_ML * 100.0).round() / 100.0
}

/// Grams of alcohol per 100 g -> % vol (to a tenth).
pub fn alcohol_vol(grams: f64) -> f64 {
    (grams / ETHANOL_G_PER_ML * 10.0).round() / 10.0
}

/// Energy from what gives energy (EU 1169/2011 Annex XIV: fat 9, alcohol 7,
/// carbohydrate and protein 4, fibre 2 kcal per gram).
pub fn energy_from(n: &Nutrition) -> f64 {
    let carbs = n
        .get("carbs")
        .or_else(|| n.get("sugars"))
        .copied()
        .unwrap_or(0.0);
    (9.0 * val(n, "fat")
        + 7.0 * val(n, "alcohol")
        + 4.0 * carbs
        + 4.0 * val(n, "protein")
        + 2.0 * val(n, "fiber"))
    .round()
}

/// What was typed from a package or bottle -> values: the label rows, alcohol from
/// % vol, and the energy worked out when it is left empty but there is alcohol.
/// Sugar without carbohydrate counts as carbohydrate too. `None` without energy.
pub fn label_nutrition(typed: &BTreeMap<String, f64>, vol: Option<f64>) -> Option<Nutrition> {
    let mut raw = Nutrition::new();
    for k in LABEL_KEYS {
        if let Some(v) = typed.get(k) {
            raw.insert(k.into(), *v);
        }
    }
    if let Some(v) = vol.filter(|v| (0.0..=100.0).contains(v)) {
        raw.insert("alcohol".into(), alcohol_grams(v));
    }
    let alcohol = val(&raw, "alcohol") != 0.0;
    if alcohol
        && !raw.contains_key("carbs")
        && let Some(s) = raw.get("sugars").copied()
    {
        raw.insert("carbs".into(), s);
    }
    if !raw.contains_key("kcal") && alcohol {
        raw.insert("kcal".into(), energy_from(&raw));
    }
    let n = clean(&raw);
    n.contains_key("kcal").then_some(n)
}

// ------------------------------------------------------------------ Livsmedelsverket

/// One row of Livsmedelsverket's `…/livsmedel/{nr}/naringsvarden`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LmvValue {
    #[serde(rename = "euroFIRkod")]
    pub euro_fir_kod: String,
    pub enhet: String,
    pub varde: f64,
}

pub const LMV_API: &str = "https://dataportal.livsmedelsverket.se/livsmedel/api/v1";

fn precision4(v: f64) -> f64 {
    if v == 0.0 || !v.is_finite() {
        return v;
    }
    let d = 3 - v.abs().log10().floor() as i32;
    let f = 10f64.powi(d);
    (v * f).round() / f
}

/// Livsmedelsverket's rows for one food -> our values per 100 g (4 significant digits).
pub fn from_lmv(rows: &[LmvValue]) -> Nutrition {
    let mut out = Nutrition::new();
    for r in rows {
        let with_unit = format!("{}:{}", r.euro_fir_kod, r.enhet);
        let key = NUTRIENTS
            .iter()
            .find(|n| n.lmv == with_unit)
            .or_else(|| NUTRIENTS.iter().find(|n| n.lmv == r.euro_fir_kod));
        if let Some(n) = key
            && r.varde.is_finite()
        {
            out.insert(n.key.into(), precision4(r.varde));
        }
    }
    out
}

/// Only known keys with non-negative numbers; at most 100 g of anything in 100 g;
/// kJ from kcal and salt from sodium (and back) when missing.
pub fn clean(v: &Nutrition) -> Nutrition {
    let mut out = Nutrition::new();
    for (k, x) in v {
        let Some(n) = nutrient(k) else { continue };
        if !x.is_finite()
            || *x < 0.0
            || (n.unit == "g" && *x > 100.0)
            || (n.unit == "kcal" && *x > 900.0)
        {
            continue;
        }
        out.insert(k.clone(), *x);
    }
    if let Some(kcal) = out.get("kcal").copied() {
        out.entry("kj".into()).or_insert((kcal * 4.184).round());
    }
    if let Some(salt) = out.get("salt").copied() {
        out.entry("sodium".into()).or_insert((salt * 400.0).round());
    }
    if let Some(sodium) = out.get("sodium").copied() {
        out.entry("salt".into())
            .or_insert((sodium * 2.5 / 1000.0 * 100.0).round() / 100.0);
    }
    out
}

/// `clean` for values from outside (JSON): `None` unless it is an object; values
/// that aren't numbers are dropped.
pub fn clean_json(v: &serde_json::Value) -> Option<Nutrition> {
    let obj = v.as_object()?;
    let raw: Nutrition = obj
        .iter()
        .filter_map(|(k, x)| x.as_f64().map(|f| (k.clone(), f)))
        .collect();
    Some(clean(&raw))
}

// ------------------------------------------------------------------ amounts -> grams

fn mass_g(unit: &str) -> Option<f64> {
    Some(match unit {
        "mg" => 0.001,
        "g" => 1.0,
        "hg" => 100.0,
        "kg" => 1000.0,
        _ => return None,
    })
}

/// Volume units in millilitres: msk 15, tsk 5, krm 1 (Swedish kitchen measures);
/// for drinks a stänk (dash) ≈ 1 ml, a skvätt (splash) ≈ 1 cl.
pub fn volume_ml(unit: &str) -> Option<f64> {
    Some(match unit {
        "krm" | "ml" | "stänk" => 1.0,
        "tsk" => 5.0,
        "msk" => 15.0,
        "cl" | "skvätt" => 10.0,
        "dl" => 100.0,
        "l" => 1000.0,
        _ => return None,
    })
}

pub fn is_mass(unit: &str) -> bool {
    mass_g(unit).is_some()
}

pub fn is_volume(unit: &str) -> bool {
    volume_ml(unit).is_some()
}

/// Units that need a weight of their own: all but g/hg/kg/mg; every volume unit uses "dl".
pub fn weighed_units() -> Vec<&'static str> {
    unit_keys()
        .filter(|u| !is_mass(u) && (*u == "dl" || !is_volume(u)))
        .collect()
}

/// Grams per unit key ("dl" for every volume unit, "st" for a piece …).
pub type Units = BTreeMap<String, f64>;

/// The row of `units` that `unit` needs: "dl" for any volume, "st" when there is no unit.
pub fn unit_row(unit: Option<&str>) -> Option<String> {
    let u = unit.unwrap_or("st");
    if is_mass(u) {
        None
    } else if is_volume(u) {
        Some("dl".into())
    } else {
        Some(u.into())
    }
}

/// How many grams `quantity` `unit` is, or `None` when we don't know what a unit weighs.
pub fn grams_of(quantity: f64, unit: Option<&str>, units: &Units) -> Option<f64> {
    let u = unit.unwrap_or("st");
    if let Some(m) = mass_g(u) {
        return Some(quantity * m);
    }
    let g = units.get(&unit_row(Some(u))?)?;
    Some(match volume_ml(u) {
        Some(ml) => quantity * ml * g / 100.0,
        None => quantity * g,
    })
}

// ------------------------------------------------------------------ the library tree

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct NutritionEntry {
    pub id: Id,
    pub parent_id: Option<Id>,
    pub nutrition: Option<Nutrition>,
    pub nutrition_source: Option<NutritionSource>,
    pub units: Units,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Resolved {
    /// Values per 100 g, or `None` when neither it nor anything above it has any.
    pub nutrition: Option<Nutrition>,
    pub source: Option<NutritionSource>,
    /// The entry the values belong to: itself, or the one above it they come from.
    pub from: Option<Id>,
    /// Grams per unit, its own over those above it.
    pub units: Units,
    /// For each unit, the entry it comes from.
    pub unit_from: BTreeMap<String, Id>,
}

/// The entries of a library by id.
pub fn entries_by_id(entries: &[NutritionEntry]) -> HashMap<Id, NutritionEntry> {
    entries.iter().map(|e| (e.id.clone(), e.clone())).collect()
}

/// An entry's values and units, using the nearest entry above it for whatever it
/// lacks. Grams per dl come from anywhere above (related foods weigh about the
/// same per dl), but a piece or a pack only from the entry whose values are used:
/// Japansk soja gets Soja's, while Vitlök, with values of its own, doesn't count a
/// whole garlic as one of Lök's onions.
pub fn resolve<'a>(id: &str, get: impl Fn(&str) -> Option<&'a NutritionEntry>) -> Resolved {
    let mut out = Resolved::default();
    let mut seen = HashSet::new();
    let mut at = get(id);
    while let Some(g) = at {
        if !seen.insert(g.id.clone()) {
            break;
        }
        let pieces_too = out.from.is_none(); // still at or below the entry the values come from
        if out.from.is_none()
            && let Some(src) = g.nutrition_source
        {
            out.nutrition = if src == NutritionSource::Zero {
                Some(Nutrition::new())
            } else {
                g.nutrition.clone()
            };
            out.source = Some(src);
            out.from = Some(g.id.clone());
        }
        for (u, grams) in &g.units {
            if !out.units.contains_key(u) && (pieces_too || u == "dl") {
                out.units.insert(u.clone(), *grams);
                out.unit_from.insert(u.clone(), g.id.clone());
            }
        }
        at = g.parent_id.as_deref().and_then(&get);
    }
    out
}

/// `grams` of a food with these values per 100 g; 'zero' foods give {} (counted,
/// nothing in them). Adds `freesugar` when the food has energy, so sums of foods
/// (recipes, a day's log) know their free sugar even though no label says it.
pub fn scaled(per100: &Nutrition, grams: f64) -> Nutrition {
    let mut out: Nutrition = per100
        .iter()
        .filter(|(k, _)| *k != "waste")
        .map(|(k, v)| (k.clone(), v * grams / 100.0))
        .collect();
    let free = if val(per100, "kcal") != 0.0 && !per100.contains_key("freesugar") {
        free_sugar(per100)
    } else {
        0.0
    };
    if free > 0.0 {
        out.insert("freesugar".into(), free * grams / 100.0);
    }
    out
}

/// Adds `b` into `a` (a recipe's or a day's sum).
pub fn add_into(a: &mut Nutrition, b: &Nutrition) {
    for (k, v) in b {
        *a.entry(k.clone()).or_insert(0.0) += v;
    }
}

fn group(int: &str, sep: char) -> String {
    let mut out = String::new();
    for (i, c) in int.chars().enumerate() {
        if i > 0 && (int.len() - i).is_multiple_of(3) {
            out.push(sep);
        }
        out.push(c);
    }
    out
}

/// Shown amounts like a label: 2 decimals below 1, 1 below 100, whole from 100
/// ("0,25", "10,1", "226", "1 234").
pub fn fmt_amount(v: f64, lang: Lang) -> String {
    let n = if v >= 100.0 {
        v.round()
    } else if v >= 1.0 {
        (v * 10.0).round() / 10.0
    } else {
        (v * 100.0).round() / 100.0
    };
    let s = super::format::js_number(n);
    let (int, frac) = s
        .split_once('.')
        .map_or((s.as_str(), None), |(a, b)| (a, Some(b)));
    let (sep, dec) = match lang {
        Lang::Sv => ('\u{a0}', ','),
        Lang::En => (',', '.'),
    };
    let int = if int.len() > 3 && !int.starts_with('-') {
        group(int, sep)
    } else {
        int.to_string()
    };
    match frac {
        Some(f) => format!("{int}{dec}{f}"),
        None => int,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct EnergySplit {
    pub protein: f64,
    pub fat: f64,
    pub carbs: f64,
    pub alcohol: f64,
}

/// Energy split as on labels: % of the energy from protein (4 kcal/g), fat (9),
/// carbohydrate (4), and alcohol (7) when there is any.
pub fn energy_split(n: &Nutrition) -> Option<EnergySplit> {
    let (p, f, c, a) = (
        val(n, "protein") * 4.0,
        val(n, "fat") * 9.0,
        val(n, "carbs") * 4.0,
        val(n, "alcohol") * 7.0,
    );
    let total = p + f + c + a;
    (total > 0.0).then(|| EnergySplit {
        protein: p / total * 100.0,
        fat: f / total * 100.0,
        carbs: c / total * 100.0,
        alcohol: a / total * 100.0,
    })
}

/// Builds a nutrition from pairs (tests and data).
pub fn nutrition<const N: usize>(pairs: [(&str, f64); N]) -> Nutrition {
    pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 0.005
    }

    #[test]
    fn maps_livsmedelsverket_codes() {
        let row = |c: &str, u: &str, v: f64| LmvValue {
            euro_fir_kod: c.into(),
            enhet: u.into(),
            varde: v,
        };
        let n = from_lmv(&[
            row("ENERC", "kcal", 40.0),
            row("ENERC", "kJ", 167.0),
            row("PROT", "g", 1.1),
            row("NACL", "g", 0.01),
            row("F18:3", "g", 0.123456),
            row("ASH", "g", 0.5),
        ]);
        assert_eq!(
            n,
            nutrition([
                ("kcal", 40.0),
                ("kj", 167.0),
                ("protein", 1.1),
                ("salt", 0.01),
                ("ala", 0.1235)
            ])
        );
    }

    #[test]
    fn clean_keeps_known_numbers_and_fills_kj_and_sodium() {
        let v = serde_json::json!({ "kcal": 226, "fat": 10.1, "salt": 1, "nonsense": 3, "protein": -1, "carbs": "29" });
        assert_eq!(
            clean_json(&v).unwrap(),
            nutrition([
                ("kcal", 226.0),
                ("kj", 946.0),
                ("fat", 10.1),
                ("salt", 1.0),
                ("sodium", 400.0)
            ])
        );
        assert_eq!(
            clean_json(&serde_json::json!({ "fat": 120, "kcal": 1200 })).unwrap(),
            Nutrition::new()
        );
        assert_eq!(clean_json(&serde_json::json!([1, 2])), None);
    }

    #[test]
    fn drinks() {
        assert!(close(alcohol_grams(40.0), 31.56));
        assert_eq!(alcohol_vol(alcohol_grams(15.0)), 15.0);
        // Midori: 20 % vol, 22,9 g sugar per 100 ml; Alko says 200 kcal
        let n = label_nutrition(&nutrition([("sugars", 22.9)]), Some(20.0)).unwrap();
        assert!(close(n["alcohol"], 15.78));
        assert_eq!(n["carbs"], 22.9);
        assert_eq!(n["kcal"], 202.0);
        assert_eq!(energy_from(&nutrition([("alcohol", 30.0)])), 210.0);
        assert_eq!(
            label_nutrition(&nutrition([("kcal", 230.0), ("sugars", 0.0)]), Some(38.0)).unwrap()["kcal"],
            230.0
        );
        assert_eq!(label_nutrition(&nutrition([("sugars", 10.0)]), None), None);
        assert_eq!(
            label_nutrition(&nutrition([("kcal", 50.0), ("fat", 2.0)]), None),
            Some(nutrition([("kcal", 50.0), ("kj", 209.0), ("fat", 2.0)]))
        );
    }

    #[test]
    fn grams_of_amounts() {
        let units = nutrition([("dl", 60.0), ("st", 110.0), ("klyfta", 5.0)]);
        assert_eq!(grams_of(2.0, Some("hg"), &Units::new()), Some(200.0));
        assert_eq!(grams_of(1.5, Some("kg"), &Units::new()), Some(1500.0));
        assert_eq!(grams_of(3.0, Some("dl"), &units), Some(180.0));
        assert_eq!(grams_of(1.0, Some("msk"), &units), Some(9.0));
        assert_eq!(grams_of(2.0, Some("tsk"), &units), Some(6.0));
        assert_eq!(grams_of(1.0, Some("l"), &units), Some(600.0));
        assert_eq!(grams_of(2.0, None, &units), Some(220.0));
        assert_eq!(grams_of(3.0, Some("klyfta"), &units), Some(15.0));
        assert_eq!(grams_of(1.0, Some("burk"), &units), None);
        assert_eq!(grams_of(1.0, Some("dl"), &Units::new()), None);
        assert_eq!(unit_row(Some("msk")).as_deref(), Some("dl"));
        assert_eq!(unit_row(None).as_deref(), Some("st"));
        assert_eq!(unit_row(Some("g")), None);
        assert_eq!(unit_row(Some("burk")).as_deref(), Some("burk"));
    }

    fn e(
        id: &str,
        parent: Option<&str>,
        nutrition: Option<Nutrition>,
        source: Option<NutritionSource>,
        units: Units,
    ) -> NutritionEntry {
        NutritionEntry {
            id: id.into(),
            parent_id: parent.map(Into::into),
            nutrition,
            nutrition_source: source,
            units,
        }
    }
    fn map(v: Vec<NutritionEntry>) -> HashMap<Id, NutritionEntry> {
        entries_by_id(&v)
    }

    #[test]
    fn resolve_uses_the_nearest_entry_above() {
        let lmv = Some(NutritionSource::Lmv);
        let by_id = map(vec![
            e(
                "1",
                None,
                Some(nutrition([("kcal", 53.0)])),
                lmv,
                nutrition([("dl", 115.0), ("st", 10.0)]),
            ), // Soja
            e("2", Some("1"), None, None, nutrition([("st", 12.0)])), // Japansk soja
            e("3", None, None, Some(NutritionSource::Zero), Units::new()), // Peppar
            e("4", Some("3"), None, None, Units::new()),              // Svartpeppar
            e("5", None, None, None, Units::new()),
        ]);
        let r = resolve("2", |i| by_id.get(i));
        assert_eq!(r.nutrition, Some(nutrition([("kcal", 53.0)])));
        assert_eq!(r.from.as_deref(), Some("1"));
        assert_eq!(r.units, nutrition([("st", 12.0), ("dl", 115.0)]));
        assert_eq!(
            r.unit_from,
            BTreeMap::from([
                ("st".to_string(), "2".to_string()),
                ("dl".to_string(), "1".to_string())
            ])
        );
        let z = resolve("4", |i| by_id.get(i));
        assert_eq!(
            (z.nutrition, z.source, z.from.as_deref()),
            (
                Some(Nutrition::new()),
                Some(NutritionSource::Zero),
                Some("3")
            )
        );
        let none = resolve("5", |i| by_id.get(i));
        assert_eq!((none.nutrition, none.source, none.from), (None, None, None));
        let lp = map(vec![
            e("7", Some("8"), None, None, Units::new()),
            e("8", Some("7"), None, None, Units::new()),
        ]);
        assert_eq!(resolve("7", |i| lp.get(i)).from, None);
    }

    #[test]
    fn takes_grams_per_dl_from_above_but_not_a_piece() {
        let lmv = Some(NutritionSource::Lmv);
        let tree = map(vec![
            e(
                "10",
                None,
                Some(nutrition([("kcal", 39.0)])),
                lmv,
                nutrition([("st", 100.0), ("dl", 60.0)]),
            ), // Lök
            e(
                "11",
                Some("10"),
                Some(nutrition([("kcal", 128.0)])),
                lmv,
                nutrition([("klyfta", 5.0)]),
            ), // Vitlök
            e("12", Some("10"), None, None, nutrition([("st", 15.0)])), // Salladslök
        ]);
        assert_eq!(
            resolve("11", |i| tree.get(i)).units,
            nutrition([("klyfta", 5.0), ("dl", 60.0)])
        );
        assert_eq!(
            resolve("12", |i| tree.get(i)).units,
            nutrition([("st", 15.0), ("dl", 60.0)])
        );
    }

    #[test]
    fn scaled_and_energy_split() {
        assert_eq!(
            scaled(
                &nutrition([("kcal", 40.0), ("protein", 1.1), ("waste", 10.0)]),
                250.0
            ),
            nutrition([("kcal", 100.0), ("protein", 2.75)])
        );
        let s = energy_split(&nutrition([
            ("protein", 4.6),
            ("fat", 10.1),
            ("carbs", 29.1),
        ]))
        .unwrap();
        assert_eq!(
            (s.protein.round(), s.fat.round(), s.carbs.round()),
            (8.0, 40.0, 52.0)
        );
        assert_eq!(energy_split(&Nutrition::new()), None);
        assert_eq!(
            energy_split(&nutrition([("protein", 1.0), ("fat", 1.0)]))
                .unwrap()
                .alcohol,
            0.0
        );
        let m = energy_split(&nutrition([("carbs", 22.9), ("alcohol", 15.78)])).unwrap();
        assert_eq!((m.carbs.round(), m.alcohol.round()), (45.0, 55.0));
        assert_eq!(
            energy_split(&nutrition([("alcohol", 32.0)]))
                .unwrap()
                .alcohol,
            100.0
        );
    }

    #[test]
    fn formats_amounts_like_a_label() {
        assert_eq!(fmt_amount(0.254, Lang::Sv), "0,25");
        assert_eq!(fmt_amount(10.14, Lang::Sv), "10,1");
        assert_eq!(fmt_amount(226.4, Lang::En), "226");
        assert_eq!(fmt_amount(1234.0, Lang::Sv), "1\u{a0}234");
        assert_eq!(fmt_amount(1234.0, Lang::En), "1,234");
    }
}
