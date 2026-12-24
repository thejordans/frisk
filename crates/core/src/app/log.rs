//! The food log: a day, what can be logged, and logging it. What an entry gives is
//! counted when it is logged and frozen on it (Food's `src/lib/server/log.ts`).

use std::collections::HashSet;

use rusqlite::params;
use serde_json::{Value, json};

use super::picks::{picks_text, picks_value, read_picks};
use super::tips::color_key;
use super::view::*;
use super::{App, Usual, json as parse};
use crate::food::balance::{
    BalanceEntry, BalanceFor, COLORS, Facts, add_facts, day_balance, grocery_facts, points,
    points_budget, recipe_facts,
};
use crate::food::dishes::{dish_portion, search_out};
use crate::food::format::{lang, quantity, unit_label};
use crate::food::groceries::{Suggestion, suggest};
use crate::food::log::{
    EntryKind, LogEntry, LogPicks, Meal, QuickTag, changed_lines, default_amount,
    grocery_nutrition, kind_of, log_units, rescale, totals,
};
use crate::food::nutrients::{
    NUTRIENTS, Nutrient, NutrientGroup, Nutrition, NutritionSource, alcohol_vol, clean,
    energy_split, fmt_amount, grams_of, nutrient, resolve, val,
};
use crate::food::quality::{
    Grade, Person, Share, density, grade_of, highlights, is_treat, short_name,
};
use crate::food::recipe_nutrition::{Picks, recipe_nutrition, summary};
use crate::food::shopping::name_key;
use crate::food::week::{add_days, is_day};
use crate::store::{Error, Result, new_id};

/// What an entry gives, counted now: this is what gets frozen on it.
struct Counted {
    title: String,
    nutrition: Nutrition,
    facts: Option<Facts>,
    complete: bool,
    tag: Option<String>,
    picks: LogPicks,
}

/// 3 significant digits are plenty, and keep the stored JSON small.
fn round3(v: f64) -> f64 {
    if v == 0.0 || !v.is_finite() {
        return 0.0;
    }
    let f = 10f64.powi(2 - v.abs().log10().floor() as i32);
    (v * f).round() / f
}

fn round_n(n: &Nutrition) -> Nutrition {
    n.iter().map(|(k, v)| (k.clone(), round3(*v))).collect()
}

fn round_facts(mut f: Facts) -> Facts {
    f.g.values_mut().for_each(|v| *v = round3(*v));
    f.zero = round_n(&f.zero);
    f
}

pub(super) fn key<T: serde::Serialize>(v: T) -> String {
    serde_json::to_value(v)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default()
}

pub(super) fn meal_of(s: &str) -> Result<Meal> {
    serde_json::from_value(Value::from(s)).map_err(|_| Error::Bad(format!("meal {s}")))
}

/// Values as a package shows them; None when there are none. `drink`: per 100 ml, so
/// alcohol is said in % vol too.
pub(super) fn nutrition_view(n: &Nutrition, drink: bool) -> Option<NutritionView> {
    if n.is_empty() {
        return None;
    }
    // alcohol, when there is some, is with the first ones
    let strong = n.get("alcohol").is_some_and(|a| *a >= 0.5);
    let row = |x: &Nutrient| {
        let v = *n.get(x.key)?;
        let mut amount = format!("{} {}", fmt_amount(v, lang()), x.unit);
        if x.key == "alcohol" && drink && strong {
            amount += &format!(" · {} % vol", fmt_amount(alcohol_vol(v), lang()));
        }
        Some(NutrientRow {
            key: x.key.into(),
            name: x.shown().into(),
            amount,
            sub: x.of.is_some(),
            ri: x.ri.map_or(String::new(), |ri| {
                format!("{} %", (v / ri * 100.0).round())
            }),
        })
    };
    let rows = |groups: &[NutrientGroup]| -> Vec<NutrientRow> {
        NUTRIENTS
            .iter()
            .filter(|x| groups.contains(&x.group) && !(strong && x.key == "alcohol"))
            .filter_map(row)
            .collect()
    };
    let mut main = rows(&[NutrientGroup::Macro]);
    if strong {
        main.extend(nutrient("alcohol").and_then(row));
    }
    let high = highlights(n, 4);
    let words = |v: &[Share]| v.iter().map(|s| short_name(&s.key).to_string()).collect();
    Some(NutritionView {
        kcal: n.get("kcal").copied().unwrap_or(0.0),
        kj: n.get("kj").copied(),
        split: energy_split(n).map(|s| EnergyShares {
            protein: s.protein,
            fat: s.fat,
            carbs: s.carbs,
            alcohol: s.alcohol,
        }),
        main,
        more: rows(&[NutrientGroup::Detail]),
        micro: rows(&[NutrientGroup::Vitamin, NutrientGroup::Mineral]),
        grade: grade_of(density(n)).map(grade_key),
        treat: is_treat(n),
        rich_in: words(&high.rich),
        much: words(&high.much),
    })
}

