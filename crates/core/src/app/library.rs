//! The ingredient library: finding, showing and editing entries (Food's
//! `server/groceries.ts`, the Ingredienser pages).

use std::collections::HashMap;

use serde_json::{Value, json};

use super::log::{label, nutrition_view};
use super::view::*;
use super::{App, text};
use crate::food::balance::Color;
use crate::food::categories::{CATEGORIES, category_for_section, category_of, is_category};
use crate::food::format::{lang, unit_label};
use crate::food::groceries::{
    Grocery, Suggestion, TreeNode, build_tree, capitalise, grocery_path, kinds_under, names_of,
    path_of, search_names_of, suggest, with_descendants,
};
use crate::food::lmv;
use crate::food::nutrients::{
    Nutrition, NutritionSource, SORTABLE, Units, alcohol_vol, clean, fmt_amount, nutrient, resolve,
    weighed_units,
};
use crate::food::nutrition_edit::{apply_edits, edited_after};
use crate::food::products::{
    from_off, guess_parent, normalise_barcode, product_name, product_units,
};
use crate::food::quality::is_treat;
use crate::food::shopping::{is_section, name_key};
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
        plural: String::new(),
        brand: String::new(),
        category: "other".into(),
        parent: None,
        is_kind: false,
        color: None,
        shop_section: String::new(),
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
        other_weights: vec![],
        barcode: None,
        printed_size: None,
        known_values: None,
        lmv_id: None,
    }
}

