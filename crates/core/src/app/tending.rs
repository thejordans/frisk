//! Tending the library (Food's "Hantera"): removing and merging ingredients, values
//! from Livsmedelsverket or a package, counting one as nothing, and ingredients made
//! of others (Food's `server/groceries.ts`, `NutritionSheets.svelte`, `server/parts.ts`).

use std::collections::BTreeSet;

use serde_json::{Value, json};

use super::library::fill;
use super::out::{part_counts, part_of, part_text};
use super::view::*;
use super::{App, json as parse_json};
use crate::food::dishes::{Composed, MAX_PARTS, Part, count_parts, needs, per100};
use crate::food::format::lang;
use crate::food::groceries::with_descendants;
use crate::food::lmv;
use crate::food::nutrients::{Nutrition, NutritionSource, clean, fmt_amount, nutrient, resolve};
use crate::food::nutrition_edit::diff_values;
use crate::food::products::{from_off, normalise_barcode};
use crate::food::refs::rename_refs;
use crate::store::{Error, Fields, Result, kitchen, new_id};

/// Where an entry's own values come from.
#[derive(Default)]
pub(super) struct Values {
    pub(super) lmv_id: Option<i64>,
    pub(super) lmv_name: Option<String>,
    pub(super) off_code: Option<String>,
    pub(super) note: Option<String>,
    /// Keys changed by hand since.
    pub(super) edited: Vec<String>,
}

/// Everything that says what an entry's values are; taking others sets them all.
const VALUES: [&str; 8] = [
    "nutrition",
    "nutrition_source",
    "nutrition_note",
    "nutrition_edited",
    "lmv_id",
    "lmv_name",
    "off_code",
    "parts_weight",
];

fn values_row(id: &str, set: &[(&str, Value)]) -> Fields<'static> {
    let of = |k: &str| {
        set.iter()
            .find(|(c, _)| *c == k)
            .map_or(Value::Null, |(_, v)| v.clone())
    };
    (
        "grocery",
        id.into(),
        VALUES.iter().map(|k| (*k, of(k))).collect(),
    )
}

/// Points what is stored as JSON (what was picked for a log entry, a choice waiting on
/// a list) at another entry, by its name. Whether anything was changed.
fn retarget(v: &mut Value, from: &str, into: &str, name: &str) -> bool {
    match v {
        Value::Array(a) => a
            .iter_mut()
            .fold(false, |c, x| retarget(x, from, into, name) | c),
        Value::Object(o) => {
            let here = o.values().any(|x| x.as_str() == Some(from));
            let mut changed = false;
            for (k, x) in o.iter_mut() {
                if here && k == "name" {
                    *x = json!(name);
                } else {
                    changed |= retarget(x, from, into, name);
                }
            }
            changed
        }
        Value::String(s) if s == from => {
            *v = json!(into);
            true
        }
        _ => false,
    }
}

pub fn lmv_search(q: &str) -> Vec<LmvFood> {
    lmv::search(q, 60)
        .into_iter()
        .map(|f| LmvFood {
            nr: f.nr,
            name: f.shown().into(),
            kcal: f.kcal(),
        })
        .collect()
}

fn lmv_food(nr: i64) -> Result<&'static lmv::Food> {
    lmv::food(nr).ok_or_else(|| Error::Bad("no such food".into()))
}