/// rich | good | fair | poor
pub(super) fn grade_key(g: Grade) -> String {
    match g {
        Grade::Rich => "rich",
        Grade::Good => "good",
        Grade::Fair => "fair",
        Grade::Poor => "poor",
    }
    .into()
}

fn of_kind(kind: EntryKind, dish: bool) -> &'static str {
    match (kind, dish) {
        (_, true) => "dish",
        (EntryKind::Recipe, _) => "recipe",
        (EntryKind::Grocery, _) => "grocery",
        (EntryKind::Quick, _) => "quick",
    }
}

pub(super) fn entry_points(e: &LogEntry) -> f64 {
    let zero = e.facts.as_ref().map(|f| f.zero.clone());
    points(&e.nutrition, &zero.unwrap_or_default())
}

pub(super) fn balance_entry(e: &LogEntry) -> BalanceEntry {
    BalanceEntry {
        day: e.day.clone(),
        nutrition: e.nutrition.clone(),
        facts: e.facts.clone(),
        tag: e.tag.map(key),
    }
}

/// Whom a day's Balans is for: the needs follow sex and age.
pub(super) fn balance_for(p: &ProfileView, day: &str) -> BalanceFor {
    BalanceFor {
        person: Person {
            sex: p
                .sex
                .clone()
                .and_then(|s| serde_json::from_value(Value::from(s)).ok()),
            age: p
                .birth_date
                .as_deref()
                .filter(|b| is_day(b))
                .map(|b| f64::from(crate::food::goals::age_on(b, day))),
        },
        kcal: p.kcal,
    }
}

const COLS: &str = "id, day, meal, position, recipe_id, grocery_id, dish_id, amount, unit, title, picks, nutrition, complete, note, facts, tag";

impl App {
    /// Entries from `from` to `to`, in order. Those logged before facts were kept
    /// get them worked out from their recipe or ingredient as it is now.
    pub(super) fn entries(&mut self, from: &str, to: &str) -> Result<Vec<LogEntry>> {
        let mut st = self.store.conn().prepare_cached(&format!(
            "SELECT {COLS} FROM log_entry WHERE deleted = 0 AND day BETWEEN ?1 AND ?2 ORDER BY day, position, id"
        ))?;
        let rows = st.query_map([from, to], |r| {
            Ok(LogEntry {
                id: r.get(0)?,
                day: r.get(1)?,
                meal: meal_of(&r.get::<_, Option<String>>(2)?.unwrap_or_default())
                    .unwrap_or(Meal::Snack),
                position: r.get::<_, Option<f64>>(3)?.unwrap_or(0.0),
                recipe_id: r.get(4)?,
                grocery_id: r.get(5)?,
                dish_id: r.get(6)?,
                amount: r.get(7)?,
                unit: r.get(8)?,
                title: r.get::<_, Option<String>>(9)?.unwrap_or_default(),
                picks: parse::<LogPicks>(r.get(10)?),
                nutrition: parse(r.get(11)?).unwrap_or_default(),
                complete: r.get::<_, i64>(12)? != 0,
                note: r.get(13)?,
                facts: parse(r.get(14)?),
                tag: r
                    .get::<_, Option<String>>(15)?
                    .and_then(|t| serde_json::from_value::<QuickTag>(Value::from(t)).ok()),
            })
        })?;
        let mut out = rows.collect::<std::result::Result<Vec<_>, _>>()?;
        drop(st);
        if out
            .iter()
            .any(|e| e.facts.is_none() && (e.recipe_id.is_some() || e.grocery_id.is_some()))
        {
            let usual = self.usual()?;
            let data = self.data()?;
            for e in out.iter_mut().filter(|e| e.facts.is_none()) {
                let Some(amount) = e.amount else { continue };
                if let Some(r) = &e.recipe_id {
                    e.facts = Some(recipe_facts(
                        &data,
                        r,
                        amount,
                        &picks_of(&usual, e.picks.as_ref()),
                    ));
                } else if let Some(g) = e.grocery_id.as_ref().and_then(|g| data.groceries.get(g)) {
                    let r = resolve(&g.entry.id, |i| data.entry(i));
                    let grams = grams_of(amount, e.unit.as_deref(), &r.units).unwrap_or(0.0);
                    e.facts = Some(grocery_facts(g, grams, r.nutrition.as_ref()));
                }
            }
        }
        Ok(out)
    }