/// The label rows of a draft from values per 100 g.
pub(super) fn fill(d: &mut GroceryDraft, n: &Nutrition) {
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
                name: c.shown().into(),
                count: all.iter().filter(|g| category(g) == c.key).count() as i64,
                section: c.section.into(),
                color: c.color.is_some(),
            })
            .filter(|c| c.count > 0)
            .collect())
    }

    /// The whole library by kind of food, each a tree; with a search, what matches and
    /// what that is under.
    pub fn library_tree(&mut self, q: &str) -> Result<Vec<LibraryGroup>> {
        let all = self.groceries()?;
        let k = name_key(q);
        let hit = |g: &Grocery| !k.is_empty() && search_names_of(g).iter().any(|n| n.contains(&k));
        let data = self.data()?;
        let kcal = |g: &Grocery| {
            resolve(&g.id, |i| data.entry(i))
                .nutrition
                .and_then(|n| n.get("kcal").copied())
        };
        let mut uses: HashMap<String, i64> = HashMap::new();
        {
            let mut st = self.store.conn().prepare_cached(
                "SELECT i.grocery_id, count(DISTINCT r.id) FROM ingredient i JOIN recipe r ON r.id = i.recipe_id
                 WHERE i.deleted = 0 AND r.deleted = 0 AND i.grocery_id IS NOT NULL GROUP BY i.grocery_id",
            )?;
            for r in st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))? {
                let (id, n) = r?;
                uses.insert(id, n);
            }
        }
        fn walk(
            nodes: Vec<TreeNode>,
            depth: i64,
            all: bool,
            hit: &dyn Fn(&Grocery) -> bool,
            kcal: &dyn Fn(&Grocery) -> Option<f64>,
            uses: &HashMap<String, i64>,
            out: &mut Vec<LibraryItem>,
        ) {
            for n in nodes {
                let at = out.len();
                let h = hit(&n.item);
                out.push(LibraryItem {
                    depth,
                    uses: uses.get(&n.item.id).copied().unwrap_or(0),
                    hit: h,
                    kcal: kcal(&n.item),
                    id: n.item.id,
                    name: n.item.name,
                    brand: n.item.brand,
                });
                walk(n.children, depth + 1, all, hit, kcal, uses, out);
                // nothing here or under it
                if !all && !h && out.len() == at + 1 {
                    out.pop();
                }
            }
        }
        Ok(CATEGORIES
            .iter()
            .filter_map(|c| {
                let here: Vec<Grocery> = all
                    .iter()
                    .filter(|g| category(g) == c.key)
                    .cloned()
                    .collect();
                let mut items = vec![];
                walk(
                    build_tree(&here),
                    0,
                    k.is_empty(),
                    &hit,
                    &kcal,
                    &uses,
                    &mut items,
                );
                (!items.is_empty()).then(|| LibraryGroup {
                    key: c.key.into(),
                    name: c.shown().into(),
                    count: here.len() as i64,
                    items,
                })
            })
            .collect())
    }

    /// The entries with values of their own by a nutrient, most or least first: per
    /// 100 g, or per 100 kcal.
    pub fn library_rank(
        &mut self,
        key: &str,
        least: bool,
        per_kcal: bool,
        cat: Option<&str>,
        q: &str,
    ) -> Result<Vec<RankRow>> {
        let unit = nutrient(key)
            .filter(|_| SORTABLE.iter().any(|(k, _)| *k == key))
            .ok_or_else(|| Error::Bad("nutrient".into()))?
            .unit;
        let all = self.groceries()?;
        let data = self.data()?;
        let per_kcal = per_kcal && key != "kcal";
        let mut v: Vec<(f64, &Grocery, Option<f64>)> = all
            .iter()
            .filter(|g| cat.is_none_or(|c| category(g) == c))
            .filter_map(|g| {
                let n = data.entry(&g.id)?.nutrition.as_ref()?;
                let x = *n.get(key)?;
                let kcal = n.get("kcal").copied();
                let x = if per_kcal {
                    // hardly any energy says nothing about what is in it
                    x * 100.0 / kcal.filter(|k| *k >= 15.0)?
                } else {
                    x
                };
                Some((x, g, kcal))
            })
            .collect();
        v.sort_by(|a, b| {
            let by = a.0.total_cmp(&b.0);
            (if least { by } else { by.reverse() }).then_with(|| sv::cmp(&a.1.name, &b.1.name))
        });
        v.truncate(60);
        let most = v.iter().map(|x| x.0.abs()).fold(0.0, f64::max);
        let k = name_key(q);
        Ok(v.into_iter()
            .filter(|(_, g, _)| k.is_empty() || name_key(&g.name).contains(&k))
            .map(|(x, g, kcal)| RankRow {
                id: g.id.clone(),
                name: g.name.clone(),
                value: format!("{} {unit}", fmt_amount(x, lang())),
                share: if most > 0.0 { x.abs() / most } else { 0.0 },
                category: category_of(Some(category(g))).shown().into(),
                kcal,
            })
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
                    .unwrap_or_else(|| category_of(Some(category(&g))).shown().into()),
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
        let link = |g: &Grocery| LinkView {
            id: g.id.clone(),
            title: g.name.clone(),
        };
        let kinds = kinds_under(&all, id);
        // the entry the values are from says where it got them
        let values = self.values_of(r.from.as_deref().unwrap_or(id))?;
        let own = r.from.as_deref() == Some(id);
        Ok(GroceryView {
            usual,
            source_name: values
                .lmv_id
                .and_then(lmv::food)
                .filter(|f| Some(f.name) == values.lmv_name.as_deref())
                .map(|f| f.shown().to_string())
                .or(values.lmv_name.clone())
                .or(values.off_code.clone()),
            by_hand: values
                .edited
                .iter()
                .filter_map(|k| nutrient(k))
                .map(|n| n.shown().to_string())
                .collect(),
            values_note: values.note,
            own_values: own,
            lmv_id: values.lmv_id.filter(|_| own),
            off_code: values.off_code.filter(|_| own),
            parent: g
                .parent_id
                .as_ref()
                .and_then(|p| all.iter().find(|x| x.id == *p))
                .map(link),
            is_kind: g.is_kind,
            under: {
                let mut v: Vec<&Grocery> = all
                    .iter()
                    .filter(|x| {
                        x.parent_id.as_deref() == Some(id) && !kinds.iter().any(|k| k.id == x.id)
                    })
                    .collect();
                v.sort_by(|a, b| sv::cmp(&a.name, &b.name));
                v.into_iter().map(link).collect()
            },
            parts: self.part_lines(id)?,
            uses: self.uses(id)?,
            id: id.into(),
            name: g.name.clone(),
            plural: g.plural.clone(),
            path: grocery_path(&all, g),
            above: {
                let path = path_of(&all, id);
                path[..path.len().saturating_sub(1)]
                    .iter()
                    .map(|g| link(g))
                    .collect()
            },
            category: category_of(Some(category(g))).shown().into(),
            category_key: category(g).into(),
            color: g.color.clone(),
            treat: r.nutrition.as_ref().is_some_and(is_treat),
            brand: g.brand.clone(),
            nutrition: r.nutrition.as_ref().and_then(|n| nutrition_view(n, false)),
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
                        unit_label(u, lang(), false),
                        fmt_amount(*grams, lang())
                    )
                })
                .collect(),
            barcodes: self.barcodes(id)?,
            kinds: kinds.into_iter().map(link).collect(),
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
        d.plural = g.plural.clone().unwrap_or_default();
        d.category = category(g).into();
        d.parent = g
            .parent_id
            .as_ref()
            .and_then(|p| all.iter().find(|x| x.id == *p))
            .map(|p| LinkView {
                id: p.id.clone(),
                title: p.name.clone(),
            });
        d.is_kind = g.is_kind;
        d.color = g.color.clone();
        d.shop_section = g.shop_section.clone();
        d.other_weights = e
            .units
            .iter()
            .filter(|(u, _)| !["dl", "st", "förp"].contains(&u.as_str()))
            .map(|(u, g)| UnitWeight {
                unit: u.clone(),
                grams: Some(*g),
            })
            .collect();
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
        let brand = Some(d.brand.trim()).filter(|b| !b.is_empty());
        let plural = capitalise(d.plural.trim());
        // two with the same name could not be told apart; what was so already may stay
        let mine: Vec<String> = [&name, &plural]
            .into_iter()
            .filter(|n| !n.is_empty())
            .map(|n| name_key(n))
            .collect();
        let had = old.map(names_of).unwrap_or_default();
        let same_brand = |g: &Grocery| {
            g.brand.as_deref().map(name_key).unwrap_or_default()
                == brand.map(name_key).unwrap_or_default()
        };
        if all.iter().any(|g| {
            Some(&g.id) != d.id.as_ref()
                && same_brand(g)
                && names_of(g)
                    .iter()
                    .any(|n| mine.contains(n) && !had.contains(n))
        }) {
            return Err(Error::Bad("grocery_taken".into()));
        }
        let parent = match &d.parent {
            Some(p) => Some(
                all.iter()
                    .find(|g| g.id == p.id)
                    .ok_or_else(|| Error::Bad("no such grocery".into()))?,
            ),
            None => None,
        };
        if let (Some(p), Some(g)) = (parent, old)
            && with_descendants(&all, &g.id).contains(&p.id)
        {
            return Err(Error::Bad("parent_loop".into()));
        }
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
            ("plural", text(&plural)),
            ("parent_id", json!(parent.map(|p| &p.id))),
            ("is_kind", json!(i64::from(parent.is_some() && d.is_kind))),
        ];
        let cat = category_of(Some(&d.category));
        // a new one in the same place as what it is under is what that is
        let like = parent.filter(|p| old.is_none() && category(p) == d.category);
        f.push((
            "shop_section",
            json!(match like {
                Some(p) if d.shop_section.is_empty() => p.shop_section.as_str(),
                _ if is_section(Some(&d.shop_section)) => d.shop_section.as_str(),
                _ => cat.section,
            }),
        ));
        let moved = old.is_none_or(|g| category(g) != d.category);
        if moved {
            f.push((
                "food_group",
                like.map_or(json!(cat.group), |p| json!(p.food_group)),
            ));
        }
        if cat.color.is_some() {
            let c = d.color.as_deref().filter(|c| Color::parse(c).is_some());
            let c = c.or_else(|| like.and_then(|p| p.color.as_deref()));
            f.push(("color", json!(c)));
        } else if moved {
            f.push(("color", Value::Null));
        }
        if old.is_none() {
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
        // a new one starts from what its source knows, an old entry from its own values
        let known: Nutrition = match &old {
            Some(_) => entry.nutrition.clone().unwrap_or_default(),
            None => super::json(d.known_values.clone())
                .map(|n| clean(&n))
                .unwrap_or_default(),
        };
        let was_vol = known.get("alcohol").copied().map(alcohol_vol);
        let vol = d.alcohol_vol.filter(|v| Some(*v) != was_vol);
        if vol.is_some_and(|v| !(0.0..=100.0).contains(&v)) {
            return Err(Error::Bad("values".into()));
        }
        let mut drop_parts = false;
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
            // changed by hand: where the rest comes from is kept, and which were changed
            let was = self.values_of(&id)?;
            let mut keys = dirty.clone();
            if vol.is_some() {
                keys.push("alcohol");
            }
            let edited = |before: &[String]| {
                let before: Vec<&str> = before.iter().map(String::as_str).collect();
                let e = edited_after(&before, &keys);
                json!((!e.is_empty()).then_some(e))
            };
            if entry.nutrition_source == Some(NutritionSource::Lmv) || was.off_code.is_some() {
                f.push(("nutrition_edited", edited(&was.edited)));
            } else if let Some(food) = d.lmv_id.filter(|_| old.is_none()).and_then(lmv::food) {
                f.extend([
                    ("nutrition_source", json!("lmv")),
                    ("lmv_id", json!(food.nr)),
                    ("lmv_name", json!(food.name)),
                    ("nutrition_edited", edited(&[])),
                ]);
            } else {
                f.push(("nutrition_source", json!("label")));
                if old.is_none() && d.known_values.is_some() {
                    f.push(("off_code", json!(code)));
                    f.push(("nutrition_edited", edited(&[])));
                }
                // no longer counted from what it was made of
                f.push(("parts_weight", Value::Null));
                drop_parts = true;
            }
        }
        let mut rows = vec![("grocery", id.clone(), f)];
        if let Some(g) = old {
            if drop_parts {
                rows.extend(self.without_parts(&g.id)?);
            }
            if g.name != name {
                rows.extend(self.relink(&g.id, &g.id, &name)?);
            }
        }
        let none = Units::new();
        let units = if old.is_some() { &entry.units } else { &none };
        let others = d.other_weights.iter().map(|w| (w.unit.as_str(), w.grams));
        for (unit, grams) in [
            ("dl", d.grams_per_dl),
            ("st", d.grams_per_piece),
            ("förp", d.grams_per_pack),
        ]
        .into_iter()
        .chain(others)
        {
            if !weighed_units().contains(&unit) && !units.contains_key(unit) {
                return Err(Error::Bad("weight".into()));
            }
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
            d.is_kind = true;
            d.shop_section = g.shop_section.clone();
            d.color = g.color.clone();
            d.parent = Some(LinkView {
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
        d.known_values = Some(json!(p.nutrition).to_string());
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
