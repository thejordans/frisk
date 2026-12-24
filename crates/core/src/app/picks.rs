//! What a recipe is made with: which of a line's alternatives and kinds, and for one
//! log entry also other amounts, ingredients swapped, left out or added (Food's
//! `RecipeLines.svelte` and the picks in `server/log.ts`).
//!
//! The app holds picks as text it never looks into: every change goes through here
//! and gives the text back. None = as the recipe is written.

use std::sync::Arc;

use serde_json::Value;

use super::log::picks_of;
use super::view::*;
use super::{App, Usual};
use crate::food::balance::{points, recipe_facts};
use crate::food::dishes::{PARTS_ID, Part, with_parts};
use crate::food::format::{lang, quantity, say, unit_label};
use crate::food::log::{LogPicks, changed_lines, default_amount, log_units};
use crate::food::nutrients::{Units, fmt_amount, grams_of, is_mass, is_volume, resolve};
use crate::food::recipe_nutrition::{
    EXTRA_AT, LineOverride, LineResult, LineStatus, NData, NLine, RecipeResult, counted_as,
    kinds_of, recipe_nutrition,
};
use crate::store::{Error, Result};

/// Closer than this to what the recipe says is what the recipe says.
const SAME_GRAMS: f64 = 0.05;

pub(super) fn read_picks(text: Option<&str>) -> Result<LogPicks> {
    match text {
        Some(t) if !t.trim().is_empty() => {
            serde_json::from_str(t).map_err(|_| Error::Bad("picks".into()))
        }
        _ => Ok(LogPicks::default()),
    }
}

/// As stored; null when nothing is picked.
pub(super) fn picks_value(p: &LogPicks) -> Value {
    if *p == LogPicks::default() {
        Value::Null
    } else {
        serde_json::to_value(p).unwrap_or(Value::Null)
    }
}

/// As the app holds them. Through `Value`, whose keys are sorted: the same picks are
/// the same text.
pub(super) fn picks_text(p: &LogPicks) -> Option<String> {
    match picks_value(p) {
        Value::Null => None,
        v => Some(v.to_string()),
    }
}

/// Something made of lines: a recipe, or a dish built from ingredients.
pub(super) struct Made {
    pub data: Arc<NData>,
    pub id: String,
    pub usual: Usual,
    /// The restaurant adjustment comes on top.
    pub extra: bool,
}

impl Made {
    fn lines(&self) -> &[NLine] {
        self.data.recipes.get(&self.id).map_or(&[], |r| &r.lines)
    }

    fn line(&self, at: i64) -> Option<&NLine> {
        self.lines().iter().find(|l| l.position == at)
    }

    /// What part of the whole `eaten` servings are.
    fn part(&self, eaten: f64) -> f64 {
        let servings = self
            .data
            .recipes
            .get(&self.id)
            .and_then(|r| r.servings)
            .filter(|s| *s > 0.0)
            .unwrap_or(1.0);
        eaten / servings
    }

    pub fn count(&self, p: &LogPicks) -> RecipeResult {
        recipe_nutrition(&self.data, &self.id, &picks_of(&self.usual, Some(p)))
    }

    fn units(&self, grocery: &str) -> Units {
        resolve(grocery, |i| self.data.entry(i)).units
    }

    fn name(&self, grocery: &str) -> String {
        self.data
            .groceries
            .get(grocery)
            .map_or(String::new(), |g| g.name.clone())
    }