    /// My usual kinds of library entries (Mjölk -> Lättmjölk).
    pub(super) fn usual(&self) -> Result<Usual> {
        let mut st = self.store.conn().prepare_cached(
            "SELECT id, kind_id FROM kind_pref WHERE deleted = 0 AND kind_id IS NOT NULL",
        )?;
        let m = st
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<std::result::Result<_, _>>()?;
        Ok(m)
    }

    /// Values and facts of a restaurant dish's portion, and what it is called when logged.
    pub(super) fn dish(&mut self, id: &str) -> Result<(String, Nutrition, Option<Facts>)> {
        let row = self.store.conn().query_row(
            "SELECT d.name, p.name, d.nutrition, d.facts FROM dish d LEFT JOIN place p ON p.id = d.place_id WHERE d.id = ?1",
            [id],
            |r| Ok((r.get::<_, Option<String>>(0)?, r.get::<_, Option<String>>(1)?, r.get::<_, Option<String>>(2)?, r.get::<_, Option<String>>(3)?)),
        )?;
        let title = format!(
            "{} ({})",
            row.0.unwrap_or_default(),
            row.1.unwrap_or_default()
        );
        if let Some((n, f)) = self.built()?.get(id) {
            return Ok((title, n.clone(), Some(f.clone())));
        }
        Ok((title, parse(row.2).unwrap_or_default(), parse(row.3)))
    }

