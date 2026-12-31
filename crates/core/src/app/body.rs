//! Kropp: the weight and what a tape measure says, over time, and what that comes to
//! (`food::body`). Which measurements are followed is one's own choice; a day has one of
//! each, kept in `measure`, the weight in `weight` as before.

use std::collections::BTreeMap;

use serde_json::json;

use super::profile::named;
use super::trends::weight;
use super::view::*;
use super::{App, json as parse};
use crate::food::body::{Measure, Tape, Worked};
use crate::food::goals::{Sex, age_on};
use crate::food::trends::weight_trend;
use crate::food::week::{add_days, days_between, is_day, monday, week_of};
use crate::store::{Error, Result};

/// Followed until one has chosen.
const FIRST: [Measure; 1] = [Measure::Waist];
/// The formulas are made from adults.
const GROWN_UP: i32 = 18;
/// More days than this and a slot of the curve is a week.
const MAX_DAYS: i64 = 372;

/// What was measured, by day.
type Days = BTreeMap<String, f64>;

/// The latest up to a day.
fn latest<'a>(of: &'a Days, day: &str) -> Option<(&'a String, &'a f64)> {
    of.range(..=day.to_string()).next_back()
}

fn change(of: &Days, from: &str, to: &str) -> Option<MeasureChange> {
    let mut shown = of.range(from.to_string()..=to.to_string());
    let (since, first) = shown.next()?;
    let (_, last) = shown.next_back()?;
    Some(MeasureChange {
        by: last - first,
        since: since.clone(),
    })
}

fn days(from: &str, to: &str) -> Result<i64> {
    let n = if is_day(from) && is_day(to) {
        days_between(from, to) + 1
    } else {
        0
    };
    if (1..=80_000).contains(&n) {
        Ok(n)
    } else {
        Err(Error::Bad(format!("days {from} {to}")))
    }
}

/// Weeks and not days, for many of them: the average of what there is in each.
fn slots(columns: Vec<TrendColumn>) -> Vec<TrendColumn> {
    if columns.len() as i64 <= MAX_DAYS {
        return columns;
    }
    let mut by: BTreeMap<String, (Vec<f64>, Option<f64>)> = BTreeMap::new();
    for c in columns {
        let w = by.entry(monday(&week_of(&c.day))).or_default();
        w.0.extend(c.value);
        w.1 = c.smooth.or(w.1);
    }
    by.into_iter()
        .map(|(day, (all, smooth))| TrendColumn {
            day,
            value: (!all.is_empty()).then(|| all.iter().sum::<f64>() / all.len() as f64),
            smooth,
        })
        .collect()
}

/// Who it is, as far as the profile says.
struct Who {
    sex: Option<Sex>,
    height: Option<f64>,
    birth: Option<String>,
}

/// What one wants it to be. Body fat has one goal, measured or worked out.
fn goal_of(p: &ProfileView, key: &str) -> Option<f64> {
    match key {
        "weight" => p.goal_weight,
        "waist" => p.goal_waist,
        "fat" | "body_fat" => p.goal_body_fat,
        _ => None,
    }
}

impl App {
    /// The measurements followed, in the order they are shown.
    pub(super) fn followed(&self) -> Result<Vec<String>> {
        let chosen: Option<Vec<String>> = parse(self.one(
            "SELECT measures FROM profile WHERE id = 'profile' AND deleted = 0",
            [],
        )?);
        let on = |m: &Measure| match &chosen {
            Some(c) => c.iter().any(|k| k == m.key()),
            None => FIRST.contains(m),
        };
        Ok(Measure::ALL
            .into_iter()
            .filter(on)
            .map(|m| m.key().into())
            .collect())
    }

    /// Chooses which measurements to follow. What was measured stays when one is left out.
    pub fn follow(&mut self, measures: &[String]) -> Result<()> {
        if let Some(k) = measures.iter().find(|k| Measure::of(k).is_none()) {
            return Err(Error::Bad(format!("nothing called {k}")));
        }
        self.store.write_changed(&[(
            "profile",
            "profile".to_string(),
            vec![
                ("deleted", json!(0)),
                ("measures", json!(json!(measures).to_string())),
            ],
        )])
    }

