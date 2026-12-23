//! Reading the kitchen (recipes and the library) from the store into the shapes
//! the food logic works on.

use std::collections::HashMap;

use serde_json::Value;

use super::{Result, Store};
use crate::Id;
use crate::food::dishes::{Composed, Part, compose};
use crate::food::groceries::Grocery;
use crate::food::nutrients::{NutritionEntry, NutritionSource, Units};
use crate::food::recipe_nutrition::{NData, NGrocery, NLine, NRecipe};

fn json<T: serde::de::DeserializeOwned>(text: Option<String>) -> Option<T> {
    text.and_then(|t| serde_json::from_str(&t).ok())
}

/// The ingredient library (not deleted).
pub fn groceries(store: &Store) -> Result<Vec<Grocery>> {
    let mut st = store.conn().prepare_cached(
        "SELECT id, name, plural, parent_id, is_kind, food_group, color, category, shop_section, brand FROM grocery WHERE deleted = 0 AND name IS NOT NULL ORDER BY id",
    )?;
    let v = st
        .query_map([], |r| {
            Ok(Grocery {
                id: r.get(0)?,
                name: r.get(1)?,
                plural: r.get(2)?,
                parent_id: r.get(3)?,
                is_kind: r.get::<_, i64>(4)? != 0,
                food_group: r.get(5)?,
                color: r.get(6)?,
                category: r.get(7)?,
                shop_section: r
                    .get::<_, Option<String>>(8)?
                    .unwrap_or_else(|| "Övrigt".into()),
                brand: r.get(9)?,
            })
        })?
        .collect::<std::result::Result<_, _>>()?;
    Ok(v)
}

/// Every recipe and library entry (not deleted), for counting nutrition. A line's
/// position is its place in the recipe (0, 1, 2 …), so picks made by position
/// (alternatives, kinds) stay valid while the recipe isn't reordered.
pub fn ndata(store: &Store) -> Result<NData> {
    let db = store.conn();
    let mut units: HashMap<Id, Units> = HashMap::new();
    let mut st = db.prepare(
        "SELECT grocery_id, unit, grams FROM grocery_unit WHERE deleted = 0 AND grams > 0",
    )?;
    for r in st.query_map([], |r| {
        Ok((
            r.get::<_, Id>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, f64>(2)?,
        ))
    })? {
        let (g, u, grams) = r?;
        units.entry(g).or_default().insert(u, grams);
    }
    let mut groceries = HashMap::new();
    let mut st = db.prepare("SELECT id, parent_id, nutrition, nutrition_source, name, is_kind, food_group, color FROM grocery WHERE deleted = 0")?;
    for r in st.query_map([], |r| {
        Ok((
            r.get::<_, Id>(0)?,
            r.get::<_, Option<Id>>(1)?,
            r.get::<_, Option<String>>(2)?,
            r.get::<_, Option<String>>(3)?,
            r.get::<_, Option<String>>(4)?,
            r.get::<_, i64>(5)?,
            r.get::<_, Option<String>>(6)?,
            r.get::<_, Option<String>>(7)?,
        ))
    })? {
        let (id, parent_id, nutrition, source, name, is_kind, food_group, color) = r?;
        let nutrition_source: Option<NutritionSource> =
            source.and_then(|s| serde_json::from_value(Value::String(s)).ok());
        let entry = NutritionEntry {
            id: id.clone(),
            parent_id,
            nutrition: json(nutrition),
            nutrition_source,
            units: units.remove(&id).unwrap_or_default(),
        };
        groceries.insert(
            id,
            NGrocery {
                entry,
                name: name.unwrap_or_default(),
                is_kind: is_kind != 0,
                food_group,
                color,
            },
        );
    }
    let mut recipes: HashMap<Id, NRecipe> = HashMap::new();
    let mut st = db.prepare("SELECT id, servings FROM recipe WHERE deleted = 0")?;
    for r in st.query_map([], |r| {
        Ok((r.get::<_, Id>(0)?, r.get::<_, Option<f64>>(1)?))
    })? {
        let (id, servings) = r?;
        recipes.insert(
            id.clone(),
            NRecipe {
                id,
                servings,
                lines: vec![],
            },
        );
    }
    let mut st = db.prepare(
        "SELECT id, recipe_id, quantity_min, quantity_max, unit, grocery_id, sub_recipe_id, alternative_of, name FROM ingredient WHERE deleted = 0 ORDER BY recipe_id, position, id",
    )?;
    let mut alt: Vec<(Id, Id, Option<Id>)> = vec![];
    for r in st.query_map([], |r| {
        Ok((
            r.get::<_, Id>(0)?,
            r.get::<_, Id>(1)?,
            r.get::<_, Option<f64>>(2)?,
            r.get::<_, Option<f64>>(3)?,
            r.get::<_, Option<String>>(4)?,
            r.get::<_, Option<Id>>(5)?,
            r.get::<_, Option<Id>>(6)?,
            r.get::<_, Option<Id>>(7)?,
            r.get::<_, Option<String>>(8)?,
        ))
    })? {
        let (
            id,
            recipe_id,
            quantity_min,
            quantity_max,
            unit,
            grocery_id,
            sub_recipe_id,
            alternative_of,
            name,
        ) = r?;
        let Some(rec) = recipes.get_mut(&recipe_id) else {
            continue;
        };
        let position = rec.lines.len() as i64;
        rec.lines.push(NLine {
            position,
            quantity_min,
            quantity_max,
            unit,
            grocery_id,
            sub_recipe_id,
            alternative_of: None,
            name: name.unwrap_or_default(),
        });
        alt.push((recipe_id, id, alternative_of));
    }
    // alternative_of is stored as the other line's id: as positions here
    let mut pos: HashMap<Id, i64> = HashMap::new();
    let mut seen: HashMap<Id, i64> = HashMap::new();
    for (recipe_id, id, _) in &alt {
        let n = seen.entry(recipe_id.clone()).or_insert(0);
        pos.insert(id.clone(), *n);
        *n += 1;
    }
    for (recipe_id, id, of) in &alt {
        if let (Some(of), Some(rec)) = (of, recipes.get_mut(recipe_id)) {
            let p = pos[id];
            rec.lines[p as usize].alternative_of = pos.get(of).copied();
        }
    }
    let mut data = NData { recipes, groceries };
    compose(&mut data, &composed(store)?);
    Ok(data)
}