    /// What a line is now, for the whole recipe.
    fn state(&self, r: &LineResult, p: &LogPicks) -> State {
        let own = self.line(r.used);
        let changed = match r.position - EXTRA_AT {
            n if n >= 0 => p.extra.get(n as usize),
            _ => p.line_at.get(&r.position),
        };
        let written = own.and_then(|l| {
            let q = l.quantity_min?;
            Some((l.quantity_max.map_or(q, |m| (q + m) / 2.0), l.unit.clone()))
        });
        let name = |g: Option<&String>| match g {
            Some(g) => self.name(g),
            None => own.map_or(String::new(), |l| l.name.clone()),
        };
        match changed {
            Some(o) if o.grams > 0.0 => {
                let units = o.grocery_id.as_deref().map(|g| self.units(g));
                // the unit it was changed in, else the recipe's, when we know what one weighs
                let (unit, per) = [o.unit.clone(), own.and_then(|l| l.unit.clone())]
                    .into_iter()
                    .flatten()
                    .find_map(|u| Some((grams_of(1.0, Some(&u), units.as_ref()?)?, u)))
                    .map_or(("g".to_string(), 1.0), |(g, u)| (u, g));
                State {
                    name: name(o.grocery_id.as_ref()),
                    grocery: o.grocery_id.clone(),
                    grams: Some(o.grams),
                    amount: Some((o.grams / per, Some(unit))),
                    changed: true,
                    removed: false,
                }
            }
            _ => {
                let grocery = match changed {
                    Some(_) => own.and_then(|l| l.grocery_id.clone()),
                    None => r.grocery_id.clone(),
                };
                let grams = grocery.as_ref().and_then(|g| {
                    let (q, u) = written.as_ref()?;
                    grams_of(*q, u.as_deref(), &self.units(g))
                });
                State {
                    name: name(grocery.as_ref()),
                    grocery,
                    grams,
                    amount: written,
                    changed: changed.is_some(),
                    removed: changed.is_some(),
                }
            }
        }
    }

    /// The picks with one of a line's alternatives ("alt:3") or kinds ("kind:<id>").
    pub fn picked(&self, p: &LogPicks, at: i64, key: &str) -> Result<LogPicks> {
        let made = self;
        let mut p = p.clone();
        let bad = || Error::Bad("no such choice".into());
        match key.split_once(':').ok_or_else(bad)? {
            ("alt", n) => {
                let n: i64 = n.parse().map_err(|_| bad())?;
                let l = made.line(n).ok_or_else(bad)?;
                if n != at && l.alternative_of != Some(at) {
                    return Err(bad());
                }
                // the first one is kept as a pick too: the shopping list needn't ask
                p.alt_at.insert(at, n);
                p.kind_at.remove(&at);
                p.line_at.remove(&at);
            }
            ("kind", g) => {
                let used = made.result(at, &p)?.used;
                let own = made
                    .line(used)
                    .and_then(|l| l.grocery_id.clone())
                    .ok_or_else(bad)?;
                if !made.kinds(Some(&own)).iter().any(|(k, _)| k == g) {
                    return Err(bad());
                }
                if let Some(o) = p.line_at.get_mut(&at).filter(|o| o.grams > 0.0) {
                    o.grocery_id = Some(g.into());
                } else {
                    p.line_at.remove(&at);
                    if counted_as(&made.data, &own, None, &made.usual) == g {
                        p.kind_at.remove(&at);
                    } else {
                        p.kind_at.insert(at, g.into());
                    }
                }
            }
            _ => return Err(bad()),
        }
        Ok(p)
    }

    /// What a serving changes by with other picks: "−120 kcal", and points for those who
    /// count them. Empty when it is nothing to speak of.
    pub fn delta(
        &self,
        (now, p): (&RecipeResult, &LogPicks),
        other: &LogPicks,
        points_too: bool,
    ) -> String {
        if now.counted == 0 {
            return String::new();
        }
        let n = self.count(other);
        let kcal = |r: &RecipeResult| r.per_serving.get("kcal").copied().unwrap_or(0.0);
        let sign = |x: f64| {
            let sign = if x > 0.0 { '+' } else { '−' };
            format!("{sign}{}", fmt_amount(x.abs(), lang()))
        };
        let mut out = vec![];
        let d = (kcal(&n) - kcal(now)).round();
        if d.abs() >= 5.0 {
            out.push(format!("{} kcal", sign(d)));
        }
        if points_too {
            let of = |r: &RecipeResult, p: &LogPicks| {
                let f = recipe_facts(&self.data, &self.id, 1.0, &picks_of(&self.usual, Some(p)));
                points(&r.per_serving, &f.zero)
            };
            let d = of(&n, other) - of(now, p);
            if d != 0.0 {
                out.push(format!("{} {}", sign(d), say("p", "pts")));
            }
        }
        out.join(" · ")
    }

    fn result(&self, at: i64, p: &LogPicks) -> Result<LineResult> {
        self.count(p)
            .lines
            .into_iter()
            .find(|l| l.position == at)
            .ok_or_else(|| Error::Bad("no such line".into()))
    }

