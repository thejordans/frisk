//! The ingredient library: things we cook with or buy, under the store sections
//! and in a tree below them (Bönor > Kidneybönor). A recipe line picks one and adds
//! only the amount, unit and a note; its name comes from the library. Ported
//! from Food's `src/lib/groceries.ts`.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use super::refs::in_sentence;
use super::shopping::{name_key, section_name};
use super::sv;
use crate::Id;

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Grocery {
    pub id: Id,
    pub name: String,
    /// "Gula lökar": used for 2 or more without a unit.
    pub plural: Option<String>,
    pub parent_id: Option<Id>,
    /// A kind of its parent (Lättmjölk under Mjölk), which a recipe saying the
    /// parent can use instead. False: it only sits under it (Vaniljsocker under Socker).
    pub is_kind: bool,
    /// What kind of food, and a plant's colour (balance).
    pub food_group: Option<String>,
    pub color: Option<String>,
    /// "Typ av mat" (categories): the library's top level.
    pub category: Option<String>,
    /// Store section (a `shopping::SECTIONS` key).
    pub shop_section: String,
    /// A product's brand ("Arla"); set = a product.
    pub brand: Option<String>,
}

fn by_id(all: &[Grocery]) -> HashMap<&str, &Grocery> {
    all.iter().map(|g| (g.id.as_str(), g)).collect()
}

// ------------------------------------------------------------------ kinds

/// Is `kind` the entry `of` itself, or a kind of it (each step up marked `is_kind`)?
pub fn is_kind_of(all: &[Grocery], kind: &str, of: &str) -> bool {
    let get = by_id(all);
    let mut seen = HashSet::new();
    let mut at = get.get(kind).copied();
    while let Some(g) = at {
        if !seen.insert(g.id.as_str()) {
            return false;
        }
        if g.id == of {
            return true;
        }
        if !g.is_kind {
            return false;
        }
        at = g.parent_id.as_deref().and_then(|p| get.get(p).copied());
    }
    false
}

/// The kinds of an entry, nearest first and by name (Mjölk: Lättmjölk, Mellanmjölk, Standardmjölk).
pub fn kinds_under<'a>(all: &'a [Grocery], id: &str) -> Vec<&'a Grocery> {
    fn walk<'a>(all: &'a [Grocery], p: &str, depth: usize, out: &mut Vec<&'a Grocery>) {
        if depth > 8 {
            return;
        }
        let mut kids: Vec<&Grocery> = all
            .iter()
            .filter(|x| x.parent_id.as_deref() == Some(p) && x.is_kind)
            .collect();
        kids.sort_by(|a, b| sv::cmp(&a.name, &b.name));
        for g in kids {
            out.push(g);
            walk(all, &g.id, depth + 1, out);
        }
    }
    let mut out = vec![];
    walk(all, id, 0, &mut out);
    out
}

/// What an entry can be switched to on a list or in the log, with the entry they
/// are kinds of first: for Mjölk and for Lättmjölk alike [Mjölk, Lättmjölk,
/// Mellanmjölk, Standardmjölk]. Empty when it has no kinds and isn't one.
pub fn kind_family<'a>(all: &'a [Grocery], id: &str) -> Vec<&'a Grocery> {
    let get = by_id(all);
    let Some(me) = get.get(id).copied() else {
        return vec![];
    };
    let base = if !kinds_under(all, &me.id).is_empty() {
        Some(me)
    } else if me.is_kind {
        me.parent_id.as_deref().and_then(|p| get.get(p).copied())
    } else {
        None
    };
    let Some(base) = base else { return vec![] };
    let mut out = vec![base];
    out.extend(kinds_under(all, &base.id));
    if out.len() > 1 { out } else { vec![] }
}

/// Its names, lower-case: singular and plural.
pub fn names_of(g: &Grocery) -> Vec<String> {
    std::iter::once(g.name.as_str())
        .chain(g.plural.as_deref())
        .filter(|n| !n.is_empty())
        .map(name_key)
        .collect()
}

/// What a search finds it by: its names, and for a product also its brand, alone
/// and before each name ("costco", "costco blandade kakor"). Matching a recipe's
/// line to the library (`find_grocery`) goes by the names alone.
pub fn search_names_of(g: &Grocery) -> Vec<String> {
    let names = names_of(g);
    match g.brand.as_deref().map(name_key).filter(|b| !b.is_empty()) {
        None => names,
        Some(b) => {
            let mut out = names.clone();
            out.push(b.clone());
            out.extend(names.iter().map(|n| format!("{b} {n}")));
            out
        }
    }
}

