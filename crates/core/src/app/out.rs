//! Eating out: places and their dishes, with values per portion that the place gives,
//! that are guessed, or that are counted from what is on the plate (Food's
//! `server/dishes.ts` and `server/parts.ts`).
//!
//! A dish built from ingredients is counted whenever it is shown or logged, so it
//! follows the library. What was counted when it was saved is kept beside it, for when
//! its ingredients are gone.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use serde_json::{Value, json};

use super::log::nutrition_view;
use super::picks::amount_text;
use super::view::*;
use super::{App, json as parse_json, text};
use crate::food::balance::Facts;
use crate::food::dishes::{
    Built, DISH_KEYS, MAX_PARTS, Part, Place, count_built, count_parts, dish_portion, read_portion,
    search_out,
};
use crate::food::log::{default_amount, log_units};
use crate::food::nutrients::{Nutrition, resolve};
use crate::food::recipe_nutrition::{LineResult, LineStatus};
use crate::food::sv;
use crate::store::{Error, Fields, Result, new_id};

/// Dish id -> its values and facts per portion.
pub(super) type BuiltDishes = HashMap<String, (Nutrition, Facts)>;

fn key(name: &str) -> String {
    name.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn tidy_name(name: &str) -> Result<String> {
    let n = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if n.is_empty() {
        Err(Error::Bad("name".into()))
    } else {
        Ok(n)
    }
}

fn row(place: &Place, d: &crate::food::dishes::Dish) -> DishRow {
    DishRow {
        id: d.id.clone(),
        name: d.name.clone(),
        place: place.name.clone(),
        kcal: d.nutrition.get("kcal").copied(),
    }
}

pub(super) fn part_of(p: &PartDraft) -> Part {
    Part {
        grocery_id: p.grocery_id.clone(),
        sub_recipe_id: p.recipe_id.clone().filter(|_| p.grocery_id.is_none()),
        quantity: Some(p.amount),
        unit: p.unit.clone().filter(|_| p.grocery_id.is_some()),
        name: p.name.clone(),
    }
}

impl App {
    /// The dishes built from ingredients, as the library is now.
    pub(super) fn built(&mut self) -> Result<Arc<BuiltDishes>> {
        if self.built.is_none() {
            let mut dishes: Vec<Built> = vec![];
            {
                let mut st = self.store.conn().prepare_cached(
                    "SELECT d.id, d.restaurant_extra, p.grocery_id, p.sub_recipe_id, p.quantity, p.unit, p.name
                     FROM dish d JOIN dish_part p ON p.dish_id = d.id
                     WHERE d.source = 'built' AND p.deleted = 0 ORDER BY d.id, p.position, p.id",
                )?;
                let rows = st.query_map([], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, i64>(1)? == 1,
                        Part {
                            grocery_id: r.get(2)?,
                            sub_recipe_id: r.get(3)?,
                            quantity: r.get(4)?,
                            unit: r.get(5)?,
                            name: r.get::<_, Option<String>>(6)?.unwrap_or_default(),
                        },
                    ))
                })?;
                for r in rows {
                    let (id, extra, part) = r?;
                    if dishes.last().is_none_or(|d| d.id != id) {
                        dishes.push(Built {
                            id,
                            extra,
                            parts: vec![],
                        });
                    }
                    dishes.last_mut().unwrap().parts.push(part);
                }
            }
            let data = self.data()?;
            self.built = Some(Arc::new(count_built(&data, &dishes)));
        }
        Ok(self.built.clone().unwrap())
    }

    /// The places, or with something typed the dishes and places matching it.
    pub fn out(&mut self, q: &str) -> Result<OutView> {
        let all = self.places()?;
        let view = |p: &Place| PlaceRow {
            id: p.id.clone(),
            name: p.name.clone(),
            dishes: p.dishes.len() as i64,
        };
        if !q.trim().is_empty() {
            let found = search_out(&all, q, 60);
            return Ok(OutView {
                lately: vec![],
                places: found.places.iter().map(view).collect(),
                dishes: found
                    .dishes
                    .iter()
                    .map(|h| DishRow {
                        id: h.dish.id.clone(),
                        name: h.dish.name.clone(),
                        place: h.place_name.clone(),
                        kcal: h.dish.nutrition.get("kcal").copied(),
                    })
                    .collect(),
            });
        }
        let lately: Vec<String> = {
            let mut st = self.store.conn().prepare_cached(
                "SELECT d.place_id FROM log_entry l JOIN dish d ON d.id = l.dish_id
                 WHERE l.deleted = 0 GROUP BY d.place_id ORDER BY max(l.day) DESC, d.place_id LIMIT 4",
            )?;
            st.query_map([], |r| r.get(0))?
                .collect::<std::result::Result<_, _>>()?
        };
        Ok(OutView {
            lately: lately
                .iter()
                .filter_map(|id| all.iter().find(|p| &p.id == id))
                .map(view)
                .collect(),
            places: all.iter().map(view).collect(),
            dishes: vec![],
        })
    }

    /// A place with its dishes, those matching `q` if something is typed.
    pub fn place(&mut self, id: &str, q: &str) -> Result<PlaceView> {
        self.must_exist("place", id)?;
        let words: Vec<String> = q
            .to_lowercase()
            .split_whitespace()
            .map(Into::into)
            .collect();
        let p = self
            .places()?
            .into_iter()
            .find(|p| p.id == id)
            .ok_or_else(|| Error::Bad("no such place".into()))?;
        Ok(PlaceView {
            id: p.id.clone(),
            name: p.name.clone(),
            note: p.note.clone().unwrap_or_default(),
            count: p.dishes.len() as i64,
            dishes: p
                .dishes
                .iter()
                .filter(|d| {
                    let n = d.name.to_lowercase();
                    words.iter().all(|w| n.contains(w.as_str()))
                })
                .map(|d| row(&p, d))
                .collect(),
        })
    }

    /// The place with a name, in any case.
    fn place_named(&self, name: &str) -> Result<Option<String>> {
        let k = key(name);
        let mut st = self
            .store
            .conn()
            .prepare_cached("SELECT id, name FROM place WHERE deleted = 0 ORDER BY id")?;
        for r in st.query_map([], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?))
        })? {
            let (id, n) = r?;
            if key(&n.unwrap_or_default()) == k {
                return Ok(Some(id));
            }
        }
        Ok(None)
    }

    /// A new place, or another name and note for one. One place per name, however many
    /// restaurants it has.
    pub fn save_place(&mut self, id: Option<&str>, name: &str, note: &str) -> Result<String> {
        let name = tidy_name(name)?;
        if let Some(id) = id {
            self.must_exist("place", id)?;
        }
        if self.place_named(&name)?.is_some_and(|p| Some(&*p) != id) {
            return Err(Error::Bad("name_taken".into()));
        }
        let id = id.map_or_else(new_id, Into::into);
        self.store.write_changed(&[(
            "place",
            id.clone(),
            vec![
                ("deleted", json!(0)),
                ("name", json!(name)),
                ("note", text(note)),
            ],
        )])?;
        Ok(id)
    }

    /// Its dishes go with it; what was logged stays as it is.
    pub fn delete_place(&mut self, id: &str) -> Result<()> {
        self.must_exist("place", id)?;
        let dishes: Vec<String> = {
            let mut st = self
                .store
                .conn()
                .prepare_cached("SELECT id FROM dish WHERE place_id = ?1 AND deleted = 0")?;
            st.query_map([id], |r| r.get(0))?
                .collect::<std::result::Result<_, _>>()?
        };
        let gone = || vec![("deleted", json!(1))];
        let mut rows: Vec<Fields> = vec![("place", id.into(), gone())];
        rows.extend(dishes.into_iter().map(|d| ("dish", d, gone())));
        self.store.write_changed(&rows)?;
        self.kitchen_changed();
        Ok(())
    }

    pub fn dish_view(&mut self, id: &str) -> Result<DishView> {
        let d = self.dish_draft(Some(id), None)?;
        let place_id: Option<String> = self.one("SELECT place_id FROM dish WHERE id = ?1", [id])?;
        let (_, n, _) = self.dish(id)?;
        let lines = if d.source == "built" {
            count_parts(
                &*self.data()?,
                &d.parts.iter().map(part_of).collect::<Vec<_>>(),
            )
            .lines
        } else {
            vec![]
        };
        Ok(DishView {
            id: id.into(),
            name: d.name,
            place_id: place_id.unwrap_or_default(),
            place: d.place,
            note: d.note,
            kcal: n.get("kcal").copied(),
            nutrition: nutrition_view(&n, false),
            restaurant_extra: d.source == "built" && d.restaurant_extra,
            source: d.source,
            parts: d
                .parts
                .into_iter()
                .zip(lines)
                .map(|(p, l)| PartLine {
                    amount: part_text(&p),
                    name: p.name,
                    grocery_id: p.grocery_id,
                    recipe_id: p.recipe_id,
                    kcal: l.kcal,
                })
                .collect(),
        })
    }

    /// A dish for its editor; without an id a new one, at `place` if given.
    pub fn dish_draft(&mut self, id: Option<&str>, place: Option<&str>) -> Result<DishDraft> {
        let place_name = |app: &App, id: &str| -> Result<String> {
            Ok(app
                .one("SELECT name FROM place WHERE id = ?1", [id])?
                .unwrap_or_default())
        };
        let mut d = DishDraft {
            id: None,
            place: match place {
                Some(p) => place_name(self, p)?,
                None => String::new(),
            },
            name: String::new(),
            source: "guess".into(),
            note: String::new(),
            kcal: None,
            protein: None,
            fat: None,
            satfat: None,
            carbs: None,
            sugars: None,
            fiber: None,
            salt: None,
            restaurant_extra: true,
            parts: vec![],
        };
        let Some(id) = id else { return Ok(d) };
        self.must_exist("dish", id)?;
        type Row = (
            Option<String>,
            Option<String>,
            Option<String>,
            Option<String>,
            Option<String>,
            i64,
        );
        let (place, name, n, source, note, extra): Row = self.store.conn().query_row(
            "SELECT place_id, name, nutrition, source, note, restaurant_extra FROM dish WHERE id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
        )?;
        let n: Nutrition = parse_json(n).unwrap_or_default();
        let v = |k: &str| n.get(k).copied();
        d.id = Some(id.into());
        d.place = place_name(self, &place.unwrap_or_default())?;
        d.name = name.unwrap_or_default();
        d.source = source.unwrap_or_else(|| "guess".into());
        d.note = note.unwrap_or_default();
        d.restaurant_extra = extra == 1;
        (d.kcal, d.protein, d.fat, d.satfat) = (v("kcal"), v("protein"), v("fat"), v("satfat"));
        (d.carbs, d.sugars, d.fiber, d.salt) = (v("carbs"), v("sugars"), v("fiber"), v("salt"));
        if d.source == "built" {
            for p in self.dish_parts(id)? {
                d.parts.push(self.stored_part(p));
            }
        }
        Ok(d)
    }

    /// A part as it was saved, for an editor.
    pub(super) fn stored_part(&mut self, p: Part) -> PartDraft {
        let mut x = match (&p.grocery_id, &p.sub_recipe_id) {
            (None, None) => None,
            // gone from the library: it keeps its name
            (g, r) => self.part_draft(g.as_deref(), r.as_deref()).ok(),
        }
        .unwrap_or(PartDraft {
            grocery_id: p.grocery_id,
            recipe_id: p.sub_recipe_id,
            name: p.name,
            amount: 0.0,
            unit: None,
            units: vec![],
        });
        x.amount = p.quantity.unwrap_or(0.0);
        x.unit = p.unit;
        if let Some(u) = x.unit.clone().filter(|u| !x.units.contains(u)) {
            x.units.push(u);
        }
        x
    }

    /// An ingredient, or one of our recipes, to put on the plate: a usual amount of it.
    pub fn part_draft(&mut self, grocery: Option<&str>, recipe: Option<&str>) -> Result<PartDraft> {
        let data = self.data()?;
        if let Some(g) = grocery {
            let name = data
                .groceries
                .get(g)
                .map(|x| x.name.clone())
                .ok_or_else(|| Error::Bad("no such grocery".into()))?;
            let units = resolve(g, |i| data.entry(i)).units;
            let (amount, unit) = default_amount(&units);
            return Ok(PartDraft {
                grocery_id: Some(g.into()),
                recipe_id: None,
                name,
                amount,
                unit: Some(unit),
                units: log_units(&units),
            });
        }
        let r = recipe.ok_or_else(|| Error::Bad("no such recipe".into()))?;
        self.must_exist("recipe", r)?;
        Ok(PartDraft {
            grocery_id: None,
            recipe_id: Some(r.into()),
            name: self
                .one("SELECT title FROM recipe WHERE id = ?1", [r])?
                .unwrap_or_default(),
            amount: 1.0,
            unit: None,
            units: vec![],
        })
    }

    /// What a dish being built gives per portion.
    pub fn count_dish(&mut self, d: &DishDraft) -> Result<DishCount> {
        let parts: Vec<Part> = d.parts.iter().map(part_of).collect();
        let r = count_parts(&*self.data()?, &parts);
        let any = r.total.contains_key("kcal");
        let n = if any {
            dish_portion(&r.total, d.restaurant_extra)
        } else {
            Nutrition::new()
        };
        let v = |k: &str| n.get(k).copied();
        Ok(DishCount {
            kcal: v("kcal"),
            protein: v("protein").unwrap_or(0.0),
            carbs: v("carbs").unwrap_or(0.0),
            fat: v("fat").unwrap_or(0.0),
            parts: part_counts(&d.parts, &r.lines),
        })
    }

    /// Saves a dish; returns its id. Its place is made if there is none with that name.
    pub fn save_dish(&mut self, d: &DishDraft) -> Result<String> {
        let name = tidy_name(&d.name)?;
        let place_name = tidy_name(&d.place).map_err(|_| Error::Bad("place".into()))?;
        if let Some(id) = &d.id {
            self.must_exist("dish", id)?;
        }
        let built = d.source == "built";
        let (nutrition, facts) = match d.source.as_str() {
            "built" => {
                if d.parts.len() > MAX_PARTS
                    || d.parts
                        .iter()
                        .any(|p| !(p.amount.is_finite() && p.amount > 0.0))
                {
                    return Err(Error::Bad("amount".into()));
                }
                let id = "new".to_string();
                let one = Built {
                    id: id.clone(),
                    extra: d.restaurant_extra,
                    parts: d.parts.iter().map(part_of).collect(),
                };
                let (n, f) = count_built(&*self.data()?, &[one])
                    .remove(&id)
                    .ok_or_else(|| Error::Bad("parts".into()))?;
                (n, json!(f))
            }
            "menu" | "guess" => {
                let typed: Vec<(&str, f64)> = DISH_KEYS
                    .into_iter()
                    .zip([
                        d.kcal, d.protein, d.fat, d.satfat, d.carbs, d.sugars, d.fiber, d.salt,
                    ])
                    .filter_map(|(k, v)| Some((k, v?)))
                    .collect();
                if d.kcal.is_none() {
                    return Err(Error::Bad("kcal".into()));
                }
                let given: serde_json::Map<String, Value> = typed
                    .iter()
                    .map(|(k, v)| (k.to_string(), json!(v)))
                    .collect();
                // a value out of range must not disappear quietly
                let n = read_portion(&Value::Object(given))
                    .filter(|n| n.len() == typed.len())
                    .ok_or_else(|| Error::Bad("values".into()))?;
                (n, Value::Null)
            }
            _ => return Err(Error::Bad("source".into())),
        };
        let mut rows: Vec<Fields> = vec![];
        let place = match self.place_named(&place_name)? {
            Some(p) => p,
            None => {
                let p = new_id();
                rows.push((
                    "place",
                    p.clone(),
                    vec![("deleted", json!(0)), ("name", json!(place_name))],
                ));
                p
            }
        };
        let id = d.id.clone().unwrap_or_else(new_id);
        {
            let mut st = self
                .store
                .conn()
                .prepare_cached("SELECT id, name FROM dish WHERE place_id = ?1 AND deleted = 0")?;
            let mut there = st.query([&place])?;
            while let Some(r) = there.next()? {
                if r.get::<_, String>(0)? != id
                    && key(&r.get::<_, Option<String>>(1)?.unwrap_or_default()) == key(&name)
                {
                    return Err(Error::Bad("name_taken".into()));
                }
            }
        }
        rows.push((
            "dish",
            id.clone(),
            vec![
                ("deleted", json!(0)),
                ("place_id", json!(place)),
                ("name", json!(name)),
                ("nutrition", json!(nutrition)),
                ("source", json!(d.source)),
                ("note", text(&d.note)),
                (
                    "restaurant_extra",
                    json!(i64::from(!built || d.restaurant_extra)),
                ),
                ("facts", facts),
            ],
        ));
        // the parts keep their rows, in order; numbers of our own drop them
        let had: Vec<String> = {
            let mut st = self.store.conn().prepare_cached(
                "SELECT id FROM dish_part WHERE dish_id = ?1 AND deleted = 0 ORDER BY position, id",
            )?;
            st.query_map([&id], |r| r.get(0))?
                .collect::<std::result::Result<_, _>>()?
        };
        let parts: &[PartDraft] = if built { &d.parts } else { &[] };
        for (i, p) in parts.iter().enumerate() {
            let x = part_of(p);
            rows.push((
                "dish_part",
                had.get(i).cloned().unwrap_or_else(new_id),
                vec![
                    ("deleted", json!(0)),
                    ("dish_id", json!(id)),
                    ("position", json!(i)),
                    ("grocery_id", json!(x.grocery_id)),
                    ("sub_recipe_id", json!(x.sub_recipe_id)),
                    ("quantity", json!(x.quantity)),
                    ("unit", json!(x.unit)),
                    ("name", json!(x.name)),
                ],
            ));
        }
        for o in had.into_iter().skip(parts.len()) {
            rows.push(("dish_part", o, vec![("deleted", json!(1))]));
        }
        self.store.write_changed(&rows)?;
        self.kitchen_changed();
        Ok(id)
    }

    /// What was logged of it stays as it is.
    pub fn delete_dish(&mut self, id: &str) -> Result<()> {
        self.must_exist("dish", id)?;
        self.store.delete("dish", id)
    }

    pub fn restore_dish(&mut self, id: &str) -> Result<()> {
        self.store.write("dish", id, &[("deleted", json!(0))])
    }

    /// Places by name with their dishes by name; a built dish as its ingredients are now.
    pub(super) fn places(&mut self) -> Result<Vec<Place>> {
        use crate::food::dishes::{Dish, DishSource};
        let built = self.built()?;
        let mut out: Vec<Place> = {
            let mut st = self
                .store
                .conn()
                .prepare_cached("SELECT id, name, note FROM place WHERE deleted = 0")?;
            st.query_map([], |r| {
                Ok(Place {
                    id: r.get(0)?,
                    name: r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                    note: r.get(2)?,
                    dishes: vec![],
                })
            })?
            .collect::<std::result::Result<_, _>>()?
        };
        out.sort_by(|a, b| sv::cmp(&a.name, &b.name));
        let at: HashMap<String, usize> = out
            .iter()
            .enumerate()
            .map(|(i, p)| (p.id.clone(), i))
            .collect();
        let mut st = self.store.conn().prepare_cached(
            "SELECT place_id, id, name, nutrition FROM dish WHERE deleted = 0 AND place_id IS NOT NULL",
        )?;
        let rows = st.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, Option<String>>(3)?,
            ))
        })?;
        let mut touched = HashSet::new();
        for r in rows {
            let (place, id, name, n) = r?;
            let Some(&i) = at.get(&place) else { continue };
            touched.insert(i);
            out[i].dishes.push(Dish {
                nutrition: match built.get(&id) {
                    Some((n, _)) => n.clone(),
                    None => parse_json(n).unwrap_or_default(),
                },
                id,
                place_id: place,
                name: name.unwrap_or_default(),
                source: DishSource::Guess,
                note: None,
                restaurant_extra: false,
                parts: vec![],
            });
        }
        for i in touched {
            out[i].dishes.sort_by(|a, b| sv::cmp(&a.name, &b.name));
        }
        Ok(out)
    }
}

/// What each part gives, as counted.
pub(super) fn part_counts(parts: &[PartDraft], lines: &[LineResult]) -> Vec<PartCount> {
    parts
        .iter()
        .zip(lines)
        .map(|(p, l)| PartCount {
            amount: part_text(p),
            kcal: l.kcal,
            counted: matches!(
                l.status,
                LineStatus::Counted | LineStatus::Zero | LineStatus::Sub
            ),
        })
        .collect()
}

/// "2 dl", "1½ portioner"
pub(super) fn part_text(p: &PartDraft) -> String {
    let unit = match p.recipe_id {
        Some(_) if p.grocery_id.is_none() => Some("portion"),
        _ => p.unit.as_deref(),
    };
    amount_text(p.amount, unit)
}