    fn count(&mut self, e: &NewEntry) -> Result<Counted> {
        let id = || e.id.clone().ok_or_else(|| Error::Bad("no id".into()));
        if e.kind != "quick" && !(e.amount.is_finite() && e.amount > 0.0) {
            return Err(Error::Bad("amount".into()));
        }
        match e.kind.as_str() {
            "quick" => {
                let title = e.title.trim();
                if title.is_empty() {
                    return Err(Error::Bad("title".into()));
                }
                let typed: Nutrition = [
                    ("kcal", e.kcal),
                    ("protein", e.protein),
                    ("carbs", e.carbs),
                    ("fat", e.fat),
                ]
                .into_iter()
                .filter_map(|(k, v)| {
                    v.filter(|v| v.is_finite() && *v >= 0.0)
                        .map(|v| (k.to_string(), v))
                })
                .collect();
                let tag = e
                    .tag
                    .clone()
                    .filter(|t| ["home", "out", "sweet"].contains(&t.as_str()));
                Ok(Counted {
                    title: title.into(),
                    nutrition: typed,
                    facts: None,
                    complete: true,
                    tag,
                    picks: LogPicks::default(),
                })
            }
            "recipe" => {
                let id = id()?;
                let title: String = self
                    .one(
                        "SELECT title FROM recipe WHERE id = ?1 AND deleted = 0",
                        [&id],
                    )?
                    .ok_or_else(|| Error::Bad("no such recipe".into()))?;
                let own = read_picks(e.picks.as_deref())?;
                let picks = picks_of(&self.usual()?, Some(&own));
                let data = self.data()?;
                let r = recipe_nutrition(&data, &id, &picks);
                Ok(Counted {
                    title,
                    nutrition: round_n(&rescale(&r.per_serving, 1.0, e.amount)),
                    facts: Some(round_facts(recipe_facts(&data, &id, e.amount, &picks))),
                    complete: r.counted == r.of,
                    tag: None,
                    picks: own,
                })
            }
            "grocery" => {
                let id = id()?;
                let data = self.data()?;
                let g = data
                    .groceries
                    .get(&id)
                    .ok_or_else(|| Error::Bad("no such grocery".into()))?;
                let r = resolve(&id, |i| data.entry(i));
                let per100 = r.nutrition.ok_or_else(|| Error::Bad("no_values".into()))?;
                let n = grocery_nutrition(&per100, &r.units, e.amount, e.unit.as_deref())
                    .ok_or_else(|| Error::Bad("no_weight".into()))?;
                let grams = grams_of(e.amount, e.unit.as_deref(), &r.units).unwrap_or(0.0);
                Ok(Counted {
                    title: g.name.clone(),
                    nutrition: round_n(&n),
                    facts: Some(round_facts(grocery_facts(g, grams, Some(&per100)))),
                    complete: true,
                    tag: None,
                    picks: LogPicks::default(),
                })
            }
            "dish" => {
                let id = id()?;
                let (title, n, facts) = self.dish(&id)?;
                let own = read_picks(e.picks.as_deref())?;
                if changed_lines(Some(&own)) {
                    // its parts with the changes; the dish itself stays as it is
                    let made = self.made("dish", &id)?;
                    let r = made.count(&own);
                    let picks = picks_of(&made.usual, Some(&own));
                    return Ok(Counted {
                        title,
                        nutrition: round_n(&rescale(
                            &dish_portion(&r.total, made.extra),
                            1.0,
                            e.amount,
                        )),
                        facts: Some(round_facts(recipe_facts(
                            &made.data, &made.id, e.amount, &picks,
                        ))),
                        complete: r.counted == r.of,
                        tag: Some("out".into()),
                        picks: own,
                    });
                }
                let facts = facts.map(|f| {
                    let mut all = Facts::default();
                    add_facts(&mut all, &f, e.amount);
                    round_facts(all)
                });
                Ok(Counted {
                    title,
                    nutrition: round_n(&rescale(&n, 1.0, e.amount)),
                    facts,
                    complete: true,
                    tag: Some("out".into()),
                    picks: LogPicks::default(),
                })
            }
            k => Err(Error::Bad(format!("kind {k}"))),
        }
    }

    /// What an entry would give if logged now, exactly as logging counts it.
    pub fn preview_entry(&mut self, e: &NewEntry) -> Result<EntryPreview> {
        let c = self.count(e)?;
        Ok(EntryPreview {
            kcal: c.nutrition.get("kcal").copied(),
            protein: val(&c.nutrition, "protein"),
            carbs: val(&c.nutrition, "carbs"),
            fat: val(&c.nutrition, "fat"),
            complete: c.complete,
        })
    }

    pub fn add_entry(&mut self, day: &str, meal: &str, e: &NewEntry) -> Result<String> {
        if !is_day(day) {
            return Err(Error::Bad(format!("day {day}")));
        }
        meal_of(meal)?;
        let c = self.count(e)?;
        let position = self.next_position("log_entry", "day = ?1 AND meal = ?2", [day, meal])?;
        let of = |kind: &str| {
            if e.kind == kind {
                json!(e.id)
            } else {
                Value::Null
            }
        };
        let quick = e.kind == "quick";
        let id = new_id();
        self.store.write(
            "log_entry",
            &id,
            &[
                ("deleted", json!(0)),
                ("day", json!(day)),
                ("meal", json!(meal)),
                ("position", json!(position)),
                ("recipe_id", of("recipe")),
                ("grocery_id", of("grocery")),
                ("dish_id", of("dish")),
                ("amount", if quick { Value::Null } else { json!(e.amount) }),
                (
                    "unit",
                    if e.kind == "grocery" {
                        json!(e.unit)
                    } else {
                        Value::Null
                    },
                ),
                ("title", json!(c.title)),
                ("nutrition", json!(c.nutrition)),
                ("complete", json!(i64::from(c.complete))),
                ("facts", c.facts.map_or(Value::Null, |f| json!(f))),
                ("tag", json!(c.tag)),
                ("picks", picks_value(&c.picks)),
            ],
        )?;
        Ok(id)
    }