/// How an ingredient's name is shown in a list: plural for 2 or more without a
/// unit ("2 gula lökar"), lower case after an amount, a capital when the line
/// starts with the name.
pub fn shown_name(
    one: &str,
    many: Option<&str>,
    amount: Option<f64>,
    unit: Option<&str>,
) -> String {
    let name = match many {
        Some(m) if amount.is_some_and(|a| a > 1.0) && unit.is_none() => m,
        _ => one,
    };
    in_sentence(name, amount.is_none())
}

/// "Kidneybönor" -> [Bönor, Kidneybönor] (stops on a loop).
pub fn path_of<'a>(all: &'a [Grocery], id: &str) -> Vec<&'a Grocery> {
    let get = by_id(all);
    let mut out = vec![];
    let mut seen = HashSet::new();
    let mut at = get.get(id).copied();
    while let Some(g) = at {
        if !seen.insert(g.id.as_str()) {
            break;
        }
        out.insert(0, g);
        at = g.parent_id.as_deref().and_then(|p| get.get(p).copied());
    }
    out
}

/// The ids of a grocery and everything under it.
pub fn with_descendants(all: &[Grocery], id: &str) -> HashSet<Id> {
    let mut out = HashSet::from([id.to_string()]);
    let mut grew = true;
    while grew {
        grew = false;
        for g in all {
            if let Some(p) = &g.parent_id
                && out.contains(p)
                && !out.contains(&g.id)
            {
                out.insert(g.id.clone());
                grew = true;
            }
        }
    }
    out
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TreeNode {
    pub item: Grocery,
    pub children: Vec<TreeNode>,
}

/// The library as a tree, each level sorted by name. A grocery whose parent is
/// missing (or in another list, e.g. another store section) is a root.
pub fn build_tree(list: &[Grocery]) -> Vec<TreeNode> {
    let ids: HashSet<&str> = list.iter().map(|g| g.id.as_str()).collect();
    fn build(
        list: &[Grocery],
        parent: Option<&str>,
        ids: &HashSet<&str>,
        depth: usize,
    ) -> Vec<TreeNode> {
        if depth > 32 {
            return vec![];
        }
        let mut level: Vec<&Grocery> = list
            .iter()
            .filter(|g| {
                let p = g
                    .parent_id
                    .as_deref()
                    .filter(|p| ids.contains(p) && *p != g.id);
                p == parent
            })
            .collect();
        level.sort_by(|a, b| sv::cmp(&a.name, &b.name));
        level
            .into_iter()
            .map(|g| TreeNode {
                item: g.clone(),
                children: build(list, Some(&g.id), ids, depth + 1),
            })
            .collect()
    }
    build(list, None, &ids, 0)
}

/// A recipe offered as an ingredient ("Potatismos").
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecipeOption {
    pub id: Id,
    pub slug: String,
    pub title: String,
    pub servings: Option<f64>,
    pub yield_unit: Option<String>,
    /// It already contains the recipe being edited: using it would loop.
    pub contains_this: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Suggestion {
    Grocery { grocery: Grocery, path: String },
    Recipe { recipe: RecipeOption },
}

/// What the ingredient box suggests while typing: groceries whose name starts
/// with the text, then those with a word starting with it ("svarta bönor"), then
/// anywhere; shorter names first. Then recipes whose title starts with the text.
pub fn suggest(
    text: &str,
    groceries: &[Grocery],
    recipes: &[RecipeOption],
    limit: usize,
) -> Vec<Suggestion> {
    let k = name_key(text);
    if k.is_empty() {
        return vec![];
    }
    let score = |names: &[String]| -> f64 {
        let mut best = f64::INFINITY;
        for n in names {
            let Some(i) = n.find(&k) else { continue };
            let tier = if i == 0 {
                0.0
            } else if n[..i].ends_with(' ') {
                500.0
            } else {
                1000.0
            };
            let len = if *n == k {
                -1.0
            } else {
                n.chars().count() as f64
            };
            best = best.min(tier + len);
        }
        best
    };
    let mut hits: Vec<(Suggestion, f64)> = vec![];
    for g in groceries {
        let sc = score(&search_names_of(g));
        if sc < f64::INFINITY {
            hits.push((
                Suggestion::Grocery {
                    grocery: g.clone(),
                    path: grocery_path(groceries, g),
                },
                sc,
            ));
        }
    }
    for r in recipes {
        let sc = score(&[name_key(&r.title)]);
        if sc < 500.0 {
            hits.push((Suggestion::Recipe { recipe: r.clone() }, sc + 0.5));
        }
    }
    hits.sort_by(|a, b| a.1.total_cmp(&b.1));
    hits.into_iter().take(limit).map(|(s, _)| s).collect()
}

/// "Skafferi › Bönor": where a grocery is, without itself.
pub fn grocery_path(all: &[Grocery], g: &Grocery) -> String {
    let path = path_of(all, &g.id);
    let mut parts = vec![section_name(&g.shop_section)];
    parts.extend(
        path[..path.len().saturating_sub(1)]
            .iter()
            .filter(|p| p.shop_section == g.shop_section)
            .map(|p| p.name.as_str()),
    );
    parts.join(" › ")
}

/// The grocery called exactly this (any case, singular or plural).
pub fn find_grocery<'a>(name: &str, groceries: &'a [Grocery]) -> Option<&'a Grocery> {
    let k = name_key(name);
    if k.is_empty() {
        return None;
    }
    groceries.iter().find(|g| names_of(g).contains(&k))
}

