//! Shopping list logic: turning recipes (one, or a whole collection) into merged
//! list items, and sorting items into store sections (ported from Food's
//! `src/lib/shopping.ts`). Food's English names (`name_en`) are gone: content is
//! in the user's own language.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};

use super::format::Lang;
use crate::Id;

// ------------------------------------------------------------------ units

/// Units that convert within a family, as a factor of the family's base unit.
fn family(unit: &str) -> Option<(&'static str, f64)> {
    Some(match unit {
        "g" => ("mass", 1.0),
        "hg" => ("mass", 100.0),
        "kg" => ("mass", 1000.0),
        "ml" => ("volume", 1.0),
        "cl" => ("volume", 10.0),
        "dl" => ("volume", 100.0),
        "l" => ("volume", 1000.0),
        "krm" => ("spoon", 1.0),
        "tsk" => ("spoon", 5.0),
        "msk" => ("spoon", 15.0),
        _ => return None,
    })
}

fn factor(unit: Option<&str>) -> f64 {
    unit.and_then(family).map_or(1.0, |(_, f)| f)
}

/// Family key of a unit: "mass", "volume", "spoon", or the unit itself ("st",
/// "burk"; "" for none).
pub fn unit_family(unit: Option<&str>) -> String {
    match unit {
        None | Some("") => String::new(),
        Some(u) => family(u).map_or(u, |(f, _)| f).to_string(),
    }
}

/// Amount in the family's base unit (g, ml, krm); other units unchanged.
pub fn to_base(q: f64, unit: Option<&str>) -> f64 {
    q * factor(unit)
}

pub fn from_base(q: f64, unit: Option<&str>) -> f64 {
    q / factor(unit)
}

/// Of several units in one family, the largest (3 dl + 1 l is shown in l).
fn largest(units: &[String]) -> String {
    let mut best = units[0].clone();
    for u in &units[1..] {
        if factor(Some(u)) > factor(Some(&best)) {
            best = u.clone();
        }
    }
    best
}

/// Things you buy whole (st, burk, påse, no unit …): round up.
fn countable(unit: Option<&str>) -> bool {
    unit.and_then(family).is_none()
}

const EPS: f64 = 1e-6;

fn round3(q: f64) -> f64 {
    (q * 1000.0).round() / 1000.0
}

fn tidy(q: f64, unit: Option<&str>) -> f64 {
    if countable(unit) {
        (q - EPS).ceil()
    } else {
        round3(q)
    }
}

// ------------------------------------------------------------------ merging dishes

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct DishIngredient {
    pub name: String,
    pub quantity_min: Option<f64>,
    pub quantity_max: Option<f64>,
    pub unit: Option<String>,
    /// Store section chosen for this ingredient in the recipe editor.
    pub shop_section: Option<String>,
    /// The ingredient library's section for it: used when nobody has picked one.
    pub library_section: Option<String>,
    /// The library entry it is (a person's usual kind of it is bought instead).
    pub grocery_id: Option<Id>,
}

/// One stored recipe line, as the store reads it.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct RecipeLine {
    #[serde(flatten)]
    pub ingredient: DishIngredient,
    pub position: i64,
    /// The position of the line this one can replace (an alternative).
    pub alternative_of: Option<i64>,
    pub sub_recipe_id: Option<Id>,
    /// The servings of the recipe used as this ingredient.
    pub sub_servings: Option<f64>,
}

