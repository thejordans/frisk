//! Collections: named groups of saved recipes. One planned by day is a weekly menu
//! (Food's `server/collections.ts`, and the menu part of `server/suggest.ts`).

use std::collections::HashMap;
use std::hash::{BuildHasher, Hasher};

use rusqlite::params;
use serde_json::{Value, json};

use super::log::balance_entry;
use super::view::*;
use super::{App, opt};
use crate::food::balance::{Group, add_facts, recipe_facts};
use crate::food::format::{Lang, servings_step};
use crate::food::log::LogPicks;
use crate::food::quality::{density, is_treat};
use crate::food::recipe_nutrition::{Picks, recipe_nutrition};
use crate::food::suggest::{Candidate, plan_days, week_context};
use crate::food::sv;
use crate::food::tools::{RecipeKind, kind_of_tags};
use crate::food::week::{add_days, days_of, is_day, is_week, shift_week, week_number, week_of};
use crate::food::yields::yield_label;
use crate::store::{Error, Fields, Result};

/// The categories a menu is suggested from.
const MEAL_TAGS: &[&str] = &["Lunch", "Middag", "Sallad", "Soppa", "Vegetariskt"];

/// Positions closer than this are spread out again before something goes between them.
const TIGHT: f64 = 1e-6;

/// An item as stored.
struct Item {
    id: String,
    recipe: Option<String>,
    title: String,
    weekday: Option<i64>,
    servings: Option<f64>,
    position: f64,
}

fn check_day(day: &str) -> Result<()> {
    if is_day(day) {
        Ok(())
    } else {
        Err(Error::Bad(format!("day {day}")))
    }
}

fn check_weekday(d: Option<i64>) -> Result<()> {
    match d {
        Some(d) if !(1..=7).contains(&d) => Err(Error::Bad(format!("weekday {d}"))),
        _ => Ok(()),
    }
}

fn check_servings(n: Option<f64>) -> Result<()> {
    match n {
        Some(n) if !(n.is_finite() && n > 0.0) => Err(Error::Bad("servings".into())),
        _ => Ok(()),
    }
}

/// 0–1, another each time: suggestions shouldn't always be the same.
fn chance() -> f64 {
    let n = std::collections::hash_map::RandomState::new()
        .build_hasher()
        .finish();
    (n >> 11) as f64 / (1u64 << 53) as f64
}