/// First letter upper case: a new grocery typed as "gullök" is "Gullök".
pub fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

    fn g(
        id: &str,
        name: &str,
        parent: Option<&str>,
        section: &str,
        plural: Option<&str>,
    ) -> Grocery {
        Grocery {
            id: id.into(),
            name: name.into(),
            plural: plural.map(Into::into),
            parent_id: parent.map(Into::into),
            shop_section: section.into(),
            ..Default::default()
        }
    }
    fn lib() -> Vec<Grocery> {
        vec![
            g("1", "Bönor", None, "Skafferi", None),
            g("2", "Kidneybönor", Some("1"), "Skafferi", None),
            g("3", "Svarta bönor", Some("1"), "Skafferi", None),
            g("4", "Lök", None, "Frukt & grönt", Some("Lökar")),
            g(
                "5",
                "Gul lök",
                Some("4"),
                "Frukt & grönt",
                Some("Gula lökar"),
            ),
            g("6", "Salt", None, "Kryddor", None),
        ]
    }
    fn names(v: &[&Grocery]) -> Vec<String> {
        v.iter().map(|x| x.name.clone()).collect()
    }
    fn sug_names(s: &[Suggestion]) -> Vec<String> {
        s.iter()
            .map(|x| match x {
                Suggestion::Grocery { grocery, .. } => grocery.name.clone(),
                Suggestion::Recipe { recipe } => recipe.title.clone(),
            })
            .collect()
    }

    #[test]
    fn find_grocery_by_name_or_plural_any_case() {
        let l = lib();
        assert_eq!(
            find_grocery("gula lökar", &l).map(|x| x.id.as_str()),
            Some("5")
        );
        assert_eq!(find_grocery("SALT", &l).map(|x| x.id.as_str()), Some("6"));
        assert_eq!(find_grocery("lite salt", &l), None);
    }

    #[test]
    fn shown_name_plural_and_case() {
        assert_eq!(
            shown_name("Gul lök", Some("Gula lökar"), Some(2.0), None),
            "gula lökar"
        );
        assert_eq!(
            shown_name("Gul lök", Some("Gula lökar"), Some(1.0), None),
            "gul lök"
        );
        assert_eq!(
            shown_name("Vitlök", None, Some(3.0), Some("klyfta")),
            "vitlök"
        );
        assert_eq!(shown_name("Salt", None, None, None), "Salt");
        assert_eq!(
            shown_name("BBQ-sås", None, Some(1.0), Some("dl")),
            "BBQ-sås"
        );
    }

    #[test]
    fn path_descendants_and_tree() {
        let l = lib();
        assert_eq!(names(&path_of(&l, "2")), vec!["Bönor", "Kidneybönor"]);
        assert_eq!(grocery_path(&l, &l[1]), "Skafferi › Bönor");
        let mut d: Vec<_> = with_descendants(&l, "1").into_iter().collect();
        d.sort();
        assert_eq!(d, vec!["1", "2", "3"]);
        let tree = build_tree(&l);
        assert_eq!(
            tree.iter()
                .map(|n| n.item.name.as_str())
                .collect::<Vec<_>>(),
            vec!["Bönor", "Lök", "Salt"]
        );
        assert_eq!(
            tree[0]
                .children
                .iter()
                .map(|n| n.item.name.as_str())
                .collect::<Vec<_>>(),
            vec!["Kidneybönor", "Svarta bönor"]
        );
    }

    #[test]
    fn a_missing_parent_makes_a_root_and_a_loop_does_not_hang() {
        let l: Vec<_> = lib().into_iter().filter(|x| x.id != "1").collect();
        assert_eq!(
            build_tree(&l)
                .iter()
                .map(|n| n.item.name.as_str())
                .collect::<Vec<_>>(),
            vec!["Kidneybönor", "Lök", "Salt", "Svarta bönor"]
        );
        let lp = vec![
            g("1", "A", Some("2"), "Skafferi", None),
            g("2", "B", Some("1"), "Skafferi", None),
        ];
        assert_eq!(path_of(&lp, "1").len(), 2);
    }

    #[test]
    fn suggest_starts_with_first_then_words_shorter_first() {
        assert_eq!(
            sug_names(&suggest("bön", &lib(), &[], 8)),
            vec!["Bönor", "Svarta bönor", "Kidneybönor"]
        );
    }

    #[test]
    fn suggest_matches_plurals_and_recipes_by_title_start() {
        assert_eq!(sug_names(&suggest("gula", &lib(), &[], 8)), vec!["Gul lök"]);
        let r = RecipeOption {
            id: "r1".into(),
            slug: "potatismos".into(),
            title: "Potatismos".into(),
            servings: Some(4.0),
            yield_unit: Some("portion".into()),
            contains_this: false,
        };
        assert_eq!(
            suggest("potatism", &lib(), std::slice::from_ref(&r), 8),
            vec![Suggestion::Recipe { recipe: r.clone() }]
        );
        assert_eq!(suggest("mos", &lib(), &[r], 8), vec![]);
    }

    #[test]
    fn finds_a_product_by_its_brand() {
        let mut kakor = g("50", "Blandade kakor 24 pack", None, "Skafferi", None);
        kakor.brand = Some("Costco".into());
        let mut all = lib();
        all.push(kakor.clone());
        assert_eq!(
            sug_names(&suggest("costco", &all, &[], 8)),
            vec!["Blandade kakor 24 pack"]
        );
        assert_eq!(
            sug_names(&suggest("costco blandade", &all, &[], 8)),
            vec!["Blandade kakor 24 pack"]
        );
        assert!(search_names_of(&kakor).contains(&"costco".to_string()));
        assert_eq!(find_grocery("Costco", &[kakor]), None);
    }

    fn kinds() -> Vec<Grocery> {
        let k = |id: &str, name: &str, parent: Option<&str>, is_kind: bool| Grocery {
            is_kind,
            ..g(id, name, parent, "Skafferi", None)
        };
        vec![
            k("10", "Socker", None, false),
            k("11", "Farinsocker", Some("10"), true),
            k("12", "Vaniljsocker", Some("10"), false),
            k("20", "Mjöl", None, false),
            k("21", "Vetemjöl", Some("20"), true),
            k("22", "Vetemjöl special", Some("21"), true),
            k("23", "Majsstärkelse", Some("20"), false),
            k("30", "Lök", None, false),
            k("31", "Vitlök", Some("30"), false),
        ]
    }

    #[test]
    fn only_counts_entries_marked_as_kinds() {
        let all = kinds();
        assert!(is_kind_of(&all, "11", "10"));
        assert!(!is_kind_of(&all, "12", "10"));
        assert!(is_kind_of(&all, "10", "10"));
        assert!(is_kind_of(&all, "22", "20")); // a kind of a kind
        assert!(!is_kind_of(&all, "23", "20"));
        assert!(!is_kind_of(&all, "10", "11")); // not upwards
    }

    #[test]
    fn lists_kinds_and_families() {
        let all = kinds();
        assert_eq!(
            names(&kinds_under(&all, "20")),
            vec!["Vetemjöl", "Vetemjöl special"]
        );
        assert_eq!(
            names(&kind_family(&all, "10")),
            vec!["Socker", "Farinsocker"]
        );
        assert_eq!(
            names(&kind_family(&all, "11")),
            vec!["Socker", "Farinsocker"]
        );
        assert!(kind_family(&all, "12").is_empty());
        assert!(kind_family(&all, "30").is_empty());
        assert_eq!(
            kind_family(&all, "21")
                .iter()
                .map(|x| x.id.as_str())
                .collect::<Vec<_>>(),
            vec!["21", "22"]
        );
    }
}