impl App {
    fn ids(&self, sql: &str, id: &str) -> Result<Vec<String>> {
        let mut st = self.store.conn().prepare_cached(sql)?;
        let v = st
            .query_map([id], |r| r.get(0))?
            .collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    pub(super) fn values_of(&self, id: &str) -> Result<Values> {
        let mut st = self.store.conn().prepare_cached(
            "SELECT lmv_id, lmv_name, off_code, nutrition_note, nutrition_edited FROM grocery WHERE id = ?1",
        )?;
        let mut rows = st.query([id])?;
        let Some(r) = rows.next()? else {
            return Ok(Values::default());
        };
        Ok(Values {
            lmv_id: r.get(0)?,
            lmv_name: r.get(1)?,
            off_code: r.get(2)?,
            note: r.get(3)?,
            edited: parse_json(r.get(4)?).unwrap_or_default(),
        })
    }

    /// How many recipes, dishes and composed ingredients have it.
    pub(super) fn uses(&self, id: &str) -> Result<i64> {
        Ok(self
            .one(
                "SELECT (SELECT count(DISTINCT r.id) FROM ingredient i JOIN recipe r ON r.id = i.recipe_id WHERE i.grocery_id = ?1 AND i.deleted = 0 AND r.deleted = 0)
                      + (SELECT count(DISTINCT d.id) FROM dish_part p JOIN dish d ON d.id = p.dish_id WHERE p.grocery_id = ?1 AND p.deleted = 0 AND d.deleted = 0)
                      + (SELECT count(DISTINCT g.id) FROM grocery_part p JOIN grocery g ON g.id = p.grocery_id WHERE p.part_id = ?1 AND p.deleted = 0 AND g.deleted = 0)",
                [id],
            )?
            .unwrap_or(0))
    }

    // ------------------------------------------------------------ names, merging, removing

    /// What uses `from` uses `into` instead, called `name`; the same entry: only its name
    /// is new. Steps point at ingredients by name, so they follow.
    pub(super) fn relink(
        &self,
        from: &str,
        into: &str,
        name: &str,
    ) -> Result<Vec<Fields<'static>>> {
        let mut out: Vec<Fields> = vec![];
        for r in self.ids(
            "SELECT DISTINCT recipe_id FROM ingredient WHERE grocery_id = ?1 AND deleted = 0 AND recipe_id IS NOT NULL",
            from,
        )? {
            let lines = self.lines(&r)?;
            let was: Vec<String> = lines.iter().map(|l| l.row.name.clone()).collect();
            let is: Vec<String> = lines
                .iter()
                .map(|l| match l.row.grocery_id.as_deref() == Some(from) {
                    true => name.to_string(),
                    false => l.row.name.clone(),
                })
                .collect();
            for (id, s) in self.steps(&r)? {
                out.push((
                    "step",
                    id,
                    vec![("text", json!(rename_refs(&s.text, &was, &is)))],
                ));
            }
        }
        for (tbl, col) in [
            ("ingredient", "grocery_id"),
            ("list_item", "grocery_id"),
            ("dish_part", "grocery_id"),
        ] {
            for id in self.ids(
                &format!("SELECT id FROM {tbl} WHERE {col} = ?1 AND deleted = 0"),
                from,
            )? {
                out.push((tbl, id, vec![(col, json!(into)), ("name", json!(name))]));
            }
        }
        Ok(out)
    }

    /// Only one that nothing is made with; it is merged with another otherwise. What
    /// was under it moves up, and keeps the values it had from it.
    pub fn delete_grocery(&mut self, id: &str) -> Result<()> {
        self.must_exist("grocery", id)?;
        if self.uses(id)? > 0 {
            return Err(Error::Bad("in_use".into()));
        }
        let all = self.groceries()?;
        let data = self.data()?;
        let g = all
            .iter()
            .find(|g| g.id == id)
            .ok_or_else(|| Error::Bad("no such grocery".into()))?;
        let above = g
            .parent_id
            .as_ref()
            .filter(|p| all.iter().any(|x| x.id == **p));
        let own = data.entry(id).cloned().unwrap_or_default();
        let mut rows: Vec<Fields> = vec![("grocery", id.into(), vec![("deleted", json!(1))])];
        rows.extend(self.without_parts(id)?);
        for c in all.iter().filter(|c| c.parent_id.as_deref() == Some(id)) {
            rows.push((
                "grocery",
                c.id.clone(),
                vec![
                    ("parent_id", json!(above)),
                    (
                        "is_kind",
                        json!(i64::from(c.is_kind && g.is_kind && above.is_some())),
                    ),
                ],
            ));
            let Some(e) = data.entry(&c.id) else { continue };
            if e.nutrition_source.is_none() && own.nutrition_source.is_some() {
                rows.push(self.copied_values(id, &c.id, own.nutrition.as_ref())?);
            }
            let has = resolve(&c.id, |i| data.entry(i)).units;
            for (unit, grams) in &own.units {
                if has.get(unit) == Some(grams) && !e.units.contains_key(unit) {
                    rows.push(unit_row(&c.id, unit, *grams));
                }
            }
        }
        self.store.write_changed(&rows)?;
        self.kitchen_changed();
        Ok(())
    }