    fn measured(&self, kind: Measure) -> Result<Days> {
        let mut st = self.store.conn().prepare_cached(
            "SELECT day, value FROM measure WHERE kind = ?1 AND deleted = 0 AND day IS NOT NULL AND value IS NOT NULL",
        )?;
        let v = st
            .query_map([kind.key()], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    fn weighed(&self) -> Result<Days> {
        Ok(self
            .weighings("", "9999")?
            .into_iter()
            .map(|w| (w.day, w.kg))
            .collect())
    }

    fn who(&self) -> Result<Who> {
        let of = |c: &str| {
            self.one::<String>(
                &format!("SELECT {c} FROM profile WHERE id = 'profile' AND deleted = 0"),
                [],
            )
        };
        Ok(Who {
            sex: of("sex")?.as_deref().and_then(named),
            birth: of("birth_date")?.filter(|b| is_day(b)),
            height: self.one(
                "SELECT height FROM profile WHERE id = 'profile' AND deleted = 0",
                [],
            )?,
        })
    }

    /// Something worked out, for each day one of its measurements was taken: with the
    /// latest there was of the others. And what it says of the last of those days.
    fn worked(&self, what: Worked, who: &Who) -> Result<(Days, Option<String>)> {
        let (Some(height), sex) = (who.height, who.sex) else {
            return Ok(Default::default());
        };
        // the only one that doesn't ask
        let Some(sex) = sex.or((what == Worked::WaistHeight).then_some(Sex::Male)) else {
            return Ok(Default::default());
        };
        let mut of: BTreeMap<Measure, Days> = BTreeMap::new();
        for m in what.takes(sex) {
            of.insert(*m, self.measured(*m)?);
        }
        let weights = self.weighed()?;
        let mut days: Vec<&String> = of.values().flat_map(|d| d.keys()).collect();
        days.sort();
        days.dedup();
        let (mut out, mut level) = (Days::new(), None);
        for day in days {
            let at = |m: Measure| Some(*latest(of.get(&m)?, day)?.1);
            let age = who.birth.as_deref().map(|b| age_on(b, day));
            if age.is_some_and(|a| a < GROWN_UP) || (what == Worked::Visceral && age.is_none()) {
                continue;
            }
            let tape = Tape {
                sex,
                height,
                age: age.map_or(0.0, f64::from),
                weight: latest(&weights, day).map(|w| *w.1),
                waist: at(Measure::Waist),
                hips: at(Measure::Hips),
                neck: at(Measure::Neck),
                thigh: at(Measure::Thigh),
            };
            if let Some(v) = tape.work_out(what) {
                out.insert(day.clone(), v);
                level = tape.level(what).map(Into::into);
            }
        }
        Ok((out, level))
    }

    /// What it takes that there is nothing of.
    fn needs(&self, what: Worked, who: &Who) -> Result<Vec<String>> {
        let mut out: Vec<String> = vec![];
        if what != Worked::WaistHeight && who.sex.is_none() {
            out.push("sex".into());
        }
        if who.height.is_none() {
            out.push("height".into());
        }
        if what == Worked::Visceral && who.birth.is_none() {
            out.push("birth_date".into());
        }
        let sex = who.sex.unwrap_or(Sex::Male);
        for m in what.takes(sex) {
            if self.measured(*m)?.is_empty() {
                out.push(m.key().into());
            }
        }
        if what.takes_weight(sex) && self.weighed()?.is_empty() {
            out.push("weight".into());
        }
        Ok(out)
    }

    /// How the body goes over the days picked.
    pub fn body(&mut self, from: &str, to: &str, today: &str) -> Result<BodyView> {
        days(from, to)?;
        let weighed = self.weighed()?;
        let up_to: Vec<_> = weighed
            .range(..=to.to_string())
            .map(|(d, kg)| (d.clone(), *kg))
            .collect();
        let mine = self.profile(today)?;
        let goal = mine.goal_weight;
        let weight = weight(&weight_trend(&up_to, 0.1), from, to, today, goal).map(|w| {
            let days = slots(w.days);
            WeightTrend { days, ..w }
        });
        let last_weight = up_to.last().map(|(day, kg)| WeightView {
            day: day.clone(),
            kg: *kg,
        });
        let mut since = weighed.into_keys().next();
        let mut measures = vec![];
        for key in self.followed()? {
            let Some(m) = Measure::of(&key) else { continue };
            let of = self.measured(m)?;
            since = since.into_iter().chain(of.keys().next().cloned()).min();
            let last = latest(&of, to);
            measures.push(MeasureView {
                goal: goal_of(&mine, &key),
                key,
                unit: m.unit().into(),
                value: last.map(|l| *l.1),
                day: last.map(|l| l.0.clone()),
                change: change(&of, from, to),
            });
        }
        let who = self.who()?;
        let child = who
            .birth
            .as_deref()
            .is_some_and(|b| age_on(b, today) < GROWN_UP);
        let mut worked = vec![];
        for what in Worked::ALL.into_iter().filter(|_| !child) {
            let (of, level) = self.worked(what, &who)?;
            worked.push(WorkedView {
                key: what.key().into(),
                value: latest(&of, to).map(|l| *l.1),
                level,
                change: change(&of, from, to),
                goal: goal_of(&mine, what.key()),
                needs: if of.is_empty() {
                    self.needs(what, &who)?
                } else {
                    vec![]
                },
            });
        }
        Ok(BodyView {
            weight,
            last_weight,
            measures,
            worked,
            since,
        })
    }

    /// The weight, a measurement or something worked out from them, over the days picked.
    pub fn measure_history(&mut self, key: &str, from: &str, to: &str) -> Result<MeasureHistory> {
        let n = days(from, to)?;
        let (of, unit) = if key == "weight" {
            (self.weighed()?, "kg")
        } else if let Some(m) = Measure::of(key) {
            (self.measured(m)?, m.unit())
        } else if let Some(w) = Worked::of(key) {
            (self.worked(w, &self.who()?)?.0, w.unit())
        } else {
            return Err(Error::Bad(format!("nothing called {key}")));
        };
        let shown: Vec<_> = of.range(from.to_string()..=to.to_string()).collect();
        let v: Vec<f64> = shown.iter().map(|x| *x.1).collect();
        let some = !v.is_empty();
        let goal = goal_of(&self.profile(to)?, key);
        Ok(MeasureHistory {
            goal,
            key: key.into(),
            unit: unit.into(),
            days: slots(
                (0..n)
                    .map(|i| {
                        let day = add_days(from, i);
                        TrendColumn {
                            value: of.get(&day).copied(),
                            smooth: None,
                            day,
                        }
                    })
                    .collect(),
            ),
            weekly: n > MAX_DAYS,
            times: shown
                .into_iter()
                .rev()
                .map(|(day, v)| MeasureTime {
                    day: day.clone(),
                    value: *v,
                })
                .collect(),
            average: some.then(|| v.iter().sum::<f64>() / v.len() as f64),
            lowest: some.then(|| v.iter().copied().fold(f64::INFINITY, f64::min)),
            highest: some.then(|| v.iter().copied().fold(f64::NEG_INFINITY, f64::max)),
        })
    }

    /// What was measured on a day, of anything.
    pub(super) fn measured_on(&self, day: &str) -> Result<Vec<BodyValue>> {
        let mut out = vec![];
        for m in Measure::ALL {
            if let Some(v) = self.measured(m)?.get(day) {
                out.push(BodyValue {
                    key: m.key().into(),
                    value: Some(*v),
                });
            }
        }
        Ok(out)
    }

    /// What can be filled in for a day: the weight, what is followed, and anything else
    /// there is for the day.
    pub fn body_form(&self, day: &str) -> Result<BodyForm> {
        if !is_day(day) {
            return Err(Error::Bad(format!("day {day}")));
        }
        let weights = self.weighed()?;
        let followed = self.followed()?;
        let before = |of: &Days| {
            of.range(..day.to_string())
                .next_back()
                .map(|(d, v)| MeasureTime {
                    day: d.clone(),
                    value: *v,
                })
        };
        let mut fields = vec![];
        for m in Measure::ALL {
            let of = self.measured(m)?;
            let value = of.get(day).copied();
            if value.is_some() || followed.iter().any(|k| k == m.key()) {
                fields.push(BodyField {
                    key: m.key().into(),
                    unit: m.unit().into(),
                    value,
                    last: before(&of),
                });
            }
        }
        Ok(BodyForm {
            weight: weights.get(day).copied(),
            weight_last: before(&weights).map(|w| WeightView {
                day: w.day,
                kg: w.value,
            }),
            fields,
        })
    }

    /// Saves what was filled in for a day, all or nothing. Left empty: not measured, also
    /// when it was before.
    pub fn save_body(
        &mut self,
        day: &str,
        weight: Option<f64>,
        values: &[BodyValue],
    ) -> Result<()> {
        if !is_day(day) {
            return Err(Error::Bad(format!("day {day}")));
        }
        if weight.is_some_and(|k| !(k > 0.0 && k < 500.0)) {
            return Err(Error::Bad("weight".into()));
        }
        let tenth = |v: f64| (v * 10.0).round() / 10.0;
        let mut rows = vec![];
        match weight {
            Some(k) => rows.push((
                "weight",
                day.to_string(),
                vec![("deleted", json!(0)), ("kg", json!(tenth(k)))],
            )),
            None if self.weighed()?.contains_key(day) => {
                rows.push(("weight", day.to_string(), vec![("deleted", json!(1))]));
            }
            None => {}
        }
        for v in values {
            let m = Measure::of(&v.key)
                .ok_or_else(|| Error::Bad(format!("nothing called {}", v.key)))?;
            let id = format!("{day}/{}", m.key());
            match v.value {
                Some(x) if !m.sensible(x) => return Err(Error::Bad("measure".into())),
                Some(x) => rows.push((
                    "measure",
                    id,
                    vec![
                        ("deleted", json!(0)),
                        ("day", json!(day)),
                        ("kind", json!(m.key())),
                        ("value", json!(tenth(x))),
                    ],
                )),
                None if self.measured(m)?.contains_key(day) => {
                    rows.push(("measure", id, vec![("deleted", json!(1))]));
                }
                None => {}
            }
        }
        self.store.write_changed(&rows)
    }

    /// Takes away one time something was measured: "2026-12-25/waist", ".../weight".
    pub(super) fn forget_measure(&mut self, id: &str) -> Result<()> {
        match id.split_once('/') {
            Some((day, "weight")) => self.store.delete("weight", day),
            Some((day, k)) if is_day(day) && Measure::of(k).is_some() => {
                self.store.delete("measure", id)
            }
            _ => Err(Error::Bad(format!("nothing called {id}"))),
        }
    }

    /// Takes away everything weighed and measured on a day.
    pub(super) fn forget_body(&mut self, day: &str) -> Result<()> {
        let gone: Vec<_> = self
            .measured_on(day)?
            .into_iter()
            .map(|v| BodyValue { value: None, ..v })
            .collect();
        self.save_body(day, None, &gone)
    }
}