    /// Changes an entry's amount, unit or meal. A new amount scales its frozen values;
    /// a new unit for an ingredient, or other picks for a recipe, counts it again (from
    /// the recipe as it is now). Quick entries take new values.
    pub fn update_entry(&mut self, id: &str, meal: &str, e: &NewEntry) -> Result<()> {
        self.must_exist("log_entry", id)?;
        meal_of(meal)?;
        let day: String = self
            .one("SELECT day FROM log_entry WHERE id = ?1", [id])?
            .unwrap_or_default();
        let old = self
            .entries(&day, &day)?
            .into_iter()
            .find(|x| x.id == id)
            .ok_or_else(|| Error::Bad("no such log_entry".into()))?;
        let mut fields: Vec<(&str, Value)> = vec![];
        if e.kind == "quick" {
            let c = self.count(e)?;
            // values not typed here (from an older entry) stay
            let mut n = old.nutrition.clone();
            for k in ["kcal", "protein", "carbs", "fat"] {
                match c.nutrition.get(k) {
                    Some(v) => n.insert(k.into(), *v),
                    None => n.remove(k),
                };
            }
            fields.extend([("title", json!(c.title)), ("nutrition", json!(n))]);
        } else if matches!(e.kind.as_str(), "recipe" | "dish")
            && read_picks(e.picks.as_deref())? != old.picks.clone().unwrap_or_default()
        {
            let c = self.count(e)?;
            fields.extend([
                ("amount", json!(e.amount)),
                ("nutrition", json!(c.nutrition)),
                ("facts", c.facts.map_or(Value::Null, |f| json!(f))),
                ("complete", json!(i64::from(c.complete))),
                ("picks", picks_value(&c.picks)),
            ]);
        } else if old.amount != Some(e.amount) || old.unit != e.unit {
            if !(e.amount.is_finite() && e.amount > 0.0) {
                return Err(Error::Bad("amount".into()));
            }
            let (n, f) = match old.amount.filter(|a| *a > 0.0 && old.unit == e.unit) {
                Some(was) => {
                    let f = old.facts.as_ref().map(|f| {
                        let mut all = Facts::default();
                        add_facts(&mut all, f, e.amount / was);
                        round_facts(all)
                    });
                    (round_n(&rescale(&old.nutrition, was, e.amount)), f)
                }
                None => {
                    let c = self.count(e)?;
                    (c.nutrition, c.facts)
                }
            };
            fields.extend([
                ("amount", json!(e.amount)),
                ("unit", json!(e.unit)),
                ("nutrition", json!(n)),
                ("facts", f.map_or(Value::Null, |f| json!(f))),
            ]);
        }
        if key(old.meal) != meal {
            let p =
                self.next_position("log_entry", "day = ?1 AND meal = ?2", [day.as_str(), meal])?;
            fields.extend([("meal", json!(meal)), ("position", json!(p))]);
        }
        self.store.write("log_entry", id, &fields)
    }

    pub fn delete_entry(&mut self, id: &str) -> Result<()> {
        self.must_exist("log_entry", id)?;
        self.store.delete("log_entry", id)
    }

    /// Puts back an entry just deleted ("Ångra").
    pub fn restore_entry(&mut self, id: &str) -> Result<()> {
        self.store.write("log_entry", id, &[("deleted", json!(0))])
    }

