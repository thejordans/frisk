//! The ingredient library: finding, showing and editing entries (Food's
//! `server/groceries.ts`, the Ingredienser pages).

use serde_json::{Value, json};

use super::log::{label, nutrient_rows};
use super::view::*;
use super::{App, text};
use crate::food::categories::{CATEGORIES, category_for_section, category_of, is_category};
use crate::food::format::{Lang, amount, unit_label};
use crate::food::groceries::{Grocery, Suggestion, capitalise, grocery_path, kinds_under, suggest};
use crate::food::nutrients::{NutritionSource, Units, resolve};
use crate::food::nutrition_edit::{apply_edits, edited_after};
use crate::food::sv;
use crate::store::{Error, Result, new_id};

fn category(g: &Grocery) -> &'static str {
    category_of(Some(
        g.category
            .as_deref()
            .unwrap_or_else(|| category_for_section(&g.shop_section)),
    ))
    .key
}

impl App {
    /// The kinds of food in the library with how many entries each has.
    pub fn categories(&mut self) -> Result<Vec<CategoryView>> {
        let all = self.groceries()?;
        Ok(CATEGORIES
            .iter()
            .map(|c| CategoryView {
                key: c.key.into(),
                name: c.name.into(),
                count: all.iter().filter(|g| category(g) == c.key).count() as i64,
            })
            .filter(|c| c.count > 0)
            .collect())
    }

    /// Entries matching what is typed (best first), or a category's by name.
    pub fn library(&mut self, q: &str, cat: Option<&str>) -> Result<Vec<GroceryRow>> {
        let all = self.groceries()?;
        let data = self.data()?;
        let found: Vec<Grocery> = if q.trim().is_empty() {
            let mut v: Vec<Grocery> = all
                .iter()
                .filter(|g| cat.is_none_or(|c| category(g) == c))
                .cloned()
                .collect();
            v.sort_by(|a, b| sv::cmp(&a.name, &b.name));
            v
        } else {
            suggest(q, &all, &[], 60)
                .into_iter()
                .filter_map(|s| match s {
                    Suggestion::Grocery { grocery, .. }
                        if cat.is_none_or(|c| category(&grocery) == c) =>
                    {
                        Some(grocery)
                    }
                    _ => None,
                })
                .collect()
        };
        Ok(found
            .into_iter()
            .map(|g| GroceryRow {
                kcal: resolve(&g.id, |i| data.entry(i))
                    .nutrition
                    .and_then(|n| n.get("kcal").copied()),
                detail: g
                    .brand
                    .clone()
                    .unwrap_or_else(|| category_of(Some(category(&g))).name.into()),
                id: g.id,
                name: g.name,
            })
            .collect())
    }

    pub fn grocery(&mut self, id: &str) -> Result<GroceryView> {
        let all = self.groceries()?;
        let g = all
            .iter()
            .find(|g| g.id == id)
            .ok_or_else(|| Error::Bad("no such grocery".into()))?;
        let data = self.data()?;
        let r = resolve(id, |i| data.entry(i));
        let recipes = {
            let mut st = self.store.conn().prepare_cached(
                "SELECT DISTINCT r.id, r.title FROM ingredient i JOIN recipe r ON r.id = i.recipe_id WHERE i.grocery_id = ?1 AND i.deleted = 0 AND r.deleted = 0",
            )?;
            let mut v: Vec<LinkView> = st
                .query_map([id], |r| {
                    Ok(LinkView {
                        id: r.get(0)?,
                        title: r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                    })
                })?
                .collect::<std::result::Result<_, _>>()?;
            v.sort_by(|a, b| sv::cmp(&a.title, &b.title));
            v
        };
        Ok(GroceryView {
            id: id.into(),
            name: g.name.clone(),
            path: grocery_path(&all, g),
            category: category_of(Some(category(g))).name.into(),
            brand: g.brand.clone(),
            nutrition: r.nutrition.as_ref().map(nutrient_rows).unwrap_or_default(),
            source: r.source.map(|s| match s {
                NutritionSource::Lmv => "lmv".into(),
                NutritionSource::Label => "label".into(),
                NutritionSource::Zero => "zero".into(),
            }),
            inherited_from: r
                .from
                .filter(|f| f != id)
                .and_then(|f| all.iter().find(|x| x.id == f))
                .map(|x| x.name.clone()),
            weights: r
                .units
                .iter()
                .map(|(u, grams)| {
                    format!(
                        "1 {} = {} g",
                        unit_label(u, Lang::Sv, false),
                        amount(*grams, Some("g"), Lang::Sv)
                    )
                })
                .collect(),
            kinds: kinds_under(&all, id)
                .into_iter()
                .map(|k| LinkView {
                    id: k.id.clone(),
                    title: k.name.clone(),
                })
                .collect(),
            recipes,
        })
    }