/// A line with alternatives: buy one of them (or none), picked on the list.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Choice {
    pub options: Vec<ChoiceOption>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChoiceOption {
    pub line: DishIngredient,
    pub items: Vec<DishIngredient>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Expanded {
    pub items: Vec<DishIngredient>,
    pub choices: Vec<Choice>,
}

fn scale(l: &DishIngredient, f: f64) -> DishIngredient {
    DishIngredient {
        quantity_min: l.quantity_min.map(|n| n * f),
        quantity_max: l.quantity_max.map(|n| n * f),
        ..l.clone()
    }
}

/// A recipe's ingredients as bought: a recipe used as an ingredient is replaced
/// by its own ingredients for that amount (levels down, `lines` per recipe id),
/// and a line with alternatives becomes a choice instead of being bought. Inside
/// a choice, alternatives further down are left out (their main line is bought).
pub fn expand_recipe(lines: &HashMap<Id, Vec<RecipeLine>>, id: &Id) -> Expanded {
    fn one(
        lines: &HashMap<Id, Vec<RecipeLine>>,
        l: &RecipeLine,
        f: f64,
        seen: &HashSet<Id>,
        into: &mut Expanded,
        nested: bool,
    ) {
        match &l.sub_recipe_id {
            Some(sub) if lines.contains_key(sub) && !seen.contains(sub) => {
                // "4 portioner" of a recipe that makes 4: all of it once
                let amount = l.ingredient.quantity_max.or(l.ingredient.quantity_min);
                let part = match (amount, l.sub_servings) {
                    (Some(a), Some(s)) if s != 0.0 => a / s,
                    _ => 1.0,
                };
                let mut seen = seen.clone();
                seen.insert(sub.clone());
                walk(lines, sub, f * part, &seen, nested, into);
            }
            _ => into.items.push(scale(&l.ingredient, f)),
        }
    }
    fn walk(
        lines: &HashMap<Id, Vec<RecipeLine>>,
        rid: &Id,
        f: f64,
        seen: &HashSet<Id>,
        in_choice: bool,
        out: &mut Expanded,
    ) {
        let Some(list) = lines.get(rid) else { return };
        for l in list {
            if let Some(of) = l.alternative_of
                && list.iter().any(|m| m.position == of)
            {
                continue;
            }
            let alts: Vec<&RecipeLine> = list
                .iter()
                .filter(|a| a.alternative_of == Some(l.position))
                .collect();
            if alts.is_empty() || in_choice {
                one(lines, l, f, seen, out, in_choice);
                continue;
            }
            let options = std::iter::once(l)
                .chain(alts)
                .map(|x| {
                    let mut into = Expanded::default();
                    one(lines, x, f, seen, &mut into, true);
                    ChoiceOption {
                        line: scale(&x.ingredient, f),
                        items: into.items,
                    }
                })
                .collect();
            out.choices.push(Choice { options });
        }
    }
    let mut out = Expanded::default();
    walk(
        lines,
        id,
        1.0,
        &HashSet::from([id.clone()]),
        false,
        &mut out,
    );
    out
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Dish {
    /// The recipe's base servings (None/0 = don't scale).
    pub recipe_servings: Option<f64>,
    /// Servings wanted (None = the recipe's).
    pub servings: Option<f64>,
    pub ingredients: Vec<DishIngredient>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ListItem {
    pub name: String,
    pub quantity: Option<f64>,
    pub unit: Option<String>,
    pub section: String,
}

/// Not something you buy: "3 dl vatten", "kallt vatten".
static TAP_WATER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(kallt |varmt |ljummet |kokande |hett )?vatten$").unwrap());
static SPACES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").unwrap());

/// Same thing to buy: "Mjölk " and "mjölk" are one item.
pub fn name_key(name: &str) -> String {
    SPACES
        .replace_all(&name.trim().to_lowercase(), " ")
        .into_owned()
}

fn item_key(name: &str, unit: Option<&str>) -> String {
    format!("{}|{}", name_key(name), unit_family(unit))
}

pub fn scale_factor(recipe_servings: Option<f64>, servings: Option<f64>) -> f64 {
    match (recipe_servings, servings) {
        (Some(r), Some(s)) if r > 0.0 && s > 0.0 => s / r,
        _ => 1.0,
    }
}

/// Every ingredient of every dish, scaled to the entry's servings, merged by name
/// and unit family. Ranges count their upper end (buy enough). Items without an
/// amount ("salt") merge into one line without an amount. `chosen`: sections
/// picked by hand on a list, by `name_key`.
pub fn merge_dishes(dishes: &[Dish], chosen: &HashMap<String, String>) -> Vec<ListItem> {
    struct Acc {
        name: String,
        base: Option<f64>,
        units: Vec<String>,
        section: Option<String>,
        library: Option<String>,
    }
    let mut order: Vec<String> = vec![];
    let mut acc: HashMap<String, Acc> = HashMap::new();
    for dish in dishes {
        let f = scale_factor(dish.recipe_servings, dish.servings);
        for g in &dish.ingredients {
            let name = g.name.trim();
            if name.is_empty() || TAP_WATER.is_match(&name_key(name)) {
                continue;
            }
            let q = g.quantity_max.or(g.quantity_min);
            let key = item_key(name, if q.is_none() { None } else { g.unit.as_deref() });
            let a = acc.entry(key.clone()).or_insert_with(|| {
                order.push(key);
                Acc {
                    name: name.to_string(),
                    base: None,
                    units: vec![],
                    section: None,
                    library: None,
                }
            });
            if a.section.is_none() && is_section(g.shop_section.as_deref()) {
                a.section = g.shop_section.clone();
            }
            if a.library.is_none() && is_section(g.library_section.as_deref()) {
                a.library = g.library_section.clone();
            }
            if let Some(q) = q.filter(|q| *q > 0.0) {
                a.base = Some(a.base.unwrap_or(0.0) + to_base(q * f, g.unit.as_deref()));
                if let Some(u) = &g.unit
                    && !u.is_empty()
                    && !a.units.contains(u)
                {
                    a.units.push(u.clone());
                }
            }
        }
    }
    order
        .iter()
        .map(|k| {
            let a = &acc[k];
            let unit = (!a.units.is_empty()).then(|| largest(&a.units));
            let quantity = a
                .base
                .map(|b| tidy(from_base(b, unit.as_deref()), unit.as_deref()));
            // picked in the recipe, then on a list, then the library's, then guessed
            let section = a
                .section
                .clone()
                .or_else(|| chosen.get(&name_key(&a.name)).cloned())
                .or_else(|| a.library.clone())
                .unwrap_or_else(|| section_of(&a.name).to_string());
            ListItem {
                name: a.name.clone(),
                quantity,
                unit,
                section,
            }
        })
        .collect()
}

// ------------------------------------------------------------------ adding to a list

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ListRow {
    pub id: Id,
    pub name: String,
    pub quantity: Option<f64>,
    pub unit: Option<String>,
    /// Ticked: already in the basket.
    pub checked: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RowUpdate {
    pub id: Id,
    pub quantity: Option<f64>,
    pub unit: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct MergeResult {
    pub update: Vec<RowUpdate>,
    pub add: Vec<ListItem>,
}

/// Adding items (a recipe, a collection) to a list: an item still to buy with the
/// same name and unit family gets the new amount added on top (shown in the
/// larger unit); everything else is a new line. Ticked items are left alone.
pub fn merge_into(existing: &[ListRow], wanted: &[ListItem]) -> MergeResult {
    let mut open: HashMap<String, ListRow> = HashMap::new();
    for e in existing.iter().filter(|e| !e.checked) {
        let unit = if e.quantity.is_none() {
            None
        } else {
            e.unit.as_deref()
        };
        open.insert(item_key(&e.name, unit), e.clone());
    }
    let mut out = MergeResult::default();
    for w in wanted {
        let Some(e) = open.get_mut(&item_key(&w.name, w.unit.as_deref())) else {
            out.add.push(w.clone());
            continue;
        };
        let (Some(eq), Some(wq)) = (e.quantity, w.quantity) else {
            continue;
        }; // "salt" is there already
        let unit = match (&e.unit, &w.unit) {
            (Some(a), Some(b)) => Some(largest(&[a.clone(), b.clone()])),
            (a, b) => a.clone().or_else(|| b.clone()),
        };
        let q = tidy(
            from_base(
                to_base(eq, e.unit.as_deref()) + to_base(wq, w.unit.as_deref()),
                unit.as_deref(),
            ),
            unit.as_deref(),
        );
        e.quantity = Some(q);
        e.unit = unit.clone();
        match out.update.iter_mut().find(|x| x.id == e.id) {
            Some(u) => {
                u.quantity = Some(q);
                u.unit = unit;
            }
            None => out.update.push(RowUpdate {
                id: e.id.clone(),
                quantity: Some(q),
                unit,
            }),
        }
    }
    out
}

// ------------------------------------------------------------------ changing an amount by hand

/// A sensible − / + step for an amount: 10 or 50 g, ½ dl, 1 st …
pub fn step_for(unit: Option<&str>, q: Option<f64>) -> f64 {
    match unit {
        Some("g" | "ml") => {
            if q.is_some_and(|q| q < 100.0) {
                10.0
            } else {
                50.0
            }
        }
        Some("kg" | "l" | "dl" | "tsk" | "msk") => 0.5,
        Some("cl") => 5.0,
        _ => 1.0,
    }
}

/// Changing the unit keeps the amount when it can: 7 dl -> 0.7 l; 2 st -> 2 burk.
pub fn convert_amount(q: Option<f64>, from: Option<&str>, to: Option<&str>) -> Option<f64> {
    match (q, from, to) {
        (Some(q), Some(f), Some(t))
            if !f.is_empty() && !t.is_empty() && unit_family(from) == unit_family(to) =>
        {
            Some(round3(from_base(to_base(q, from), to)))
        }
        _ => q,
    }
}

// ------------------------------------------------------------------ store sections

/// Store sections in walking order: (stored key, English label).
pub const SECTIONS: &[(&str, &str)] = &[
    ("Frukt & grönt", "Fruit & veg"),
    ("Bröd", "Bread"),
    ("Kött & fisk", "Meat & fish"),
    ("Mejeri & ägg", "Dairy & eggs"),
    ("Ost", "Cheese"),
    ("Frys", "Frozen"),
    ("Skafferi", "Pantry"),
    ("Kryddor", "Spices"),
    ("Dryck", "Drinks"),
    ("Hushåll", "Household"),
    ("Övrigt", "Other"),
];
pub const OTHER: &str = "Övrigt";

// First match wins, so specific words come before general ones ("kokosmjölk" is
// pantry, "mjölk" is dairy, "osaltat smör" is not salt). Patterns run on the
// lower-case name. `<` starts a word, `>` ends one (Food used a lookahead; a
// consuming match is the same for "does it match").
fn rx(s: &str) -> Regex {
    const B: &str = "(?:^|[^a-zåäöéè])";
    const E: &str = "(?:$|[^a-zåäöéè])";
    Regex::new(&s.replace('<', B).replace('>', E)).unwrap()
}

static RULES: LazyLock<Vec<(&'static str, Regex)>> = LazyLock::new(|| {
    vec![
        ("Frys", rx("fryst|<frys|<glass>")),
        (
            "Frukt & grönt",
            rx(
                "färsk(a)? (basilika|timjan|rosmarin|oregano|koriander|persilja|dill|mynta|ingefära|chili)",
            ),
        ),
        (
            "Skafferi",
            rx(
                "kokosmjölk|kokosgrädde|krossade tomater|tomatpuré|passerade tomater|soltorkade|tomatsås|buljong|fond>|kikärt|linser|<bönor|svarta bönor|kidneybönor|vita bönor|pasta|spaghetti|tagliatelle|penne|lasagneplattor|nudlar|<ris>|jasminris|basmatiris|fullkornsris|arborio|risotto|makaroner|couscous|bulgur|quinoa|mjöl>|vetemjöl|majsstärkelse|maizena|socker|sirap|honung|olja>|olivolja|vinäger|soja|sambal|sriracha|ketchup|senap|majonnäs|sweet chili|currypasta|curry pasta|tacosås|tacoskal|sås>|såspulver|<sylt|sylt>|pesto|salsa|dressing|bearnaise|gochujang|goshujang|teriyaki|<soya|jalapeño|karamellfärg|tortilla|konserv|nötter|mandel|cashew|jordnöt|valnöt|pinjenöt|russin|havregryn|müsli|flingor|bakpulver|bikarbonat|jäst>|kakao|choklad|kaffe|<te>|ströbröd|panko|oliver|kapris|fisksås|ostronsås|hoisin|sesamfrön|<frön|fröer|kokos|gelatin|<buljong",
            ),
        ),
        (
            "Kryddor",
            rx(
                "salt>|peppar|paprikapulver|chilipulver|chili ?fl|chilli ?fl|spiskummin|kummin|kanel|kardemumma|ingefärapulver|malen ingefära|gurkmeja|curry|oregano|timjan|rosmarin|torkad|lagerblad|muskot|nejlika|garam masala|krydd|vitlökspulver|lökpulver|chipotle|cayenne|saffran|vanilj",
            ),
        ),
        (
            "Ost",
            rx(
                "ost>|parmesan|mozzarella|cheddar|<feta>|halloumi|ricotta|mascarpone|gorgonzola|chèvre|brie>|burrata|philadelphia|pecorino|grana padano",
            ),
        ),
        (
            "Mejeri & ägg",
            rx(
                "mjölk|grädde|cr[eèé]+me fra[iî]che|chreme fra[iî]che|gräddfil|filmjölk|yoghurt|kvarg|<keso|smör|margarin|<ägg|äggula|äggvita|cream cheese|kesella|turkisk",
            ),
        ),
        (
            "Kött & fisk",
            rx(
                "kött|färs>|fläsk|bacon|skinka|korv|kyckling|kalkon|biff|entrecote|oxfilé|filé|lamm|<anka|ankbröst|chorizo|salami|prosciutto|pancetta|<lax|torsk|<sej>|fisk|räkor|<räka|tonfisk|musslor|kräftor|scampi|kassler|karré|revben|högrev|<bog>|lever>",
            ),
        ),
        (
            "Bröd",
            rx("bröd|baguette|fralla|frallor|<bulle|<bullar|naan|ciabatta|knäcke|wraps|surdeg"),
        ),
        (
            "Frukt & grönt",
            rx(
                "lök|purjo|morot|morötter|potatis|tomat|gurka|paprik|chili|sallad|spenat|ruccola|grönkål|kål>|broccoli|blomkål|zucchini|squash|aubergine|svamp|champinjon|kantarell|selleri|palsternacka|rödbet|majs|ärtor|<ärt|sockerärt|haricots|avokado|citron|lime|apelsin|äpple|päron|banan|bär>|jordgubb|hallon|blåbär|mango|ananas|vindruv|melon|granatäpple|ingefära|koriander|persilja|<dill|basilika|mynta|örter|groddar|rädis|fänkål|kronärtskocka|sparris|pak choi|rödkål|vitkål|gräslök|<kiwi|<lime|clementin|nektarin|<plommon|persika|rabarber|<bladselleri",
            ),
        ),
        (
            "Dryck",
            rx("juice|läsk|<vin>|rödvin|vitvin|<öl>|mineralvatten|kolsyrat vatten|cider|<saft"),
        ),
        (
            "Hushåll",
            rx(
                "bakplåtspapper|folie|hushållspapper|diskmedel|tvättmedel|servetter|toapapper|fryspåsar",
            ),
        ),
    ]
});

/// Store section for a Swedish item name, "Övrigt" when nothing matches.
pub fn section_of(name: &str) -> &'static str {
    let n = name_key(name);
    RULES
        .iter()
        .find(|(_, re)| re.is_match(&n))
        .map_or(OTHER, |(s, _)| s)
}

/// The section picked by hand for this name (key: `name_key`), else the keyword map.
pub fn section_for(name: &str, chosen: &HashMap<String, String>) -> String {
    chosen
        .get(&name_key(name))
        .cloned()
        .unwrap_or_else(|| section_of(name).to_string())
}

pub fn is_section(s: Option<&str>) -> bool {
    s.is_some_and(|s| SECTIONS.iter().any(|(k, _)| *k == s))
}

pub fn section_label(key: &str, lang: Lang) -> &str {
    match lang {
        Lang::Sv => key,
        Lang::En => SECTIONS
            .iter()
            .find(|(k, _)| *k == key)
            .map_or(key, |(_, en)| en),
    }
}

/// A section's name in the language shown.
pub fn section_name(key: &str) -> &str {
    section_label(key, super::format::lang())
}

pub fn section_order(key: Option<&str>) -> usize {
    SECTIONS
        .iter()
        .position(|(k, _)| Some(*k) == key)
        .unwrap_or(SECTIONS.len() - 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

    fn ing(name: &str, q: Option<f64>, unit: Option<&str>, max: Option<f64>) -> DishIngredient {
        DishIngredient {
            name: name.into(),
            quantity_min: q,
            quantity_max: max,
            unit: unit.map(Into::into),
            ..Default::default()
        }
    }
    fn i(name: &str, q: f64, unit: &str) -> DishIngredient {
        ing(name, Some(q), Some(unit), None)
    }
    fn item(name: &str, q: Option<f64>, unit: Option<&str>, section: &str) -> ListItem {
        ListItem {
            name: name.into(),
            quantity: q,
            unit: unit.map(Into::into),
            section: section.into(),
        }
    }
    fn dish(ingredients: Vec<DishIngredient>) -> Dish {
        Dish {
            recipe_servings: Some(4.0),
            servings: Some(4.0),
            ingredients,
        }
    }
    fn merge(dishes: &[Dish]) -> Vec<ListItem> {
        merge_dishes(dishes, &HashMap::new())
    }
    fn qu(items: &[ListItem]) -> Vec<String> {
        items
            .iter()
            .map(|i| {
                format!(
                    "{} {}",
                    i.quantity
                        .map_or("null".into(), crate::food::format::js_number),
                    i.unit.as_deref().unwrap_or("null")
                )
            })
            .collect()
    }

    #[test]
    fn scales_by_entry_servings_over_recipe_servings() {
        assert_eq!(scale_factor(Some(4.0), Some(2.0)), 0.5);
        assert_eq!(scale_factor(Some(4.0), Some(6.0)), 1.5);
        assert_eq!(scale_factor(None, Some(2.0)), 1.0);
        assert_eq!(scale_factor(Some(4.0), None), 1.0);
        assert_eq!(scale_factor(Some(0.0), Some(3.0)), 1.0);
    }

    #[test]
    fn scales_the_amounts_on_the_list() {
        let items = merge(&[Dish {
            recipe_servings: Some(4.0),
            servings: Some(2.0),
            ingredients: vec![i("Mjölk", 5.0, "dl"), i("Smör", 50.0, "g")],
        }]);
        assert_eq!(
            items,
            vec![
                item("Mjölk", Some(2.5), Some("dl"), "Mejeri & ägg"),
                item("Smör", Some(25.0), Some("g"), "Mejeri & ägg")
            ]
        );
    }

    #[test]
    fn rounds_things_bought_whole_up() {
        let l = merge(&[Dish {
            recipe_servings: Some(4.0),
            servings: Some(3.0),
            ingredients: vec![ing("Gul lök", Some(1.0), None, None)],
        }]);
        assert_eq!(l[0].quantity, Some(1.0));
        let b = merge(&[Dish {
            recipe_servings: Some(2.0),
            servings: Some(3.0),
            ingredients: vec![i("Krossade tomater", 1.0, "burk")],
        }]);
        assert_eq!(b[0].quantity, Some(2.0));
    }

    #[test]
    fn uses_the_upper_end_of_a_range() {
        let l = merge(&[dish(vec![ing(
            "Laxfilé",
            Some(400.0),
            Some("g"),
            Some(500.0),
        )])]);
        assert_eq!(l[0].quantity, Some(500.0));
    }

    #[test]
    fn merges_same_name_and_unit_ignoring_case() {
        let items = merge(&[
            dish(vec![i("Mjölk", 3.0, "dl")]),
            dish(vec![i("mjölk ", 2.0, "dl")]),
        ]);
        assert_eq!(
            items,
            vec![item("Mjölk", Some(5.0), Some("dl"), "Mejeri & ägg")]
        );
    }

    #[test]
    fn converts_within_families_and_shows_the_largest_unit() {
        let m = merge(&[
            dish(vec![i("Nötfärs", 500.0, "g")]),
            dish(vec![i("Nötfärs", 1.0, "kg")]),
            dish(vec![i("Nötfärs", 2.0, "hg")]),
        ]);
        assert_eq!(
            m,
            vec![item("Nötfärs", Some(1.7), Some("kg"), "Kött & fisk")]
        );
        let v = merge(&[
            dish(vec![i("Grädde", 3.0, "dl")]),
            dish(vec![i("Grädde", 1.0, "l")]),
            dish(vec![i("Grädde", 50.0, "ml")]),
            dish(vec![i("Grädde", 5.0, "cl")]),
        ]);
        assert_eq!(
            v,
            vec![item("Grädde", Some(1.4), Some("l"), "Mejeri & ägg")]
        );
        let s = merge(&[
            dish(vec![i("Spiskummin", 1.0, "msk")]),
            dish(vec![i("Spiskummin", 3.0, "tsk")]),
        ]);
        assert_eq!(
            s,
            vec![item("Spiskummin", Some(2.0), Some("msk"), "Kryddor")]
        );
        let k = merge(&[
            dish(vec![i("Kanel", 2.0, "krm")]),
            dish(vec![i("Kanel", 1.0, "tsk")]),
        ]);
        assert_eq!(
            (k[0].quantity, k[0].unit.as_deref()),
            (Some(1.4), Some("tsk"))
        );
    }

    #[test]
    fn keeps_unit_families_apart() {
        assert_eq!(
            qu(&merge(&[
                dish(vec![i("Smör", 2.0, "msk")]),
                dish(vec![i("Smör", 100.0, "g")])
            ])),
            vec!["2 msk", "100 g"]
        );
        let v = merge(&[
            dish(vec![i("Vitlök", 2.0, "klyfta")]),
            dish(vec![i("Vitlök", 3.0, "klyfta")]),
            dish(vec![ing("Vitlök", Some(1.0), None, None)]),
        ]);
        assert_eq!(qu(&v), vec!["5 klyfta", "1 null"]);
    }

    #[test]
    fn one_line_without_an_amount_for_to_taste() {
        let items = merge(&[
            dish(vec![ing("Salt", None, None, None)]),
            dish(vec![ing("salt", None, None, None)]),
        ]);
        assert_eq!(items, vec![item("Salt", None, None, "Kryddor")]);
    }

    #[test]
    fn leaves_tap_water_and_empty_dishes_off() {
        assert_eq!(
            merge(&[dish(vec![
                i("Vatten", 3.0, "dl"),
                i("Kallt vatten", 1.0, "dl")
            ])]),
            vec![]
        );
        assert_eq!(merge(&[Dish::default()]), vec![]);
    }

    fn row(id: &str, name: &str, q: Option<f64>, unit: Option<&str>, checked: bool) -> ListRow {
        ListRow {
            id: id.into(),
            name: name.into(),
            quantity: q,
            unit: unit.map(Into::into),
            checked,
        }
    }
    fn want(name: &str, q: Option<f64>, unit: Option<&str>) -> ListItem {
        item(name, q, unit, section_of(name))
    }

    #[test]
    fn adding_to_a_list() {
        assert_eq!(
            merge_into(
                &[row("1", "Kaffe", None, None, false)],
                &[want("Mjölk", Some(3.0), Some("dl"))]
            ),
            MergeResult {
                update: vec![],
                add: vec![want("Mjölk", Some(3.0), Some("dl"))]
            }
        );
        assert_eq!(
            merge_into(
                &[row("1", "mjölk", Some(3.0), Some("dl"), false)],
                &[want("Mjölk", Some(1.0), Some("l"))]
            ),
            MergeResult {
                update: vec![RowUpdate {
                    id: "1".into(),
                    quantity: Some(1.3),
                    unit: Some("l".into())
                }],
                add: vec![]
            }
        );
        assert_eq!(
            merge_into(
                &[row("1", "Mjölk", Some(3.0), Some("dl"), true)],
                &[want("Mjölk", Some(2.0), Some("dl"))]
            )
            .add,
            vec![want("Mjölk", Some(2.0), Some("dl"))]
        );
        assert_eq!(
            merge_into(
                &[row("1", "Salt", None, None, false)],
                &[want("Salt", None, None)]
            ),
            MergeResult::default()
        );
        let r = merge_into(
            &[row("1", "Gul lök", Some(1.0), None, false)],
            &[
                want("Gul lök", Some(2.0), None),
                want("gul lök", Some(1.0), None),
            ],
        );
        assert_eq!(
            r.update,
            vec![RowUpdate {
                id: "1".into(),
                quantity: Some(4.0),
                unit: None
            }]
        );
        assert_eq!(
            merge_into(
                &[row("1", "Smör", Some(50.0), Some("g"), false)],
                &[want("Smör", Some(2.0), Some("msk"))]
            )
            .add,
            vec![want("Smör", Some(2.0), Some("msk"))]
        );
    }

    #[test]
    fn sections_chosen_in_the_recipe_win() {
        let mut x = i("Kokosmjölk", 1.0, "burk");
        x.shop_section = Some("Frys".into());
        let chosen = HashMap::from([("kokosmjölk".to_string(), "Övrigt".to_string())]);
        assert_eq!(merge_dishes(&[dish(vec![x])], &chosen)[0].section, "Frys");
        let mut y = i("Mjölk", 1.0, "l");
        y.shop_section = Some("Nope".into());
        assert_eq!(merge(&[dish(vec![y])])[0].section, "Mejeri & ägg");
    }

    #[test]
    fn store_sections() {
        for (name, section) in [
            ("Mjölk", "Mejeri & ägg"),
            ("Kokosmjölk", "Skafferi"),
            ("Vetemjöl", "Skafferi"),
            ("Osaltat smör", "Mejeri & ägg"),
            ("Flingsalt", "Kryddor"),
            ("Riven ost", "Ost"),
            ("Parmesan", "Ost"),
            ("Rostbiff", "Kött & fisk"),
            ("Kycklingfilé", "Kött & fisk"),
            ("Laxfilé", "Kött & fisk"),
            ("Gul lök", "Frukt & grönt"),
            ("Vitlökspulver", "Kryddor"),
            ("Paprikapulver", "Kryddor"),
            ("Röd paprika", "Frukt & grönt"),
            ("Färsk basilika", "Frukt & grönt"),
            ("Torkad basilika", "Kryddor"),
            ("Krossade tomater", "Skafferi"),
            ("Körsbärstomater", "Frukt & grönt"),
            ("Frysta ärtor", "Frys"),
            ("Kikärtor", "Skafferi"),
            ("Jasminris", "Skafferi"),
            ("Torrt ris", "Skafferi"),
            ("Grisfilé", "Kött & fisk"),
            ("Hamburgerbröd", "Bröd"),
            ("Ströbröd", "Skafferi"),
            ("Ägg", "Mejeri & ägg"),
            ("Rödvin", "Dryck"),
            ("Bakplåtspapper", "Hushåll"),
            ("Smör till sparris", "Mejeri & ägg"),
            ("Sparris", "Frukt & grönt"),
            ("Lätt créme fraîche", "Mejeri & ägg"),
            ("Lingonsylt", "Skafferi"),
            ("Chilisås", "Skafferi"),
            ("Röda paprikor", "Frukt & grönt"),
            ("Burrata", "Ost"),
            ("Något helt okänt", "Övrigt"),
        ] {
            assert_eq!(section_of(name), section, "{name}");
        }
        assert_eq!(unit_family(Some("hg")), "mass");
        assert_eq!(unit_family(Some("cl")), "volume");
        assert_eq!(unit_family(Some("krm")), "spoon");
        assert_eq!(unit_family(Some("burk")), "burk");
        assert_eq!(unit_family(None), "");
    }

    #[test]
    fn sections_picked_by_hand() {
        let chosen = HashMap::from([("kokosmjölk".to_string(), "Mejeri & ägg".to_string())]);
        assert_eq!(section_for("Kokosmjölk", &chosen), "Mejeri & ägg");
        assert_eq!(section_for("Mjölk", &chosen), "Mejeri & ägg");
        assert_eq!(section_for("Pasta", &chosen), "Skafferi");
        let d = Dish {
            ingredients: vec![i("Kokosmjölk", 1.0, "burk")],
            ..Default::default()
        };
        assert_eq!(merge_dishes(&[d], &chosen)[0].section, "Mejeri & ägg");
        assert!(is_section(Some("Övrigt")));
        assert!(!is_section(Some("Godis")));
    }

    #[test]
    fn steps_and_converts_sensibly() {
        assert_eq!(step_for(Some("g"), Some(50.0)), 10.0);
        assert_eq!(step_for(Some("g"), Some(400.0)), 50.0);
        assert_eq!(step_for(Some("dl"), Some(3.0)), 0.5);
        assert_eq!(step_for(None, Some(2.0)), 1.0);
        assert_eq!(convert_amount(Some(7.0), Some("dl"), Some("l")), Some(0.7));
        assert_eq!(
            convert_amount(Some(1.0), Some("msk"), Some("tsk")),
            Some(3.0)
        );
        assert_eq!(
            convert_amount(Some(2.0), Some("st"), Some("burk")),
            Some(2.0)
        );
        assert_eq!(
            convert_amount(Some(300.0), Some("g"), Some("dl")),
            Some(300.0)
        );
    }

    #[test]
    fn library_sections() {
        let d = |shop: Option<&str>, lib: Option<&str>| Dish {
            ingredients: vec![DishIngredient {
                shop_section: shop.map(Into::into),
                library_section: lib.map(Into::into),
                ..i("Tonfisk", 1.0, "burk")
            }],
            ..Default::default()
        };
        assert_eq!(merge(&[d(None, Some("Skafferi"))])[0].section, "Skafferi");
        let chosen = HashMap::from([("tonfisk".to_string(), "Frys".to_string())]);
        assert_eq!(
            merge_dishes(&[d(None, Some("Skafferi"))], &chosen)[0].section,
            "Frys"
        );
        assert_eq!(
            merge(&[d(Some("Övrigt"), Some("Skafferi"))])[0].section,
            "Övrigt"
        );
        assert_eq!(merge(&[d(None, None)])[0].section, "Kött & fisk");
    }

    fn line(
        position: i64,
        name: &str,
        q: Option<f64>,
        unit: Option<&str>,
        alternative_of: Option<i64>,
        sub: Option<&str>,
        sub_servings: Option<f64>,
    ) -> RecipeLine {
        RecipeLine {
            ingredient: ing(name, q, unit, None),
            position,
            alternative_of,
            sub_recipe_id: sub.map(Into::into),
            sub_servings,
        }
    }
    fn names(items: &[DishIngredient]) -> Vec<&str> {
        items.iter().map(|i| i.name.as_str()).collect()
    }

    #[test]
    fn alternatives_become_a_choice() {
        let lines = HashMap::from([(
            "1".to_string(),
            vec![
                line(0, "Mjöl", Some(5.0), Some("dl"), None, None, None),
                line(1, "Torrjäst", Some(3.5), Some("g"), None, None, None),
                line(2, "Jäst", Some(12.5), Some("g"), Some(1), None, None),
                line(3, "Salt", Some(1.0), Some("tsk"), None, None, None),
            ],
        )]);
        let r = expand_recipe(&lines, &"1".into());
        assert_eq!(names(&r.items), vec!["Mjöl", "Salt"]);
        assert_eq!(r.choices.len(), 1);
        let opts: Vec<_> = r.choices[0]
            .options
            .iter()
            .map(|o| (o.line.name.as_str(), names(&o.items)))
            .collect();
        assert_eq!(
            opts,
            vec![("Torrjäst", vec!["Torrjäst"]), ("Jäst", vec!["Jäst"])]
        );
    }

    #[test]
    fn choices_inside_a_sub_recipe_are_scaled() {
        let lines = HashMap::from([
            (
                "1".to_string(),
                vec![line(0, "Sås", Some(2.0), None, None, Some("2"), Some(4.0))],
            ),
            (
                "2".to_string(),
                vec![
                    line(0, "Grädde", Some(4.0), Some("dl"), None, None, None),
                    line(
                        1,
                        "Kokosmjölk",
                        Some(2.0),
                        Some("burk"),
                        Some(0),
                        None,
                        None,
                    ),
                    line(2, "Lök", Some(1.0), None, None, None, None),
                ],
            ),
        ]);
        let r = expand_recipe(&lines, &"1".into());
        let items: Vec<_> = r
            .items
            .iter()
            .map(|i| (i.name.as_str(), i.quantity_min))
            .collect();
        assert_eq!(items, vec![("Lök", Some(0.5))]);
        let opts: Vec<_> = r.choices[0]
            .options
            .iter()
            .map(|o| (o.line.name.as_str(), o.line.quantity_min))
            .collect();
        assert_eq!(opts, vec![("Grädde", Some(2.0)), ("Kokosmjölk", Some(1.0))]);
    }

    #[test]
    fn a_recipe_as_an_option_brings_only_its_main_lines() {
        let lines = HashMap::from([
            (
                "1".to_string(),
                vec![
                    line(0, "Ris", Some(3.0), Some("dl"), None, None, None),
                    line(
                        1,
                        "Pannbröd",
                        Some(4.0),
                        None,
                        Some(0),
                        Some("2"),
                        Some(4.0),
                    ),
                ],
            ),
            (
                "2".to_string(),
                vec![
                    line(0, "Mjöl", Some(6.0), Some("dl"), None, None, None),
                    line(1, "Vatten", Some(3.0), Some("dl"), None, None, None),
                    line(2, "Jäst", Some(25.0), Some("g"), None, None, None),
                    line(3, "Torrjäst", Some(7.0), Some("g"), Some(2), None, None),
                ],
            ),
        ]);
        let r = expand_recipe(&lines, &"1".into());
        assert_eq!(r.items, vec![]);
        assert_eq!(
            names(&r.choices[0].options[1].items),
            vec!["Mjöl", "Vatten", "Jäst"]
        );
    }
}