/// The ingredients made of others, with their parts in order. One given other values
/// since (on another device, perhaps) is no longer counted from its parts.
pub fn composed(store: &Store) -> Result<Vec<Composed>> {
    let mut st = store.conn().prepare_cached(
        "SELECT p.grocery_id, g.parts_weight, p.part_id, p.quantity, p.unit, x.name
         FROM grocery_part p JOIN grocery g ON g.id = p.grocery_id LEFT JOIN grocery x ON x.id = p.part_id
         WHERE p.deleted = 0 AND g.deleted = 0 AND g.nutrition_source = 'label' ORDER BY p.grocery_id, p.position, p.id",
    )?;
    let mut out: Vec<Composed> = vec![];
    for r in st.query_map([], |r| {
        Ok((
            r.get::<_, Id>(0)?,
            r.get::<_, Option<f64>>(1)?,
            Part {
                grocery_id: r.get(2)?,
                sub_recipe_id: None,
                quantity: r.get(3)?,
                unit: r.get(4)?,
                name: r.get::<_, Option<String>>(5)?.unwrap_or_default(),
            },
        ))
    })? {
        let (id, weight, part) = r?;
        if out.last().is_none_or(|c| c.id != id) {
            out.push(Composed {
                id,
                parts: vec![],
                weight,
            });
        }
        out.last_mut().unwrap().parts.push(part);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::food::recipe_nutrition::{Picks, recipe_nutrition};

    #[test]
    fn reads_what_was_written_and_counts_it() {
        let mut s = Store::open_in_memory().unwrap();
        let milk = s
            .insert(
                "grocery",
                &[
                    ("name", json!("Mjölk")),
                    ("nutrition", json!({ "kcal": 60 })),
                    ("nutrition_source", json!("lmv")),
                ],
            )
            .unwrap();
        s.write(
            "grocery_unit",
            &format!("{milk}/dl"),
            &[
                ("grocery_id", json!(milk)),
                ("unit", json!("dl")),
                ("grams", json!(100)),
            ],
        )
        .unwrap();
        let r = s
            .insert(
                "recipe",
                &[("title", json!("Varm mjölk")), ("servings", json!(2))],
            )
            .unwrap();
        let main = s
            .insert(
                "ingredient",
                &[
                    ("recipe_id", json!(r)),
                    ("position", json!(0)),
                    ("quantity_min", json!(3)),
                    ("unit", json!("dl")),
                    ("grocery_id", json!(milk)),
                ],
            )
            .unwrap();
        s.insert(
            "ingredient",
            &[
                ("recipe_id", json!(r)),
                ("position", json!(1)),
                ("quantity_min", json!(1)),
                ("unit", json!("dl")),
                ("grocery_id", json!(milk)),
                ("alternative_of", json!(main)),
            ],
        )
        .unwrap();
        let d = ndata(&s).unwrap();
        assert_eq!(d.recipes[&r].lines[1].alternative_of, Some(0));
        let n = recipe_nutrition(&d, &r, &Picks::default());
        assert_eq!(n.per_serving["kcal"], 90.0);
    }
}