    /// An entry's own values for its editor; without an id, an empty one.
    pub fn grocery_draft(&mut self, id: Option<&str>) -> Result<GroceryDraft> {
        let mut d = GroceryDraft {
            id: None,
            name: String::new(),
            brand: String::new(),
            category: "other".into(),
            kcal: None,
            fat: None,
            satfat: None,
            carbs: None,
            sugars: None,
            fiber: None,
            protein: None,
            salt: None,
            grams_per_dl: None,
            grams_per_piece: None,
        };
        let Some(id) = id else { return Ok(d) };
        let all = self.groceries()?;
        let g = all
            .iter()
            .find(|g| g.id == id)
            .ok_or_else(|| Error::Bad("no such grocery".into()))?;
        let data = self.data()?;
        let e = data.entry(id).cloned().unwrap_or_default();
        let n = e.nutrition.unwrap_or_default();
        let v = |k: &str| n.get(k).copied();
        d.id = Some(id.into());
        d.name = g.name.clone();
        d.brand = g.brand.clone().unwrap_or_default();
        d.category = category(g).into();
        (d.kcal, d.fat, d.satfat, d.carbs) = (v("kcal"), v("fat"), v("satfat"), v("carbs"));
        (d.sugars, d.fiber, d.protein, d.salt) = (v("sugars"), v("fiber"), v("protein"), v("salt"));
        d.grams_per_dl = e.units.get("dl").copied();
        d.grams_per_piece = e.units.get("st").copied();
        Ok(d)
    }

    /// Saves an ingredient; returns its id. Only the values changed by hand change:
    /// vitamins and minerals from Livsmedelsverket stay.
    pub fn save_grocery(&mut self, d: &GroceryDraft) -> Result<String> {
        let name = capitalise(d.name.trim());
        if name.is_empty() {
            return Err(Error::Bad("name".into()));
        }
        if !is_category(&d.category) {
            return Err(Error::Bad("category".into()));
        }
        let all = self.groceries()?;
        let old = match &d.id {
            Some(id) => Some(
                all.iter()
                    .find(|g| g.id == *id)
                    .ok_or_else(|| Error::Bad("no such grocery".into()))?,
            ),
            None => None,
        };
        let data = self.data()?;
        let entry = old
            .and_then(|g| data.entry(&g.id))
            .cloned()
            .unwrap_or_default();
        let id = d.id.clone().unwrap_or_else(new_id);
        let mut f: Vec<(&str, Value)> = vec![
            ("deleted", json!(0)),
            ("name", json!(name)),
            ("brand", text(&d.brand)),
            ("category", json!(d.category)),
        ];
        if old.is_none_or(|g| category(g) != d.category) {
            let c = category_of(Some(&d.category));
            f.extend([
                ("shop_section", json!(c.section)),
                ("food_group", json!(c.group)),
            ]);
        }
        let pairs = [
            ("kcal", d.kcal),
            ("fat", d.fat),
            ("satfat", d.satfat),
            ("carbs", d.carbs),
            ("sugars", d.sugars),
            ("fiber", d.fiber),
            ("protein", d.protein),
            ("salt", d.salt),
        ];
        let typed: std::collections::BTreeMap<String, f64> = pairs
            .iter()
            .filter_map(|(k, v)| v.map(|v| (k.to_string(), v)))
            .collect();
        let base = entry.nutrition.clone().unwrap_or_default();
        let dirty: Vec<&str> = pairs
            .iter()
            .filter(|(k, v)| base.get(*k).copied() != *v)
            .map(|(k, _)| *k)
            .collect();
        if !dirty.is_empty() {
            // a value out of range must not disappear quietly
            if label(&pairs)
                .keys()
                .filter(|k| typed.contains_key(*k))
                .count()
                != typed.len()
            {
                return Err(Error::Bad("values".into()));
            }
            let n = apply_edits(&base, &typed, &dirty, None)
                .ok_or_else(|| Error::Bad("kcal".into()))?;
            f.push(("nutrition", json!(n)));
            if entry.nutrition_source == Some(NutritionSource::Lmv) {
                let before: Vec<String> = super::json(
                    self.one("SELECT nutrition_edited FROM grocery WHERE id = ?1", [&id])?,
                )
                .unwrap_or_default();
                let before: Vec<&str> = before.iter().map(String::as_str).collect();
                f.push(("nutrition_edited", json!(edited_after(&before, &dirty))));
            } else {
                f.push(("nutrition_source", json!("label")));
            }
        }
        let mut rows = vec![("grocery", id.clone(), f)];
        let none = Units::new();
        let units = if old.is_some() { &entry.units } else { &none };
        for (unit, grams) in [("dl", d.grams_per_dl), ("st", d.grams_per_piece)] {
            let key = format!("{id}/{unit}");
            match grams {
                Some(g) if !(g.is_finite() && g > 0.0 && g < 100_000.0) => {
                    return Err(Error::Bad("weight".into()));
                }
                Some(g) if units.get(unit) != Some(&g) => rows.push((
                    "grocery_unit",
                    key,
                    vec![
                        ("deleted", json!(0)),
                        ("grocery_id", json!(id)),
                        ("unit", json!(unit)),
                        ("grams", json!(g)),
                    ],
                )),
                None if units.contains_key(unit) => {
                    rows.push(("grocery_unit", key, vec![("deleted", json!(1))]))
                }
                _ => {}
            }
        }
        self.store.write_changed(&rows)?;
        self.kitchen_changed();
        Ok(id)
    }
}