    pub fn day(&mut self, day: &str) -> Result<DayView> {
        if !is_day(day) {
            return Err(Error::Bad(format!("day {day}")));
        }
        let week = self.entries(&add_days(day, -6), day)?;
        let entries: Vec<&LogEntry> = week.iter().filter(|e| e.day == day).collect();
        let profile = self.profile(day)?;
        let sum = totals(entries.iter().map(|e| &e.nutrition));
        let targets = self.targets()?;
        let balance = (profile.tracking == "balance").then(|| {
            let today: Vec<_> = entries.iter().map(|e| balance_entry(e)).collect();
            let all: Vec<_> = week.iter().map(balance_entry).collect();
            let who = balance_for(&profile, day);
            let b = day_balance(&today, &all, day, &who, &targets);
            let b_days = b.days;
            BalanceView {
                score: b.score,
                sections: b
                    .sections
                    .into_iter()
                    .map(|s| BalanceSection {
                        key: s.key,
                        score: s.score,
                        max: s.max,
                        bars: s
                            .bars
                            .into_iter()
                            .map(|b| {
                                let limit = b.kind == crate::food::balance::BarKind::Less;
                                BalanceBar {
                                    more: b.kind == crate::food::balance::BarKind::More,
                                    days: b
                                        .days
                                        .iter()
                                        .flat_map(|had| b_days.iter().zip(had))
                                        .map(|(day, had)| BarDay {
                                            day: day.clone(),
                                            had: *had,
                                        })
                                        .collect(),
                                    colors: b.colors.as_ref().map_or(vec![], |eaten| {
                                        COLORS
                                            .into_iter()
                                            .map(|c| ColorView {
                                                key: color_key(c),
                                                eaten: eaten.contains(&c),
                                            })
                                            .collect()
                                    }),
                                    plants: b.plants.map(|n| n as i64),
                                    plants_of: b.plants_of.map(|n| n as i64),
                                    processed: b.processed.filter(|g| *g > 0.0),
                                    unit: b
                                        .key
                                        .strip_prefix("n:")
                                        .and_then(nutrient)
                                        .map_or("g", |n| n.unit)
                                        .into(),
                                    name: b
                                        .key
                                        .strip_prefix("n:")
                                        .and_then(nutrient)
                                        .map_or(String::new(), |n| n.shown().into()),
                                    limit,
                                    over: limit && b.value > b.target,
                                    value: b.value,
                                    target: b.target,
                                    key: b.key,
                                }
                            })
                            .collect(),
                    })
                    .collect(),
            }
        });
        let meals = Meal::ALL
            .iter()
            .map(|m| {
                let list: Vec<EntryView> = entries
                    .iter()
                    .filter(|e| e.meal == *m)
                    .map(|e| EntryView {
                        id: e.id.clone(),
                        meal: key(e.meal),
                        kind: of_kind(
                            kind_of(e.recipe_id.as_deref(), e.grocery_id.as_deref()),
                            e.dish_id.is_some(),
                        )
                        .into(),
                        of: e
                            .recipe_id
                            .clone()
                            .or_else(|| e.grocery_id.clone())
                            .or_else(|| e.dish_id.clone()),
                        title: e.title.clone(),
                        amount: e.amount,
                        unit: e.unit.clone(),
                        amount_text: match (e.amount, &e.unit) {
                            (Some(a), Some(u)) => format!(
                                "{} {}",
                                quantity(a, None, Some(u), lang()),
                                unit_label(u, lang(), a > 1.0)
                            ),
                            (Some(a), None) => quantity(a, None, None, lang()),
                            _ => String::new(),
                        },
                        kcal: e.nutrition.get("kcal").copied(),
                        protein: e.nutrition.get("protein").copied(),
                        carbs: e.nutrition.get("carbs").copied(),
                        fat: e.nutrition.get("fat").copied(),
                        points: entry_points(e),
                        complete: e.complete,
                        colors: e
                            .facts
                            .iter()
                            .flat_map(|f| COLORS.into_iter().filter(|c| f.colors.contains(c)))
                            .map(color_key)
                            .collect(),
                        treat: e.tag == Some(QuickTag::Sweet) || is_treat(&e.nutrition),
                        changed: changed_lines(e.picks.as_ref()),
                        picks: e.picks.as_ref().and_then(picks_text),
                    })
                    .collect();
                MealView {
                    key: key(*m),
                    kcal: list.iter().filter_map(|e| e.kcal).sum(),
                    points: list.iter().map(|e| e.points).sum(),
                    entries: list,
                }
            })
            .collect();
        let macros = [
            ("protein", profile.protein),
            ("fat", profile.fat),
            ("carbs", profile.carbs),
        ]
        .into_iter()
        .map(|(k, goal)| MacroView {
            key: k.into(),
            grams: val(&sum, k),
            goal,
        })
        .collect();
        Ok(DayView {
            day: day.into(),
            meals,
            kcal: val(&sum, "kcal"),
            goal_kcal: profile.kcal,
            macros,
            points: entries.iter().map(|e| entry_points(e)).sum(),
            points_budget: points_budget(profile.kcal, Some(targets.points)),
            balance,
            weight: self.weight_on(day)?,
            partly: entries.iter().any(|e| !e.complete),
            nutrition: nutrition_view(&sum, false).filter(|_| !entries.is_empty()),
            tracking: profile.tracking,
            show_kcal: profile.show_kcal,
        })
    }

