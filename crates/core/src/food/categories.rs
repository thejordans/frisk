//! What kind of food a library entry is ("Typ av mat"): the top level of the
//! ingredient library and the first thing the ingredient sheet asks. Named after
//! Livsmedelsverket's main groups, merged into fewer, familiar ones. Each gives the
//! entry's default Balans group and whether it has a colour (plants). Ported from
//! Food's `src/lib/categories.ts` (Food's ARCHITECTURE, "Ingredient categories").

use serde::Serialize;

use super::balance::Group;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ColorNeed {
    /// Vegetables, roots, fruit.
    Required,
    Optional,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Category {
    pub key: &'static str,
    pub name: &'static str,
    /// The Balans group an entry gets unless it says otherwise.
    pub group: Option<Group>,
    pub color: Option<ColorNeed>,
    /// The store section a new entry in it probably belongs to.
    pub section: &'static str,
}

const fn c(
    key: &'static str,
    name: &'static str,
    group: Option<Group>,
    color: Option<ColorNeed>,
    section: &'static str,
) -> Category {
    Category {
        key,
        name,
        group,
        color,
        section,
    }
}

use ColorNeed::*;
use Group as G;

pub const CATEGORIES: &[Category] = &[
    c(
        "veg",
        "Grönsaker",
        Some(G::Veg),
        Some(Required),
        "Frukt & grönt",
    ),
    c(
        "root",
        "Rotfrukter",
        Some(G::Veg),
        Some(Required),
        "Frukt & grönt",
    ),
    c("potato", "Potatis", Some(G::Potato), None, "Frukt & grönt"),
    c(
        "fruit",
        "Frukt och bär",
        Some(G::Fruit),
        Some(Required),
        "Frukt & grönt",
    ),
    c(
        "legumes",
        "Baljväxter",
        Some(G::Legumes),
        Some(Optional),
        "Skafferi",
    ),
    c("nuts", "Nötter och frön", Some(G::Nuts), None, "Skafferi"),
    c(
        "grains",
        "Pasta, ris och gryn",
        Some(G::Grain),
        None,
        "Skafferi",
    ),
    c("bread", "Bröd", Some(G::Grain), None, "Bröd"),
    c("baking", "Mjöl och bakning", None, None, "Skafferi"),
    c("meat", "Kött", Some(G::RedMeat), None, "Kött & fisk"),
    c("poultry", "Fågel", Some(G::Poultry), None, "Kött & fisk"),
    c(
        "processed",
        "Chark och korv",
        Some(G::ProcessedMeat),
        None,
        "Kött & fisk",
    ),
    c(
        "fish",
        "Fisk och skaldjur",
        Some(G::Fish),
        None,
        "Kött & fisk",
    ),
    c(
        "dairy",
        "Mjölk, grädde och fil",
        Some(G::Dairy),
        None,
        "Mejeri & ägg",
    ),
    c("cheese", "Ost", Some(G::Dairy), None, "Ost"),
    c("egg", "Ägg", Some(G::Egg), None, "Mejeri & ägg"),
    c("plant_based", "Växtbaserat", None, None, "Skafferi"),
    c("fat", "Fett och olja", Some(G::Fat), None, "Skafferi"),
    c("sauce", "Såser och smaksättare", None, None, "Skafferi"),
    c(
        "spice",
        "Kryddor och örter",
        Some(G::Herb),
        Some(Optional),
        "Kryddor",
    ),
    c("stock", "Buljong och fond", None, None, "Skafferi"),
    c(
        "sweet",
        "Socker, sylt och sött",
        Some(G::Sweets),
        None,
        "Skafferi",
    ),
    c("snack", "Snacks", Some(G::Snack), None, "Skafferi"),
    c("drink", "Drycker", Some(G::Drink), None, "Övrigt"),
    c("other", "Övrigt", None, None, "Övrigt"),
];

/// The category for a key, "other" when unknown.
pub fn category_of(key: Option<&str>) -> &'static Category {
    CATEGORIES
        .iter()
        .find(|c| Some(c.key) == key)
        .unwrap_or(CATEGORIES.last().unwrap())
}

impl Category {
    /// Its name in the language shown.
    pub fn shown(&self) -> &'static str {
        let en = match self.key {
            "veg" => "Vegetables",
            "root" => "Root vegetables",
            "potato" => "Potatoes",
            "fruit" => "Fruit and berries",
            "legumes" => "Legumes",
            "nuts" => "Nuts and seeds",
            "grains" => "Pasta, rice and grains",
            "bread" => "Bread",
            "baking" => "Flour and baking",
            "meat" => "Meat",
            "poultry" => "Poultry",
            "processed" => "Cold cuts and sausages",
            "fish" => "Fish and shellfish",
            "dairy" => "Milk, cream and yoghurt",
            "cheese" => "Cheese",
            "egg" => "Eggs",
            "plant_based" => "Plant-based",
            "fat" => "Fats and oils",
            "sauce" => "Sauces and flavourings",
            "spice" => "Spices and herbs",
            "stock" => "Stock",
            "sweet" => "Sugar, jam and sweets",
            "snack" => "Snacks",
            "drink" => "Drinks",
            _ => "Other",
        };
        super::format::say(self.name, en)
    }
}

pub fn is_category(v: &str) -> bool {
    CATEGORIES.iter().any(|c| c.key == v)
}

/// A store section's most likely category, for entries made before they had one.
pub fn category_for_section(section: &str) -> &'static str {
    match section {
        "Frukt & grönt" => "veg",
        "Kött & fisk" => "meat",
        "Mejeri & ägg" => "dairy",
        "Ost" => "cheese",
        "Bröd" => "bread",
        "Kryddor" => "spice",
        _ => "other",
    }
}

#[cfg(test)]
mod tests {
    use super::super::shopping::is_section;
    use super::*;

    #[test]
    fn each_has_a_store_section_and_unknown_keys_fall_back() {
        for c in CATEGORIES {
            assert!(is_section(Some(c.section)), "{}", c.key);
        }
        let mut keys: Vec<_> = CATEGORIES.iter().map(|c| c.key).collect();
        keys.dedup();
        assert_eq!(keys.len(), CATEGORIES.len());
        assert_eq!(category_of(Some("nope")).key, "other");
        assert!(is_category("sauce"));
    }

    #[test]
    fn guesses_a_category_from_a_store_section() {
        assert_eq!(category_for_section("Frukt & grönt"), "veg");
        assert_eq!(category_for_section("Skafferi"), "other");
    }

    #[test]
    fn needs_a_colour_for_vegetables_roots_and_fruit_only() {
        assert_eq!(
            CATEGORIES
                .iter()
                .filter(|c| c.color == Some(Required))
                .map(|c| c.key)
                .collect::<Vec<_>>(),
            vec!["veg", "root", "fruit"]
        );
    }
}