impl App {
    /// My collections: this week's menu and those to come, then the ones without a
    /// week by name, then the weeks that have been, latest first. With a `recipe`,
    /// how often it is in each.
    pub fn collections(&self, today: &str, recipe: Option<&str>) -> Result<Vec<CollectionSummary>> {
        check_day(today)?;
        let this_week = week_of(today);
        let covers = self.covers()?;
        let mut st = self
            .store
            .conn()
            .prepare_cached("SELECT id, name, by_day, week FROM collection WHERE deleted = 0")?;
        let rows = st
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, Option<String>>(1)?,
                    r.get::<_, i64>(2)? != 0,
                    r.get::<_, Option<String>>(3)?,
                ))
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let mut out = vec![];
        for (id, name, by_day, week) in rows {
            let week = week.filter(|w| by_day && is_week(w));
            let items = self.items(&id)?;
            let mut photos: Vec<PhotoView> = vec![];
            for i in &items {
                if let Some(p) = i.recipe.as_ref().and_then(|r| covers.get(r))
                    && photos.len() < 4
                    && !photos.iter().any(|x| x.path == p.path)
                {
                    photos.push(p.clone());
                }
            }
            out.push(CollectionSummary {
                group: match &week {
                    Some(w) if *w < this_week => "past",
                    Some(_) => "menu",
                    None => "other",
                }
                .into(),
                this_week: week.as_deref() == Some(this_week.as_str()),
                week_number: week.as_deref().map(|w| i64::from(week_number(w))),
                has: items
                    .iter()
                    .filter(|i| recipe.is_some() && i.recipe.as_deref() == recipe)
                    .count() as i64,
                count: items.len() as i64,
                id,
                name: name.unwrap_or_default(),
                by_day,
                week,
                photos,
            });
        }
        let rank = |g: &str| match g {
            "menu" => 0,
            "other" => 1,
            _ => 2,
        };
        out.sort_by(|a, b| {
            rank(&a.group)
                .cmp(&rank(&b.group))
                .then_with(|| match a.group.as_str() {
                    "past" => b.week.cmp(&a.week),
                    _ => a.week.cmp(&b.week),
                })
                .then_with(|| sv::cmp(&a.name, &b.name))
                .then_with(|| a.id.cmp(&b.id))
        });
        Ok(out)
    }

    /// Each recipe's cover photo.
    fn covers(&self) -> Result<HashMap<String, PhotoView>> {
        Ok(self
            .recipe_cards()?
            .into_iter()
            .filter_map(|c| {
                let path = c.photo?;
                Some((
                    c.id,
                    PhotoView {
                        path,
                        quarter_turns: c.quarter_turns,
                    },
                ))
            })
            .collect())
    }

    /// A collection's items in order. One whose recipe was deleted stays as a line of
    /// text, so a menu doesn't lose a day's dinner without a word.
    fn items(&self, collection: &str) -> Result<Vec<Item>> {
        let mut st = self.store.conn().prepare_cached(
            "SELECT i.id, CASE WHEN r.deleted = 0 THEN r.id END, coalesce(r.title, i.title), i.weekday, i.servings, coalesce(i.position, 0)
             FROM collection_item i LEFT JOIN recipe r ON r.id = i.recipe_id
             WHERE i.collection_id = ?1 AND i.deleted = 0 ORDER BY coalesce(i.position, 0), i.id",
        )?;
        let v = st
            .query_map([collection], |r| {
                Ok(Item {
                    id: r.get(0)?,
                    recipe: r.get(1)?,
                    title: r.get::<_, Option<String>>(2)?.unwrap_or_default(),
                    weekday: r.get::<_, Option<i64>>(3)?.filter(|d| (1..=7).contains(d)),
                    servings: r.get(4)?,
                    position: r.get(5)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(v.into_iter().filter(|i| !i.title.is_empty()).collect())
    }

    fn by_day(&self, collection: &str) -> Result<bool> {
        self.must_exist("collection", collection)?;
        let n: Option<i64> =
            self.one("SELECT by_day FROM collection WHERE id = ?1", [collection])?;
        Ok(n == Some(1))
    }

    /// The week a menu is for, if any.
    fn menu_week(&self, collection: &str) -> Result<Option<String>> {
        let w: Option<String> =
            self.one("SELECT week FROM collection WHERE id = ?1", [collection])?;
        Ok(w.filter(|w| is_week(w)))
    }

    /// A collection's page: its days when it is planned by day, else one list.
    pub fn collection(&mut self, id: &str, today: &str) -> Result<CollectionView> {
        check_day(today)?;
        let by_day = self.by_day(id)?;
        let week = self.menu_week(id)?.filter(|_| by_day);
        let name: Option<String> = self.one("SELECT name FROM collection WHERE id = ?1", [id])?;
        let items = self.items(id)?;
        let mut cards: HashMap<String, RecipeCard> = self
            .recipes("", None)?
            .into_iter()
            .map(|c| (c.id.clone(), c))
            .collect();
        let mut yields: HashMap<String, (f64, Option<String>)> = HashMap::new();
        {
            let mut st = self
                .store
                .conn()
                .prepare_cached("SELECT servings, yield_unit FROM recipe WHERE id = ?1")?;
            for r in items.iter().filter_map(|i| i.recipe.as_ref()) {
                let y = st.query_row([r], |x| {
                    Ok((x.get::<_, Option<f64>>(0)?.unwrap_or(0.0), x.get(1)?))
                })?;
                yields.insert(r.clone(), y);
            }
        }
        cards.retain(|id, _| yields.contains_key(id));
        let show = |i: &Item| {
            let card = i.recipe.as_ref().and_then(|r| cards.get(r));
            let (base, unit) = i
                .recipe
                .as_ref()
                .and_then(|r| yields.get(r))
                .cloned()
                .unwrap_or_default();
            // a recipe that doesn't say how many it is for doesn't scale
            let servings = if base > 0.0 {
                i.servings.unwrap_or(base)
            } else {
                0.0
            };
            CollectionItemView {
                id: i.id.clone(),
                recipe_id: i.recipe.clone(),
                title: i.title.clone(),
                minutes: card.and_then(|c| c.minutes),
                kcal: card.and_then(|c| c.kcal),
                photo: card.and_then(|c| c.photo.clone()),
                quarter_turns: card.map_or(0, |c| c.quarter_turns),
                weekday: i.weekday.filter(|_| by_day),
                servings,
                own_servings: i.servings.filter(|_| base > 0.0),
                step: servings_step(base),
                servings_label: yield_label(unit.as_deref(), Lang::Sv, servings != 1.0),
            }
        };
        let dates = week.as_deref().map(days_of);
        let days: Vec<CollectionDay> = if by_day {
            (0..=7)
                .map(|d| {
                    let weekday = (d > 0).then_some(d);
                    let date = weekday
                        .and_then(|d| dates.as_ref().map(|days| days[d as usize - 1].clone()));
                    CollectionDay {
                        today: date.as_deref() == Some(today),
                        past: date.as_deref().is_some_and(|d| d < today),
                        weekday,
                        date,
                        items: items
                            .iter()
                            .filter(|i| i.weekday == weekday)
                            .map(show)
                            .collect(),
                    }
                })
                .collect()
        } else {
            vec![CollectionDay {
                weekday: None,
                date: None,
                today: false,
                past: false,
                items: items.iter().map(show).collect(),
            }]
        };
        let empty = days
            .iter()
            .filter(|d| d.weekday.is_some() && !d.past && d.items.is_empty());
        Ok(CollectionView {
            empty_days: empty.clone().count() as i64,
            // a new dish goes on today in this week's menu, else on the first day without one
            next_day: days
                .iter()
                .find(|d| d.today)
                .or(empty.clone().next())
                .and_then(|d| d.weekday),
            id: id.into(),
            name: name.unwrap_or_default(),
            by_day,
            week_number: week.as_deref().map(|w| i64::from(week_number(w))),
            week,
            days,
        })
    }

    /// Makes a collection, or changes one. Without days it has no week.
    pub fn save_collection(
        &mut self,
        id: Option<&str>,
        name: &str,
        by_day: bool,
        week: Option<&str>,
    ) -> Result<String> {
        let name = name.trim();
        if name.is_empty() {
            return Err(Error::Bad("name".into()));
        }
        let week = week.filter(|_| by_day);
        if let Some(w) = week.filter(|w| !is_week(w)) {
            return Err(Error::Bad(format!("week {w}")));
        }
        let fields = vec![
            ("name", json!(name)),
            ("by_day", json!(i64::from(by_day))),
            ("week", json!(week)),
        ];
        match id {
            Some(id) => {
                self.must_exist("collection", id)?;
                let rows: [Fields; 1] = [("collection", id.into(), fields)];
                self.store.write_changed(&rows)?;
                Ok(id.into())
            }
            None => self.store.insert("collection", &fields),
        }
    }

    pub fn delete_collection(&mut self, id: &str) -> Result<()> {
        self.must_exist("collection", id)?;
        self.store.delete("collection", id)
    }

    /// The weeks to pick from for a menu: some around now, and the one it has. The
    /// first from this week on that has no menu yet is suggested.
    pub fn week_choices(&self, today: &str, chosen: Option<&str>) -> Result<Vec<WeekChoice>> {
        check_day(today)?;
        let now = week_of(today);
        let mut weeks: Vec<String> = (-2..=6).map(|n| shift_week(&now, n)).collect();
        if let Some(w) = chosen.filter(|w| is_week(w)) {
            weeks.push(w.into());
        }
        weeks.sort();
        weeks.dedup();
        let taken: Vec<String> = self
            .collections(today, None)?
            .into_iter()
            .filter_map(|c| c.week)
            .collect();
        let free = weeks
            .iter()
            .find(|w| **w >= now && !taken.contains(w))
            .cloned();
        Ok(weeks
            .into_iter()
            .map(|w| {
                let days = days_of(&w);
                WeekChoice {
                    number: i64::from(week_number(&w)),
                    from: days[0].clone(),
                    to: days[6].clone(),
                    this_week: w == now,
                    suggested: free.as_ref() == Some(&w),
                    week: w,
                }
            })
            .collect())
    }

    /// Adds a recipe, or a line of text ("Takeaway"): last in a menu's day, first in
    /// a plain collection. `servings`: None = as the recipe is written.
    pub fn add_to_collection(
        &mut self,
        collection: &str,
        recipe: Option<&str>,
        title: &str,
        weekday: Option<i64>,
        servings: Option<f64>,
    ) -> Result<String> {
        let by_day = self.by_day(collection)?;
        check_weekday(weekday)?;
        check_servings(servings)?;
        let title = title.trim();
        match recipe {
            Some(r) => self.must_exist("recipe", r)?,
            None if title.is_empty() => return Err(Error::Bad("title".into())),
            None => {}
        }
        let position = if by_day {
            self.next_position("collection_item", "collection_id = ?1", [collection])?
        } else {
            self.one::<f64>(
                "SELECT min(position) FROM collection_item WHERE collection_id = ?1 AND deleted = 0",
                [collection],
            )?
            .map_or(0.0, |p| p.ceil() - 1.0)
        };
        self.store.insert(
            "collection_item",
            &[
                ("collection_id", json!(collection)),
                ("recipe_id", json!(recipe)),
                (
                    "title",
                    match recipe {
                        Some(_) => Value::Null,
                        None => json!(title),
                    },
                ),
                ("weekday", json!(weekday.filter(|_| by_day))),
                ("servings", opt(servings.filter(|_| recipe.is_some()))),
                ("position", json!(position)),
            ],
        )
    }

    /// Takes a recipe out of a collection, every time it is in it.
    pub fn remove_from_collection(&mut self, collection: &str, recipe: &str) -> Result<()> {
        let rows: Vec<Fields> = self
            .items(collection)?
            .into_iter()
            .filter(|i| i.recipe.as_deref() == Some(recipe))
            .map(|i| ("collection_item", i.id, vec![("deleted", json!(1))]))
            .collect();
        self.store.write_changed(&rows)
    }

    pub fn remove_collection_item(&mut self, id: &str) -> Result<()> {
        self.must_exist("collection_item", id)?;
        self.store.delete("collection_item", id)
    }

    /// Puts back what `remove_collection_item` took away ("Ångra").
    pub fn restore_collection_item(&mut self, id: &str) -> Result<()> {
        self.store
            .write("collection_item", id, &[("deleted", json!(0))])
    }

    /// How many an item is for; None = as the recipe is written.
    pub fn set_item_servings(&mut self, id: &str, servings: Option<f64>) -> Result<()> {
        self.must_exist("collection_item", id)?;
        check_servings(servings)?;
        self.store
            .write("collection_item", id, &[("servings", opt(servings))])
    }

    /// Moves an item to a day (None = no day yet), before another item there or last.
    /// Only its own row changes, so two people sorting the same menu both get theirs.
    pub fn move_collection_item(
        &mut self,
        id: &str,
        weekday: Option<i64>,
        before: Option<&str>,
    ) -> Result<()> {
        self.must_exist("collection_item", id)?;
        check_weekday(weekday)?;
        if before == Some(id) {
            return Ok(());
        }
        let collection: String = self
            .one(
                "SELECT collection_id FROM collection_item WHERE id = ?1",
                [id],
            )?
            .unwrap_or_default();
        let by_day = self.by_day(&collection)?;
        let mut there: Vec<Item> = self.items(&collection)?;
        there.retain(|i| i.id != id && (!by_day || i.weekday == weekday));
        let at = match before {
            Some(b) => there
                .iter()
                .position(|i| i.id == b)
                .ok_or_else(|| Error::Bad("no such collection_item".into()))?,
            None => there.len(),
        };
        let mut rows: Vec<Fields> = vec![];
        let position = match (at.checked_sub(1).map(|i| &there[i]), there.get(at)) {
            (None, None) => 0.0,
            (Some(a), None) => a.position.floor() + 1.0,
            (None, Some(b)) => b.position.ceil() - 1.0,
            (Some(a), Some(b)) if b.position - a.position > TIGHT => {
                f64::midpoint(a.position, b.position)
            }
            // no room between them: number the whole day again
            _ => {
                for (n, i) in there.iter().enumerate() {
                    let n = if n < at { n } else { n + 1 };
                    rows.push((
                        "collection_item",
                        i.id.clone(),
                        vec![("position", json!(n as f64))],
                    ));
                }
                at as f64
            }
        };
        let mut fields = vec![("position", json!(position))];
        if by_day {
            fields.push(("weekday", json!(weekday)));
        }
        rows.push(("collection_item", id.into(), fields));
        self.store.write_changed(&rows)
    }

    /// Everything a collection needs onto a shopping list, each recipe for its
    /// servings. Returns how many recipes that was.
    pub fn add_collection_to_list(&mut self, list: &str, collection: &str) -> Result<i64> {
        self.must_exist("collection", collection)?;
        let dishes: Vec<(String, f64, LogPicks)> = self
            .items(collection)?
            .into_iter()
            .filter_map(|i| Some((i.recipe?, i.servings.unwrap_or(0.0), LogPicks::default())))
            .collect();
        self.add_dishes_to_list(list, &dishes)?;
        Ok(dishes.len() as i64)
    }

    /// Fills a menu's day, or all its days without a dish (not those that have been),
    /// with recipes that do the week good: what is planned already counts as eaten, on
    /// top of the last 7 days, so nothing repeats and fish and legumes spread out.
    /// Meals only, no treats. Returns what was added.
    pub fn suggest_dishes(
        &mut self,
        collection: &str,
        weekday: Option<i64>,
        today: &str,
    ) -> Result<Vec<String>> {
        check_weekday(weekday)?;
        let view = self.collection(collection, today)?;
        let days: Vec<i64> = match weekday {
            Some(d) => vec![d],
            None => view
                .days
                .iter()
                .filter(|d| !d.past && d.items.is_empty())
                .filter_map(|d| d.weekday)
                .collect(),
        };
        if !view.by_day {
            return Err(Error::Bad("not a menu".into()));
        }
        let planned: Vec<String> = view
            .days
            .iter()
            .flat_map(|d| &d.items)
            .filter_map(|i| i.recipe_id.clone())
            .collect();
        let targets = self.targets()?;
        let entries: Vec<_> = self
            .entries(&add_days(today, -6), today)?
            .iter()
            .map(|e| (balance_entry(e), e.recipe_id.clone()))
            .collect();
        let mut ctx = week_context(&entries, today, targets, None);
        let picks = Picks {
            usual: self.usual()?,
            ..Default::default()
        };
        let data = self.data()?;
        for r in &planned {
            let f = recipe_facts(&data, r, 1.0, &picks);
            add_facts(&mut ctx.week, &f, 1.0);
            ctx.fish_days += usize::from(f.grams(Group::Fish) >= 50.0);
            ctx.legume_days += usize::from(f.grams(Group::Legumes) >= 40.0);
        }
        let candidates: Vec<Candidate> = self
            .recipe_cards()?
            .into_iter()
            .filter(|c| {
                kind_of_tags(&c.tags) == RecipeKind::Food
                    && c.tags.iter().any(|t| MEAL_TAGS.contains(&t.as_str()))
                    && !planned.contains(&c.id)
            })
            .map(|c| {
                let n = recipe_nutrition(&data, &c.id, &picks).per_serving;
                Candidate {
                    facts: recipe_facts(&data, &c.id, 1.0, &picks),
                    kcal: n.get("kcal").copied(),
                    treat: is_treat(&n),
                    density: density(&n),
                    slug: String::new(),
                    title: c.title,
                    id: c.id,
                }
            })
            .filter(|c| !c.treat)
            .collect();
        let mut out = vec![];
        for (day, s) in days
            .iter()
            .zip(plan_days(&candidates, &ctx, days.len(), &mut chance))
        {
            self.add_to_collection(collection, Some(&s.candidate.id), "", Some(*day), None)?;
            out.push(s.candidate.title);
        }
        Ok(out)
    }

    /// Whether a recipe is in any collection.
    pub(super) fn is_saved(&self, recipe: &str) -> Result<bool> {
        let n: Option<i64> = self.one(
            "SELECT 1 FROM collection_item i JOIN collection c ON c.id = i.collection_id
             WHERE i.recipe_id = ?1 AND i.deleted = 0 AND c.deleted = 0 LIMIT 1",
            params![recipe],
        )?;
        Ok(n.is_some())
    }
}