    /// What was logged lately, each thing once, newest first.
    fn recent(&self, limit: usize) -> Result<Vec<LogHit>> {
        let mut st = self.store.conn().prepare_cached(
            "SELECT recipe_id, grocery_id, dish_id, title, amount, unit, nutrition FROM log_entry WHERE deleted = 0 ORDER BY day DESC, position DESC, id DESC LIMIT 120",
        )?;
        let rows = st.query_map([], |r| {
            Ok((
                r.get::<_, Option<String>>(0)?,
                r.get::<_, Option<String>>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, Option<f64>>(4)?,
                r.get::<_, Option<String>>(5)?,
                r.get::<_, Option<String>>(6)?,
            ))
        })?;
        let mut seen = HashSet::new();
        let mut out = vec![];
        for row in rows {
            let (recipe, grocery, dish, title, amount, unit, n) = row?;
            let title = title.unwrap_or_default();
            let kind = of_kind(
                kind_of(recipe.as_deref(), grocery.as_deref()),
                dish.is_some(),
            );
            let id = recipe.or(grocery).or(dish);
            if !seen.insert(id.clone().unwrap_or_else(|| name_key(&title))) {
                continue;
            }
            let n: Nutrition = parse(n).unwrap_or_default();
            let g = |k: &str| n.get(k).copied();
            out.push(LogHit {
                kind: kind.into(),
                id,
                title,
                detail: String::new(),
                kcal: g("kcal"),
                per: "entry".into(),
                amount,
                unit,
                protein: g("protein"),
                carbs: g("carbs"),
                fat: g("fat"),
            });
            if out.len() >= limit {
                break;
            }
        }
        Ok(out)
    }

    /// Finds something to log: recipes, ingredients and restaurant dishes. With
    /// nothing typed: what was logged lately.
    pub fn search_log(&mut self, q: &str) -> Result<Vec<LogHit>> {
        if q.trim().is_empty() {
            return self.recent(20);
        }
        let hit = |kind: &str,
                   id: String,
                   title: String,
                   detail: String,
                   kcal: Option<f64>,
                   per: &str| LogHit {
            kind: kind.into(),
            id: Some(id),
            title,
            detail,
            kcal,
            per: per.into(),
            amount: None,
            unit: None,
            protein: None,
            carbs: None,
            fat: None,
        };
        let usual = self.usual()?;
        let data = self.data()?;
        let groceries = self.groceries()?;
        let words = name_key(q);
        let mut out = vec![];
        for c in self
            .recipe_cards()?
            .into_iter()
            .filter(|c| words.split(' ').all(|w| name_key(&c.title).contains(w)))
            .take(8)
        {
            let kcal =
                summary(&recipe_nutrition(&data, &c.id, &picks_of(&usual, None))).map(|s| s.kcal);
            out.push(hit("recipe", c.id, c.title, String::new(), kcal, "portion"));
        }
        for s in suggest(q, &groceries, &[], 15) {
            if let Suggestion::Grocery { grocery, path } = s {
                let kcal = resolve(&grocery.id, |i| data.entry(i))
                    .nutrition
                    .and_then(|n| n.get("kcal").copied());
                out.push(hit(
                    "grocery",
                    grocery.id,
                    grocery.name,
                    grocery.brand.unwrap_or(path),
                    kcal,
                    "100g",
                ));
            }
        }
        for d in search_out(&self.places()?, q, 12).dishes {
            out.push(hit(
                "dish",
                d.dish.id,
                d.dish.name,
                d.place_name,
                d.dish.nutrition.get("kcal").copied(),
                "portion",
            ));
        }
        Ok(out)
    }