    /// One entry's values and where they come from, on another. `n`: as counted now.
    fn copied_values(
        &self,
        from: &str,
        to: &str,
        n: Option<&Nutrition>,
    ) -> Result<Fields<'static>> {
        let v = self.values_of(from)?;
        let source: Option<String> =
            self.one("SELECT nutrition_source FROM grocery WHERE id = ?1", [from])?;
        Ok(values_row(
            to,
            &[
                ("nutrition", json!(n)),
                ("nutrition_source", json!(source)),
                ("nutrition_note", json!(v.note)),
                (
                    "nutrition_edited",
                    json!((!v.edited.is_empty()).then_some(v.edited)),
                ),
                ("lmv_id", json!(v.lmv_id)),
                ("lmv_name", json!(v.lmv_name)),
                ("off_code", json!(v.off_code)),
            ],
        ))
    }

    /// For duplicates ("Gullök" and "Gul lök"): `from` becomes part of `into`, which
    /// keeps its own name, place and values and gets what it lacks. Recipes, lists,
    /// dishes, what was logged, barcodes and usual kinds follow.
    pub fn merge_groceries(&mut self, from: &str, into: &str) -> Result<()> {
        self.must_exist("grocery", from)?;
        self.must_exist("grocery", into)?;
        if from == into {
            return Err(Error::Bad("same grocery".into()));
        }
        let all = self.groceries()?;
        let data = self.data()?;
        let find = |id: &str| {
            all.iter()
                .find(|g| g.id == id)
                .ok_or_else(|| Error::Bad("no such grocery".into()))
        };
        let (source, target) = (find(from)?, find(into)?);
        let mut rows = self.relink(from, into, &target.name)?;

        // ---- the entry itself
        let mut f: Vec<(&str, Value)> = vec![];
        if with_descendants(&all, from).contains(into) {
            // into one under it: that one takes its place in the tree
            f.push(("parent_id", json!(source.parent_id)));
            f.push((
                "is_kind",
                json!(i64::from(target.is_kind && source.is_kind)),
            ));
        }
        if target.plural.is_none() && source.name == target.name {
            f.push(("plural", json!(source.plural)));
        }
        if target.color.is_none() {
            f.push(("color", json!(source.color)));
        }
        rows.push(("grocery", into.into(), f));
        let (theirs, mine) = (
            data.entry(from).cloned().unwrap_or_default(),
            data.entry(into).cloned().unwrap_or_default(),
        );
        let made = kitchen::composed(&self.store)?;
        let parts = made.iter().find(|c| c.id == from);
        rows.extend(self.without_parts(from)?);
        if mine.nutrition_source.is_none() && theirs.nutrition_source.is_some() {
            let mut v = self.copied_values(from, into, theirs.nutrition.as_ref())?;
            // what it is made of comes along, unless that is what it is merged into
            if let Some(c) = parts.filter(|c| !needs(&data, &made, &c.parts, into)) {
                v.2.retain(|(k, _)| *k != "parts_weight");
                v.2.push(("parts_weight", json!(c.weight)));
                rows.extend(part_rows(into, &c.parts, &[]));
            }
            rows.push(v);
        }
        for (unit, grams) in &theirs.units {
            if !mine.units.contains_key(unit) {
                rows.push(unit_row(into, unit, *grams));
            }
        }
        for c in all
            .iter()
            .filter(|c| c.parent_id.as_deref() == Some(from) && c.id != into)
        {
            rows.push(("grocery", c.id.clone(), vec![("parent_id", json!(into))]));
        }

        // ---- what points at it
        for (tbl, sql) in [
            (
                "grocery_barcode",
                "SELECT id FROM grocery_barcode WHERE grocery_id = ?1 AND deleted = 0",
            ),
            (
                "log_entry",
                "SELECT id FROM log_entry WHERE grocery_id = ?1 AND deleted = 0",
            ),
        ] {
            for id in self.ids(sql, from)? {
                rows.push((tbl, id, vec![("grocery_id", json!(into))]));
            }
        }
        for (tbl, col) in [("log_entry", "picks"), ("list_choice", "options")] {
            for id in self.ids(
                &format!("SELECT id FROM {tbl} WHERE deleted = 0 AND instr({col}, ?1) > 0"),
                from,
            )? {
                let v: Option<Value> =
                    parse_json(self.one(&format!("SELECT {col} FROM {tbl} WHERE id = ?1"), [&id])?);
                if let Some(mut v) = v
                    && retarget(&mut v, from, into, &target.name)
                {
                    rows.push((tbl, id, vec![(col, v)]));
                }
            }
        }
        let mut st = self.store.conn().prepare_cached(
            "SELECT id, grocery_id FROM grocery_part WHERE part_id = ?1 AND deleted = 0",
        )?;
        let in_others = st
            .query_map([from], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?))
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        drop(st);
        // made of what it is merged with: its values stay as they are now
        if in_others.iter().any(|(_, of)| of.as_deref() == Some(into)) {
            rows.push(self.copied_values(into, into, mine.nutrition.as_ref())?);
            rows.extend(self.without_parts(into)?);
        }
        for (id, of) in in_others {
            if of.as_deref() != Some(into) && of.as_deref() != Some(from) {
                rows.push(("grocery_part", id, vec![("part_id", json!(into))]));
            }
        }
        let usual = self.usual()?;
        for (of, kind) in &usual {
            if kind == from && of != from {
                rows.push((
                    "kind_pref",
                    of.clone(),
                    match of == into {
                        true => vec![("deleted", json!(1))],
                        false => vec![("kind_id", json!(into))],
                    },
                ));
            }
        }
        if let Some(kind) = usual.get(from) {
            rows.push(("kind_pref", from.into(), vec![("deleted", json!(1))]));
            if kind != into && !usual.contains_key(into) {
                rows.push((
                    "kind_pref",
                    into.into(),
                    vec![("deleted", json!(0)), ("kind_id", json!(kind))],
                ));
            }
        }
        rows.push(("grocery", from.into(), vec![("deleted", json!(1))]));
        self.store.write_changed(&rows)?;
        self.kitchen_changed();
        Ok(())
    }

    // ------------------------------------------------------------ values from elsewhere

    fn offer(
        &mut self,
        id: &str,
        lmv_id: Option<i64>,
        name: String,
        next: Nutrition,
    ) -> Result<ValuesOffer> {
        self.must_exist("grocery", id)?;
        let data = self.data()?;
        let now = data
            .entry(id)
            .and_then(|e| e.nutrition.clone())
            .unwrap_or_default();
        let edited = self.values_of(id)?.edited;
        let show = |k: &str, v: Option<f64>| match (v, nutrient(k)) {
            (Some(v), Some(n)) => format!("{} {}", fmt_amount(v, lang()), n.unit),
            _ => "–".into(),
        };
        Ok(ValuesOffer {
            lmv_id,
            name,
            changes: diff_values(&now, &next)
                .into_iter()
                .map(|c| ValueChange {
                    name: nutrient(&c.key)
                        .map_or(c.key.as_str(), |n| n.shown())
                        .into(),
                    from: show(&c.key, c.from),
                    to: show(&c.key, c.to),
                    by_hand: edited.contains(&c.key),
                })
                .collect(),
            values: json!(next).to_string(),
            ends_parts: kitchen::composed(&self.store)?.iter().any(|c| c.id == id),
        })
    }

    pub fn offer_lmv(&mut self, id: &str, nr: i64) -> Result<ValuesOffer> {
        let f = lmv_food(nr)?;
        self.offer(id, Some(nr), f.shown().into(), f.nutrition())
    }

    /// From Open Food Facts' answer about a code; None without energy.
    pub fn offer_product(
        &mut self,
        id: &str,
        code: &str,
        answer: &str,
    ) -> Result<Option<ValuesOffer>> {
        let code = normalise_barcode(code).ok_or_else(|| Error::Bad("barcode".into()))?;
        let v: Value = serde_json::from_str(answer).unwrap_or(Value::Null);
        let known = v["status"] == json!(1);
        let n = from_off(&v["product"], Some(&code))
            .filter(|_| known)
            .map(|p| clean(&p.nutrition))
            .filter(|n| n.contains_key("kcal"));
        n.map(|n| self.offer(id, None, code, n)).transpose()
    }

    /// The offered values instead of its own; changes made by hand go with the old ones.
    pub fn take_values(&mut self, id: &str, o: &ValuesOffer) -> Result<()> {
        self.must_exist("grocery", id)?;
        let mut set = match o.lmv_id {
            Some(nr) => {
                let f = lmv_food(nr)?;
                vec![
                    ("nutrition", json!(f.nutrition())),
                    ("nutrition_source", json!("lmv")),
                    ("lmv_id", json!(nr)),
                    ("lmv_name", json!(f.name)),
                ]
            }
            None => {
                let n = clean(&parse_json(Some(o.values.clone())).unwrap_or_default());
                if !n.contains_key("kcal") {
                    return Err(Error::Bad("kcal".into()));
                }
                vec![
                    ("nutrition", json!(n)),
                    ("nutrition_source", json!("label")),
                    ("off_code", json!(o.name)),
                ]
            }
        };
        self.set_values(id, &mut set)
    }

    fn set_values(&mut self, id: &str, set: &mut Vec<(&str, Value)>) -> Result<()> {
        let mut rows = vec![values_row(id, set)];
        rows.extend(self.without_parts(id)?);
        self.store.write_changed(&rows)?;
        self.kitchen_changed();
        Ok(())
    }

    pub fn count_as_zero(&mut self, id: &str) -> Result<()> {
        self.must_exist("grocery", id)?;
        self.set_values(id, &mut vec![("nutrition_source", json!("zero"))])
    }

    /// No values of its own any more: those of what it is under, if that has any.
    pub fn clear_values(&mut self, id: &str) -> Result<()> {
        self.must_exist("grocery", id)?;
        self.set_values(id, &mut vec![])
    }

    /// A new ingredient's form with a food's values, and its name if there is none.
    pub fn fill_from_lmv(&mut self, mut d: GroceryDraft, nr: i64) -> Result<GroceryDraft> {
        let f = lmv_food(nr)?;
        if d.name.trim().is_empty() {
            d.name = f.shown().into();
        }
        let n = f.nutrition();
        fill(&mut d, &n);
        d.known_values = Some(json!(n).to_string());
        d.lmv_id = Some(nr);
        Ok(d)
    }

    // ------------------------------------------------------------ made of others

    fn parts(&self, id: &str) -> Result<Option<Composed>> {
        Ok(kitchen::composed(&self.store)?
            .into_iter()
            .find(|c| c.id == id))
    }

    pub(super) fn without_parts(&self, id: &str) -> Result<Vec<Fields<'static>>> {
        Ok(self
            .ids(
                "SELECT id FROM grocery_part WHERE grocery_id = ?1 AND deleted = 0",
                id,
            )?
            .into_iter()
            .map(|p| ("grocery_part", p, vec![("deleted", json!(1))]))
            .collect())
    }

    pub(super) fn part_lines(&mut self, id: &str) -> Result<Vec<PartLine>> {
        let Some(c) = self.parts(id)? else {
            return Ok(vec![]);
        };
        let lines = count_parts(&*self.data()?, &c.parts).lines;
        Ok(c.parts
            .into_iter()
            .zip(lines)
            .map(|(p, l)| {
                let p = self.stored_part(p);
                PartLine {
                    amount: part_text(&p),
                    name: p.name,
                    grocery_id: p.grocery_id,
                    recipe_id: None,
                    kcal: l.kcal,
                }
            })
            .collect())
    }

    /// What an ingredient is made of, for its editor.
    pub fn made_of(&mut self, id: &str) -> Result<MadeOf> {
        self.must_exist("grocery", id)?;
        let c = self.parts(id)?;
        Ok(MadeOf {
            id: id.into(),
            name: self
                .one("SELECT name FROM grocery WHERE id = ?1", [id])?
                .unwrap_or_default(),
            weight: c.as_ref().and_then(|c| c.weight),
            parts: c
                .map(|c| c.parts)
                .unwrap_or_default()
                .into_iter()
                .map(|p| self.stored_part(p))
                .collect(),
        })
    }

    pub fn count_made_of(&mut self, d: &MadeOf) -> Result<MadeOfCount> {
        let parts: Vec<Part> = d.parts.iter().map(part_of).collect();
        let r = count_parts(&*self.data()?, &parts);
        let n = per100(&r.total, r.grams, d.weight).unwrap_or_default();
        let v = |k: &str| n.get(k).copied();
        Ok(MadeOfCount {
            kcal: v("kcal"),
            protein: v("protein").unwrap_or(0.0),
            carbs: v("carbs").unwrap_or(0.0),
            fat: v("fat").unwrap_or(0.0),
            grams: r.grams,
            parts: part_counts(&d.parts, &r.lines),
        })
    }

    /// Counts an ingredient's values from these from now on. No parts: it stops, and the
    /// values stay as they are.
    pub fn save_made_of(&mut self, d: &MadeOf) -> Result<()> {
        self.must_exist("grocery", &d.id)?;
        let data = self.data()?;
        if d.parts.is_empty() {
            if self.parts(&d.id)?.is_none() {
                return Ok(());
            }
            let n = data.entry(&d.id).and_then(|e| e.nutrition.clone());
            return self.set_values(
                &d.id,
                &mut vec![
                    ("nutrition", json!(n)),
                    ("nutrition_source", json!("label")),
                ],
            );
        }
        let right = |x: f64| x.is_finite() && x > 0.0 && x < 100_000.0;
        if d.parts.len() > MAX_PARTS
            || !d.parts.iter().all(|p| right(p.amount))
            || !d.weight.is_none_or(right)
        {
            return Err(Error::Bad("amount".into()));
        }
        let parts: Vec<Part> = d.parts.iter().map(part_of).collect();
        if parts.iter().any(|p| p.grocery_id.is_none()) {
            return Err(Error::Bad("no such grocery".into()));
        }
        if needs(&data, &kitchen::composed(&self.store)?, &parts, &d.id) {
            return Err(Error::Bad("parts_loop".into()));
        }
        let r = count_parts(&data, &parts);
        let n =
            per100(&r.total, r.grams, d.weight).ok_or_else(|| Error::Bad("parts_values".into()))?;
        let mut rows = vec![values_row(
            &d.id,
            &[
                ("nutrition", json!(n)),
                ("nutrition_source", json!(NutritionSource::Label)),
                ("parts_weight", json!(d.weight)),
            ],
        )];
        let had = self.ids(
            "SELECT id FROM grocery_part WHERE grocery_id = ?1 AND deleted = 0 ORDER BY position, id",
            &d.id,
        )?;
        rows.extend(part_rows(&d.id, &parts, &had));
        self.store.write_changed(&rows)?;
        self.kitchen_changed();
        Ok(())
    }
}

fn unit_row(id: &str, unit: &str, grams: f64) -> Fields<'static> {
    (
        "grocery_unit",
        format!("{id}/{unit}"),
        vec![
            ("deleted", json!(0)),
            ("grocery_id", json!(id)),
            ("unit", json!(unit)),
            ("grams", json!(grams)),
        ],
    )
}

/// The parts as rows, in the rows `had` first; those left over go.
fn part_rows(id: &str, parts: &[Part], had: &[String]) -> Vec<Fields<'static>> {
    let mut left: BTreeSet<&String> = had.iter().collect();
    let mut out: Vec<Fields> = vec![];
    for (i, p) in parts.iter().enumerate() {
        let row = had.get(i);
        if let Some(r) = row {
            left.remove(r);
        }
        out.push((
            "grocery_part",
            row.cloned().unwrap_or_else(new_id),
            vec![
                ("deleted", json!(0)),
                ("grocery_id", json!(id)),
                ("position", json!(i)),
                ("part_id", json!(p.grocery_id)),
                ("quantity", json!(p.quantity)),
                ("unit", json!(p.unit)),
            ],
        ));
    }
    for r in left {
        out.push(("grocery_part", r.clone(), vec![("deleted", json!(1))]));
    }
    out
}