    /// The kinds a line can be made with: what the recipe says first; empty when
    /// there is nothing to choose between.
    pub fn kinds(&self, grocery: Option<&str>) -> Vec<(String, String)> {
        let Some(g) = grocery.filter(|g| self.data.groceries.contains_key(*g)) else {
            return vec![];
        };
        let kinds = kinds_of(&self.data.groceries, g);
        if kinds.is_empty() {
            return vec![];
        }
        std::iter::once((g.to_string(), self.name(g)))
            .chain(
                kinds
                    .into_iter()
                    .map(|k| (k.entry.id.clone(), k.name.clone())),
            )
            .collect()
    }
}

struct State {
    name: String,
    grocery: Option<String>,
    grams: Option<f64>,
    /// In its unit.
    amount: Option<(f64, Option<String>)>,
    changed: bool,
    removed: bool,
}

/// "2 dl", "1 st".
pub(super) fn amount_text(q: f64, unit: Option<&str>) -> String {
    let n = quantity(q, None, unit, lang());
    match unit {
        Some(u) => format!("{n} {}", unit_label(u, lang(), q > 1.0)),
        None => n,
    }
}

fn is_piece(unit: &str) -> bool {
    !is_mass(unit) && !is_volume(unit)
}

fn check_eaten(eaten: f64) -> Result<()> {
    if eaten.is_finite() && eaten > 0.0 {
        Ok(())
    } else {
        Err(Error::Bad("amount".into()))
    }
}