    /// What the amount sheet starts with for something found.
    pub fn log_options(&mut self, kind: &str, id: &str) -> Result<LogOptions> {
        let has_lines = self.has_lines(kind, id)?;
        let portions = |title: String, has_values: bool| LogOptions {
            has_lines,
            title,
            amount: 1.0,
            unit: None,
            units: vec![],
            has_values,
            family: vec![],
        };
        match kind {
            "recipe" => {
                let title: Option<String> =
                    self.one("SELECT title FROM recipe WHERE id = ?1", [id])?;
                Ok(portions(title.unwrap_or_default(), true))
            }
            "dish" => {
                let (title, n, _) = self.dish(id)?;
                Ok(portions(title, n.contains_key("kcal")))
            }
            _ => {
                let data = self.data()?;
                let g = data
                    .groceries
                    .get(id)
                    .ok_or_else(|| Error::Bad("no such grocery".into()))?;
                let all = self.groceries()?;
                let r = resolve(id, |i| data.entry(i));
                let (amount, unit) = default_amount(&r.units);
                Ok(LogOptions {
                    has_lines,
                    title: g.name.clone(),
                    amount,
                    unit: Some(unit),
                    units: log_units(&r.units),
                    has_values: r.nutrition.is_some() || r.source == Some(NutritionSource::Zero),
                    family: crate::food::groceries::kind_family(&all, id)
                        .into_iter()
                        .map(|k| LinkView {
                            id: k.id.clone(),
                            title: k.name.clone(),
                        })
                        .collect(),
                })
            }
        }
    }

    // ------------------------------------------------------------ weight

    pub(super) fn weight_on(&self, day: &str) -> Result<Option<WeightView>> {
        let mut st = self.store.conn().prepare_cached("SELECT id, kg FROM weight WHERE deleted = 0 AND kg IS NOT NULL AND id <= ?1 ORDER BY id DESC LIMIT 1")?;
        let mut rows = st.query(params![day])?;
        Ok(match rows.next()? {
            Some(r) => Some(WeightView {
                day: r.get(0)?,
                kg: r.get(1)?,
            }),
            None => None,
        })
    }

    /// Sets what I weighed on a day; `None` takes it away.
    pub fn set_weight(&mut self, day: &str, kg: Option<f64>) -> Result<()> {
        if !is_day(day) || kg.is_some_and(|k| !(k > 0.0 && k < 500.0)) {
            return Err(Error::Bad("weight".into()));
        }
        match kg {
            Some(k) => self.store.write(
                "weight",
                day,
                &[
                    ("deleted", json!(0)),
                    ("kg", json!((k * 10.0).round() / 10.0)),
                ],
            ),
            None => self.store.delete("weight", day),
        }
    }

    pub(super) fn day_kcal(
        &self,
        from: &str,
        to: &str,
    ) -> Result<Vec<crate::food::goals::DayKcal>> {
        let mut st = self.store.conn().prepare_cached(
            "SELECT day, coalesce(sum(json_extract(nutrition, '$.kcal')), 0) FROM log_entry WHERE deleted = 0 AND day BETWEEN ?1 AND ?2 GROUP BY day ORDER BY day",
        )?;
        let v = st
            .query_map([from, to], |r| {
                Ok(crate::food::goals::DayKcal {
                    day: r.get(0)?,
                    kcal: r.get(1)?,
                })
            })?
            .collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }
}

/// The picks an entry was counted with, on top of my usual kinds.
pub(super) fn picks_of(usual: &Usual, p: Option<&LogPicks>) -> Picks {
    let p = p.cloned().unwrap_or_default();
    Picks {
        usual: usual.clone(),
        kind_at: p.kind_at,
        alt_at: p.alt_at,
        line_at: p.line_at,
        extra: p.extra,
    }
}

/// Label values typed for an ingredient, checked.
pub(super) fn label(pairs: &[(&str, Option<f64>)]) -> Nutrition {
    clean(
        &pairs
            .iter()
            .filter_map(|(k, v)| v.map(|v| (k.to_string(), v)))
            .collect(),
    )
}
