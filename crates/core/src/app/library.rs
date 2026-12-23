//! The ingredient library: finding, showing and editing entries (Food's
//! `server/groceries.ts`, the Ingredienser pages).

use serde_json::{Value, json};

use super::log::{label, nutrient_rows};
use super::view::*;
use super::{App, text};
use crate::food::categories::{CATEGORIES, category_for_section, category_of, is_category};
use crate::food::format::{Lang, amount, unit_label};
use crate::food::groceries::{Grocery, Suggestion, capitalise, grocery_path, kinds_under, suggest};
use crate::food::nutrients::{Nutrition, NutritionSource, Units, alcohol_vol, clean, resolve};
use crate::food::nutrition_edit::{apply_edits, edited_after};
use crate::food::products::{
    from_off, guess_parent, normalise_barcode, product_name, product_units,
};
use crate::food::sv;
use crate::store::{Error, Result, new_id};

pub(super) fn category(g: &Grocery) -> &'static str {
    category_of(Some(
        g.category
            .as_deref()
            .unwrap_or_else(|| category_for_section(&g.shop_section)),
    ))
    .key
}

fn empty_draft() -> GroceryDraft {
    GroceryDraft {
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
        alcohol_vol: None,
        grams_per_dl: None,
        grams_per_piece: None,
        grams_per_pack: None,
        barcode: None,
        kind_of: None,
        printed_size: None,
        off_values: None,
    }
}

/// The label rows of a draft from values per 100 g.
fn fill(d: &mut GroceryDraft, n: &Nutrition) {
    let v = |k: &str| n.get(k).copied();
    (d.kcal, d.fat, d.satfat, d.carbs) = (v("kcal"), v("fat"), v("satfat"), v("carbs"));
    (d.sugars, d.fiber, d.protein, d.salt) = (v("sugars"), v("fiber"), v("protein"), v("salt"));
    d.alcohol_vol = v("alcohol").map(alcohol_vol);
}