impl App {
    /// The parts of a dish built from ingredients.
    pub(super) fn dish_parts(&self, dish: &str) -> Result<Vec<Part>> {
        let mut st = self.store.conn().prepare_cached(
            "SELECT p.grocery_id, p.sub_recipe_id, p.quantity, p.unit, p.name FROM dish_part p WHERE p.dish_id = ?1 AND p.deleted = 0 ORDER BY p.position, p.id",
        )?;
        let v = st
            .query_map([dish], |r| {
                Ok(Part {
                    grocery_id: r.get(0)?,
                    sub_recipe_id: r.get(1)?,
                    quantity: r.get(2)?,
                    unit: r.get(3)?,
                    name: r.get::<_, Option<String>>(4)?.unwrap_or_default(),
                })
            })?
            .collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    /// Whether something to log has ingredients that can be changed.
    pub(super) fn has_lines(&mut self, kind: &str, id: &str) -> Result<bool> {
        Ok(match kind {
            "recipe" => self
                .data()?
                .recipes
                .get(id)
                .is_some_and(|r| !r.lines.is_empty()),
            "dish" => !self.dish_parts(id)?.is_empty(),
            _ => false,
        })
    }

    pub(super) fn made(&mut self, kind: &str, id: &str) -> Result<Made> {
        let data = self.data()?;
        match kind {
            "recipe" if data.recipes.contains_key(id) => Ok(Made {
                data,
                id: id.into(),
                usual: self.usual()?,
                extra: false,
            }),
            "dish" => {
                let parts = self.dish_parts(id)?;
                if parts.is_empty() {
                    return Err(Error::Bad("no such dish".into()));
                }
                let extra: Option<i64> =
                    self.one("SELECT restaurant_extra FROM dish WHERE id = ?1", [id])?;
                Ok(Made {
                    data: Arc::new(with_parts(&data, &parts)),
                    id: PARTS_ID.into(),
                    // a dish eaten out was made their way, not mine
                    usual: Usual::new(),
                    extra: extra == Some(1),
                })
            }
            _ => Err(Error::Bad("no such recipe".into())),
        }
    }

    /// What a recipe or a built dish is made of for the servings eaten, with the picks.
    pub fn entry_lines(
        &mut self,
        kind: &str,
        id: &str,
        eaten: f64,
        picks: Option<&str>,
    ) -> Result<EntryLines> {
        check_eaten(eaten)?;
        let made = self.made(kind, id)?;
        let p = read_picks(picks)?;
        let f = made.part(eaten);
        let lines = made
            .count(&p)
            .lines
            .iter()
            .map(|r| {
                let s = made.state(r, &p);
                let mut amount = s
                    .amount
                    .as_ref()
                    .map_or(String::new(), |(q, u)| amount_text(q * f, u.as_deref()));
                let mass = s
                    .amount
                    .as_ref()
                    .is_some_and(|(_, u)| u.as_deref().is_some_and(is_mass));
                if let Some(g) = s.grams.filter(|_| !mass) {
                    amount = format!("{amount} · {}", amount_text(g * f, Some("g")));
                }
                EntryLine {
                    at: r.position,
                    name: s.name,
                    amount: if s.removed { String::new() } else { amount },
                    kcal: r.kcal.filter(|_| !s.removed).map(|k| k * f),
                    changed: s.changed,
                    status: match r.status {
                        LineStatus::Removed => "removed",
                        LineStatus::NoAmount => "no_amount",
                        LineStatus::NoValues | LineStatus::NoWeight | LineStatus::Text => {
                            "not_counted"
                        }
                        _ => "",
                    }
                    .into(),
                }
            })
            .collect();
        Ok(EntryLines {
            changed: changed_lines(Some(&p)),
            lines,
        })
    }

    /// One line to change (`at` None: one to add), or with another ingredient
    /// (`grocery`) in its place: the same amount of it, as far as that can be said.
    pub fn line_draft(
        &mut self,
        kind: &str,
        id: &str,
        eaten: f64,
        picks: Option<&str>,
        at: Option<i64>,
        grocery: Option<&str>,
    ) -> Result<LineDraft> {
        check_eaten(eaten)?;
        let made = self.made(kind, id)?;
        let p = read_picks(picks)?;
        let f = made.part(eaten);
        if let Some(g) = grocery.filter(|g| !made.data.groceries.contains_key(*g)) {
            return Err(Error::Bad(format!("no such grocery {g}")));
        }
        let Some(at) = at else {
            let g = grocery.ok_or_else(|| Error::Bad("no such grocery".into()))?;
            let units = made.units(g);
            let (amount, unit) = default_amount(&units);
            return Ok(LineDraft {
                at: None,
                grocery_id: Some(g.into()),
                name: made.name(g),
                amount: Some(amount),
                unit,
                units: log_units(&units),
                changed: false,
                removed: false,
                alternatives: vec![],
                kinds: vec![],
            });
        };
        let points_too = self.track()?.points;
        let counted = made.count(&p);
        let r = made.result(at, &p)?;
        let s = made.state(&r, &p);
        let delta = |key: &str| {
            made.picked(&p, at, key).map_or(String::new(), |q| {
                made.delta((&counted, &p), &q, points_too)
            })
        };
        let own = made.line(r.used);
        let written = own.and_then(|l| l.grocery_id.as_deref());
        let now = grocery.map(str::to_string).or(s.grocery.clone());
        let (mut amount, mut unit) = match &s.amount {
            Some((q, u)) => (Some(q * f), u.clone().unwrap_or_else(|| "st".into())),
            None => (None, "g".into()),
        };
        let mut units = vec![];
        if let Some(g) = &now {
            let weights = made.units(g);
            let per = |u: &str| grams_of(1.0, Some(u), &weights);
            if per(&unit).is_none() || (Some(g) != s.grocery.as_ref() && amount.is_none()) {
                // pieces of one thing say nothing about another without a weight for it:
                // the same grams, or a usual amount
                match s.grams {
                    Some(x) => (amount, unit) = (Some(x * f), "g".into()),
                    None if grocery.is_some() => {
                        let (a, u) = default_amount(&weights);
                        (amount, unit) = (Some(a), u);
                    }
                    None => (amount, unit) = (None, "g".into()),
                }
            } else if let Some(x) = s
                .grams
                .filter(|_| Some(g) != s.grocery.as_ref() && !is_piece(&unit))
            {
                // the same weight of it, not the same volume
                amount = per(&unit).map(|w| x * f / w);
            }
            units = log_units(&weights);
            if !units.contains(&unit) {
                units.push(unit.clone());
            }
        }
        let main = made.line(at);
        let mut alternatives: Vec<LineChoice> = made
            .lines()
            .iter()
            .filter(|l| l.position == at || l.alternative_of == Some(at))
            .map(|l| LineChoice {
                delta: delta(&format!("alt:{}", l.position)),
                key: format!("alt:{}", l.position),
                name: match &l.grocery_id {
                    Some(g) => made.name(g),
                    None => l.name.clone(),
                },
                selected: l.position == r.used,
            })
            .collect();
        if alternatives.len() < 2 || main.is_none() {
            alternatives.clear();
        }
        Ok(LineDraft {
            at: Some(at),
            name: match &now {
                Some(g) => made.name(g),
                None => s.name,
            },
            amount,
            unit,
            units,
            changed: s.changed,
            removed: s.removed,
            alternatives,
            kinds: made
                .kinds(written)
                .into_iter()
                .map(|(id, name)| LineChoice {
                    selected: now.as_ref() == Some(&id),
                    delta: delta(&format!("kind:{id}")),
                    key: format!("kind:{id}"),
                    name,
                })
                .collect(),
            grocery_id: now,
        })
    }

    /// Picks one of a line's alternatives or kinds (a `LineChoice`'s key). An
    /// alternative comes with its own amount; a kind keeps the one the line has.
    pub fn pick_line(
        &mut self,
        kind: &str,
        id: &str,
        picks: Option<&str>,
        at: i64,
        key: &str,
    ) -> Result<Option<String>> {
        let made = self.made(kind, id)?;
        let p = made.picked(&read_picks(picks)?, at, key)?;
        Ok(picks_text(&p))
    }

    /// Makes a line with `amount` `unit` of an ingredient for the servings eaten, or
    /// adds one (`at` None). 0 leaves it out.
    #[allow(clippy::too_many_arguments)]
    pub fn set_line(
        &mut self,
        kind: &str,
        id: &str,
        eaten: f64,
        picks: Option<&str>,
        at: Option<i64>,
        grocery: &str,
        amount: f64,
        unit: &str,
    ) -> Result<Option<String>> {
        check_eaten(eaten)?;
        if !(amount.is_finite() && amount >= 0.0) {
            return Err(Error::Bad("amount".into()));
        }
        let made = self.made(kind, id)?;
        if !made.data.groceries.contains_key(grocery) {
            return Err(Error::Bad("no such grocery".into()));
        }
        let mut p = read_picks(picks)?;
        let grams = grams_of(amount, Some(unit), &made.units(grocery))
            .ok_or_else(|| Error::Bad("no_weight".into()))?
            / made.part(eaten);
        let line = LineOverride {
            grocery_id: Some(grocery.into()),
            grams,
            unit: Some(unit.into()),
        };
        match at {
            None if grams > 0.0 => p.extra.push(line),
            None => {}
            Some(at) if grams == 0.0 => return self.drop_line(kind, id, picks, at),
            Some(at) if at >= EXTRA_AT => {
                *p.extra
                    .get_mut((at - EXTRA_AT) as usize)
                    .ok_or_else(|| Error::Bad("no such line".into()))? = line;
            }
            Some(at) => {
                p.line_at.remove(&at);
                let s = made.state(&made.result(at, &p)?, &p);
                let same = s.grocery.as_deref() == Some(grocery)
                    && s.grams.is_some_and(|g| (g - grams).abs() < SAME_GRAMS);
                if !same {
                    p.line_at.insert(at, line);
                }
            }
        }
        Ok(picks_text(&p))
    }

    /// Leaves a line out, or takes away one that was added.
    pub fn drop_line(
        &mut self,
        kind: &str,
        id: &str,
        picks: Option<&str>,
        at: i64,
    ) -> Result<Option<String>> {
        let made = self.made(kind, id)?;
        let mut p = read_picks(picks)?;
        let r = made.result(at, &p)?;
        if at >= EXTRA_AT {
            p.extra.remove((at - EXTRA_AT) as usize);
        } else {
            p.line_at.insert(
                at,
                LineOverride {
                    grocery_id: r.grocery_id,
                    grams: 0.0,
                    unit: None,
                },
            );
        }
        Ok(picks_text(&p))
    }

    /// Back to what the recipe says: one line, or all of them (`at` None). The
    /// alternatives and kinds picked stay.
    pub fn reset_line(&self, picks: Option<&str>, at: Option<i64>) -> Result<Option<String>> {
        let mut p = read_picks(picks)?;
        match at {
            Some(at) => {
                p.line_at.remove(&at);
            }
            None => {
                p.line_at.clear();
                p.extra.clear();
            }
        }
        Ok(picks_text(&p))
    }

    /// My usual kind of an ingredient, for every recipe that just says "mjölk";
    /// None = as written.
    pub fn set_usual_kind(&mut self, grocery: &str, kind: Option<&str>) -> Result<()> {
        self.must_exist("grocery", grocery)?;
        match kind {
            Some(k) => {
                let data = self.data()?;
                if k == grocery
                    || !crate::food::recipe_nutrition::is_kind_of(&data.groceries, k, grocery)
                {
                    return Err(Error::Bad("no such kind".into()));
                }
                self.store.write(
                    "kind_pref",
                    grocery,
                    &[("deleted", Value::from(0)), ("kind_id", Value::from(k))],
                )
            }
            None => self.store.delete("kind_pref", grocery),
        }
    }
}
