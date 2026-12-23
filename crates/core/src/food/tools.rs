//! Redskap: the tools a recipe needs (knives, pans, tins, machines, the grill, bar
//! tools and glasses), a library like the ingredients. Steps can refer to them
//! like ingredients: "Lägg på {Grillplanka|plankorna}". Ported from Food's
//! `src/lib/tools.ts`; drinks (`drinks.ts`) are here too.

use serde::{Deserialize, Serialize};

use super::format::js_number;
use crate::Id;

/// Tool types: (key, Swedish name), in the order they are listed.
pub const TOOL_TYPES: &[(&str, &str)] = &[
    ("knives", "Knivar och skärbrädor"),
    ("pans", "Kastruller, pannor och grytor"),
    ("oven", "Formar och plåtar"),
    ("utensils", "Köksredskap"),
    ("bowls", "Skålar och mått"),
    ("machines", "Maskiner"),
    ("grill", "Grill och ute"),
    ("bar", "Bar"),
    ("glasses", "Glas och servering"),
    ("other", "Övrigt"),
];

/// A type's name in the language shown.
pub fn tool_type_name(key: &str) -> &'static str {
    let en = match key {
        "knives" => "Knives and boards",
        "pans" => "Pots and pans",
        "oven" => "Tins and trays",
        "utensils" => "Utensils",
        "bowls" => "Bowls and measures",
        "machines" => "Appliances",
        "grill" => "Grill and outdoors",
        "bar" => "Bar",
        "glasses" => "Glasses and serving",
        _ => "Other",
    };
    super::format::say(tool_type_of(Some(key)).1, en)
}

pub fn is_tool_type(v: &str) -> bool {
    TOOL_TYPES.iter().any(|(k, _)| *k == v)
}

/// The type for a key, "other" when unknown.
pub fn tool_type_of(key: Option<&str>) -> (&'static str, &'static str) {
    *TOOL_TYPES
        .iter()
        .find(|(k, _)| Some(*k) == key)
        .unwrap_or(TOOL_TYPES.last().unwrap())
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tool {
    pub id: Id,
    pub name: String,
    pub tool_type: String,
    pub note: Option<String>,
}

/// A tool on a recipe: "Grillplanka ×2".
pub fn tool_line(name: &str, quantity: Option<f64>) -> String {
    match quantity {
        Some(q) if q != 0.0 && q != 1.0 => format!(
            "{name} ×{}",
            match super::format::lang() {
                super::format::Lang::Sv => js_number(q).replace('.', ","),
                super::format::Lang::En => js_number(q),
            }
        ),
        _ => name.to_string(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RecipeKind {
    Food,
    Drink,
}

/// The categories that make a recipe a drink (it keeps drinks out of meal suggestions).
pub const DRINK_TAGS: &[&str] = &[
    "Drinkar",
    "Alkoholfritt",
    "Smoothies",
    "Kaffe & te",
    "Drinks",
    "Cocktails",
    "Coffee & tea",
];

pub fn kind_of_tags<S: AsRef<str>>(tags: &[S]) -> RecipeKind {
    if tags.iter().any(|t| DRINK_TAGS.contains(&t.as_ref())) {
        RecipeKind::Drink
    } else {
        RecipeKind::Food
    }
}

/// A Swedish standard glass ("standardglas") is 12 g of alcohol.
pub const STANDARD_GLASS_G: f64 = 12.0;

pub fn standard_glasses(alcohol_g: f64) -> f64 {
    alcohol_g / STANDARD_GLASS_G
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_a_tool_with_how_many() {
        assert_eq!(tool_line("Grillplanka", Some(2.0)), "Grillplanka ×2");
        assert_eq!(tool_line("Springform", None), "Springform");
        assert_eq!(tool_line("Glas", Some(1.5)), "Glas ×1,5");
        assert_eq!(tool_type_of(Some("nope")).0, "other");
    }

    #[test]
    fn makes_a_recipe_a_drink_by_its_categories() {
        assert_eq!(kind_of_tags(&["Drinkar"]), RecipeKind::Drink);
        assert_eq!(kind_of_tags(&["Middag", "Smoothies"]), RecipeKind::Drink);
        assert_eq!(kind_of_tags(&["Middag"]), RecipeKind::Food);
        assert_eq!(standard_glasses(24.0), 2.0);
    }
}