fn barcode(typed: &str) -> Result<String> {
    normalise_barcode(typed).ok_or_else(|| Error::Bad("barcode".into()))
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
        let usual = self.usual()?.remove(id);
        Ok(GroceryView {
            usual,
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
            barcodes: self.barcodes(id)?,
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
        let mut d = empty_draft();
        let Some(id) = id else { return Ok(d) };
        let all = self.groceries()?;
        let g = all
            .iter()
            .find(|g| g.id == id)
            .ok_or_else(|| Error::Bad("no such grocery".into()))?;
        let data = self.data()?;
        let e = data.entry(id).cloned().unwrap_or_default();
        let n = e.nutrition.unwrap_or_default();
        d.id = Some(id.into());
        d.name = g.name.clone();
        d.brand = g.brand.clone().unwrap_or_default();
        d.category = category(g).into();
        fill(&mut d, &n);
        d.grams_per_dl = e.units.get("dl").copied();
        d.grams_per_piece = e.units.get("st").copied();
        d.grams_per_pack = e.units.get("förp").copied();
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
        let code = d.barcode.as_deref().map(barcode).transpose()?;
        if let Some(c) = &code
            && self
                .find_barcode(c)?
                .grocery_id
                .is_some_and(|g| Some(&g) != d.id.as_ref())
        {
            return Err(Error::Bad("barcode_taken".into()));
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
        if old.is_none() {
            // a product is a kind of a plain entry: it sits under it, in the same place
            if let Some(p) = d
                .kind_of
                .as_ref()
                .and_then(|k| all.iter().find(|g| g.id == k.id))
            {
                f.extend([("parent_id", json!(p.id)), ("is_kind", json!(1))]);
                if category(p) == d.category {
                    f.extend([
                        ("shop_section", json!(p.shop_section)),
                        ("food_group", json!(p.food_group)),
                        ("color", json!(p.color)),
                    ]);
                }
            }
            f.push(("created_at", json!(super::now())));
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
        // a new product starts from what Open Food Facts knows, an old entry from its own values
        let known: Nutrition = match &old {
            Some(_) => entry.nutrition.clone().unwrap_or_default(),
            None => super::json(d.off_values.clone())
                .map(|n| clean(&n))
                .unwrap_or_default(),
        };
        let was_vol = known.get("alcohol").copied().map(alcohol_vol);
        let vol = d.alcohol_vol.filter(|v| Some(*v) != was_vol);
        if vol.is_some_and(|v| !(0.0..=100.0).contains(&v)) {
            return Err(Error::Bad("values".into()));
        }
        let mut base = known.clone();
        if d.alcohol_vol.is_none() {
            base.remove("alcohol");
        }
        let dirty: Vec<&str> = pairs
            .iter()
            .filter(|(k, v)| base.get(*k).copied() != *v)
            .map(|(k, _)| *k)
            .collect();
        if !dirty.is_empty()
            || vol.is_some()
            || base != known
            || (old.is_none() && !base.is_empty())
        {
            // a value out of range must not disappear quietly
            if label(&pairs)
                .keys()
                .filter(|k| typed.contains_key(*k))
                .count()
                != typed.len()
            {
                return Err(Error::Bad("values".into()));
            }
            let n =
                apply_edits(&base, &typed, &dirty, vol).ok_or_else(|| Error::Bad("kcal".into()))?;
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
                if old.is_none() && d.off_values.is_some() {
                    f.push(("off_code", json!(code)));
                }
            }
        }
        let mut rows = vec![("grocery", id.clone(), f)];
        let none = Units::new();
        let units = if old.is_some() { &entry.units } else { &none };
        for (unit, grams) in [
            ("dl", d.grams_per_dl),
            ("st", d.grams_per_piece),
            ("förp", d.grams_per_pack),
        ] {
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
        if let Some(c) = code {
            rows.push((
                "grocery_barcode",
                c,
                vec![("deleted", json!(0)), ("grocery_id", json!(id))],
            ));
        }
        self.store.write_changed(&rows)?;
        self.kitchen_changed();
        Ok(id)
    }

    // ------------------------------------------------------------ barcodes and products

    pub(super) fn barcodes(&self, grocery: &str) -> Result<Vec<String>> {
        let mut st = self.store.conn().prepare_cached(
            "SELECT id FROM grocery_barcode WHERE grocery_id = ?1 AND deleted = 0 ORDER BY id",
        )?;
        let v = st
            .query_map([grocery], |r| r.get(0))?
            .collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    /// The code as it is stored, and the entry it leads to if we have it. Refuses
    /// what isn't a barcode (a wrong digit makes the check digit wrong).
    pub fn find_barcode(&self, typed: &str) -> Result<BarcodeHit> {
        let code = barcode(typed)?;
        let grocery_id = self.one(
            // Food stored some EAN-13 as they came, with a 0 in front
            "SELECT g.id FROM grocery_barcode b JOIN grocery g ON g.id = b.grocery_id
             WHERE b.id IN (?1, '0' || ?1) AND b.deleted = 0 AND g.deleted = 0",
            [&code],
        )?;
        Ok(BarcodeHit { code, grocery_id })
    }

    /// Makes a barcode lead to an entry; one that led elsewhere moves.
    pub fn link_barcode(&mut self, typed: &str, grocery: &str) -> Result<()> {
        self.must_exist("grocery", grocery)?;
        let code = barcode(typed)?;
        let fields = vec![("deleted", json!(0)), ("grocery_id", json!(grocery))];
        self.store
            .write_changed(&[("grocery_barcode", code, fields)])
    }

    pub fn unlink_barcode(&mut self, code: &str) -> Result<()> {
        self.must_exist("grocery_barcode", code)?;
        self.store.delete("grocery_barcode", code)
    }

    /// A form filled in from Open Food Facts' answer about a code (their product
    /// JSON); None when they don't know it, or nothing useful about it.
    pub fn product_draft(&mut self, code: &str, answer: &str) -> Result<Option<GroceryDraft>> {
        let code = barcode(code)?;
        let v: Value = serde_json::from_str(answer).unwrap_or(Value::Null);
        let known = v["status"] == json!(1);
        let Some(p) = from_off(&v["product"], Some(&code)).filter(|_| known) else {
            return Ok(None);
        };
        let all = self.groceries()?;
        let name = product_name(&p.name, p.brand.as_deref());
        let mut d = empty_draft();
        if let Some(g) = guess_parent(&name, &all) {
            d.category = category(g).into();
            d.kind_of = Some(LinkView {
                id: g.id.clone(),
                title: g.name.clone(),
            });
        }
        d.name = capitalise(&name);
        d.brand = p.brand.unwrap_or_default();
        fill(&mut d, &p.nutrition);
        let units = product_units(p.pack_grams, p.liquid);
        d.grams_per_pack = units.get("förp").copied();
        d.grams_per_dl = units.get("dl").copied();
        d.printed_size = p.quantity;
        d.off_values = Some(json!(p.nutrition).to_string());
        d.barcode = Some(code);
        Ok(Some(d))
    }

    /// An empty form for a package nobody knows.
    pub fn own_product_draft(&self, code: &str) -> Result<GroceryDraft> {
        Ok(GroceryDraft {
            barcode: Some(barcode(code)?),
            ..empty_draft()
        })
    }
}

/// Open Food Facts' answer to a search by name, as hits with a barcode.
pub fn product_hits(answer: &str) -> Vec<ProductHit> {
    let v: Value = serde_json::from_str(answer).unwrap_or(Value::Null);
    let hits = v["hits"].as_array().cloned().unwrap_or_default();
    hits.iter()
        .filter_map(|h| from_off(h, None))
        .filter_map(|p| {
            Some(ProductHit {
                code: normalise_barcode(&p.code)?,
                name: product_name(&p.name, p.brand.as_deref()),
                size: p.quantity.unwrap_or_default(),
                kcal: p.nutrition.get("kcal").copied(),
            })
        })
        .collect()
}
