//! How the training goes: a week against the public advice, and Trender's part of it.
//!
//! The advice (Folkhälsomyndigheten 2021, as WHO's): at least 150 minutes a week that raise
//! the pulse, or half as many hard ones, and strength on two days. So a hard minute counts
//! twice, strength is counted in days and not in minutes, and a slow walk in neither.

use std::collections::BTreeMap;

use super::App;
use super::sessions::lifted;
use super::training::{Exercise, set_text};
use super::view::*;
use crate::Id;
use crate::food::week::{add_days, days_between, is_day, monday, week_of};
use crate::store::{Error, Result};
use crate::training::known::{self, GROUPS, MUSCLES};
use crate::training::{Count, Did, best, burn};

const MINUTES: f64 = 150.0;
const DAYS: i64 = 2;
/// METs from which a minute counts, and from which it counts twice.
const MODERATE: f64 = 3.0;
const HARD: f64 = 6.0;
/// Fewer sets than this don't make a day of strength.
const ENOUGH: usize = 3;
/// Without training for so long, the log says nothing of the week.
const A_WHILE: i64 = 28;
/// More days than this and a slot is a week.
const MAX_SLOTS: i64 = 31;
const MAX_DAYS: i64 = 372;
/// An exercise that also trains a muscle counts for half a set of it.
const ALSO: f64 = 0.5;

struct Set {
    exercise: Id,
    count: Count,
    body: bool,
    sides: bool,
    round: bool,
    warm: bool,
    did: Did,
}

struct Session {
    id: Id,
    day: String,
    title: String,
    activity: Option<String>,
    seconds: f64,
    effort: Option<String>,
    sets: Vec<Set>,
}

/// How much a minute counts for: 0, 1 or 2.
fn counts(met: f64, effort: Option<&str>) -> f64 {
    let hard = burn::EFFORTS
        .iter()
        .find(|e| Some(e.0) == effort)
        .map_or(1.0, |e| e.1);
    match met * hard {
        m if m >= HARD => 2.0,
        m if m >= MODERATE => 1.0,
        _ => 0.0,
    }
}

impl Session {
    /// Minutes that raise the pulse, and whether it was strength.
    fn gives(&self, exercises: &BTreeMap<&str, &Exercise>) -> (f64, bool) {
        let effort = self.effort.as_deref();
        let minutes = self.seconds / 60.0;
        if let Some(a) = &self.activity {
            return match a.as_str() {
                "strength" => (0.0, true),
                a => {
                    let met = burn::activity(a).map_or(0.0, |a| a.met);
                    (minutes * counts(met, effort), false)
                }
            };
        }
        let first = |s: &Set| {
            exercises
                .get(s.exercise.as_str())
                .and_then(|e| e.groups.first())
                .map(String::as_str)
        };
        let cardio = |s: &&Set| first(s) == Some("cardio");
        let strength = self
            .sets
            .iter()
            .filter(|s| !cardio(s) && first(s) != Some("mobility"))
            .count();
        let round = self.sets.iter().filter(|s| s.round).count();
        let pulse = if round > 0 && round * 2 >= self.sets.len() {
            minutes * counts(burn::CIRCUIT, effort)
        } else {
            // rowing or running in the middle of it
            let s: f64 = self
                .sets
                .iter()
                .filter(cardio)
                .filter_map(|s| s.did.seconds)
                .sum();
            (s / 60.0).min(minutes) * counts(burn::CIRCUIT, effort)
        };
        (pulse, strength >= ENOUGH)
    }
}

impl App {
    fn sessions(&self, from: &str, to: &str) -> Result<Vec<Session>> {
        let conn = self.store.conn();
        let mut st = conn.prepare_cached(
            "SELECT id, day, title, activity, seconds, effort FROM session
             WHERE deleted = 0 AND day BETWEEN ?1 AND ?2 ORDER BY day, started_at, id",
        )?;
        let mut out: Vec<Session> = st
            .query_map([from, to], |r| {
                Ok(Session {
                    id: r.get(0)?,
                    day: r.get(1)?,
                    title: r.get::<_, Option<String>>(2)?.unwrap_or_default(),
                    activity: r.get(3)?,
                    seconds: r.get::<_, Option<f64>>(4)?.unwrap_or(0.0),
                    effort: r.get(5)?,
                    sets: vec![],
                })
            })?
            .collect::<std::result::Result<_, _>>()?;
        let mut st = conn.prepare_cached(
            "SELECT exercise_id, count, body, sides, round, warm, reps, seconds, meters, weight FROM session_set
             WHERE session_id = ?1 AND deleted = 0 AND exercise_id IS NOT NULL ORDER BY position, id",
        )?;
        for s in &mut out {
            if s.title.is_empty() {
                s.title = s
                    .activity
                    .as_deref()
                    .and_then(burn::activity)
                    .map_or("", |a| a.name())
                    .into();
            }
            s.sets = st
                .query_map([&s.id], |r| {
                    let flag = |i| Ok::<_, rusqlite::Error>(r.get::<_, Option<i64>>(i)? == Some(1));
                    Ok(Set {
                        exercise: r.get(0)?,
                        count: r
                            .get::<_, Option<String>>(1)?
                            .and_then(|c| Count::of(&c))
                            .unwrap_or_default(),
                        body: flag(2)?,
                        sides: flag(3)?,
                        round: flag(4)?,
                        warm: flag(5)?,
                        did: Did {
                            reps: r.get(6)?,
                            seconds: r.get(7)?,
                            meters: r.get(8)?,
                            weight: r.get(9)?,
                        },
                    })
                })?
                .collect::<std::result::Result<_, _>>()?;
        }
        Ok(out)
    }

    /// The week a day is in, up to and with that day. None when nothing has been trained
    /// for a while before it.
    pub(super) fn training_week(&self, day: &str) -> Result<Option<TrainingWeek>> {
        let lately: Option<i64> = self.one(
            "SELECT 1 FROM session WHERE deleted = 0 AND day BETWEEN ?1 AND ?2 LIMIT 1",
            [add_days(day, -A_WHILE), day.to_string()],
        )?;
        if lately.is_none() {
            return Ok(None);
        }
        let all = self.all_exercises()?;
        let by_id = all.iter().map(|e| (e.id.as_str(), e)).collect();
        let mut sessions = vec![];
        for s in self.sessions(&monday(&week_of(day)), day)? {
            let (minutes, strength) = s.gives(&by_id);
            sessions.push(WeekSession {
                id: s.id,
                title: s.title,
                day: s.day,
                minutes: minutes.round(),
                strength,
            });
        }
        let mut strong: Vec<&String> = sessions
            .iter()
            .filter(|s| s.strength)
            .map(|s| &s.day)
            .collect();
        strong.dedup();
        Ok(Some(TrainingWeek {
            minutes: sessions.iter().map(|s| s.minutes).sum(),
            minutes_goal: MINUTES,
            strength: strong.len() as i64,
            strength_goal: DAYS,
            sessions,
        }))
    }

    /// The day trained last, for the reminder.
    pub fn last_trained(&self) -> Result<Option<String>> {
        self.one("SELECT max(day) FROM session WHERE deleted = 0", [])
    }

    pub fn training_trends(&self, from: &str, to: &str) -> Result<TrainingTrends> {
        let n = if is_day(from) && is_day(to) {
            days_between(from, to) + 1
        } else {
            0
        };
        if !(1..=MAX_DAYS).contains(&n) {
            return Err(Error::Bad(format!("days {from} {to}")));
        }
        let sessions = self.sessions(from, to)?;
        let all = self.all_exercises()?;
        let by_id: BTreeMap<&str, &Exercise> = all.iter().map(|e| (e.id.as_str(), e)).collect();
        let weekly = n > MAX_SLOTS;
        let slot = |day: &str| {
            if weekly {
                monday(&week_of(day))
            } else {
                day.to_string()
            }
        };
        let mut slots: BTreeMap<String, (f64, f64)> = BTreeMap::new();
        for i in 0..n {
            slots.entry(slot(&add_days(from, i))).or_default();
        }
        for s in &sessions {
            let x = slots.entry(slot(&s.day)).or_default();
            x.0 += s.seconds / 60.0;
            x.1 += 1.0;
        }
        let column = |f: fn(&(f64, f64)) -> f64| {
            slots
                .iter()
                .map(|(day, v)| TrendColumn {
                    day: day.clone(),
                    value: Some(f(v).round()),
                    smooth: None,
                })
                .collect::<Vec<_>>()
        };
        let weeks = (n as f64 / 7.0).max(1.0);
        let work: Vec<&Set> = sessions
            .iter()
            .flat_map(|s| &s.sets)
            .filter(|s| !s.warm)
            .collect();
        let mut muscles: BTreeMap<&str, f64> = BTreeMap::new();
        let mut groups: BTreeMap<&str, f64> = BTreeMap::new();
        for e in work.iter().filter_map(|s| by_id.get(s.exercise.as_str())) {
            for m in &e.main {
                *muscles.entry(m).or_default() += 1.0;
            }
            for m in &e.also {
                *muscles.entry(m).or_default() += ALSO;
            }
            for g in &e.groups {
                *groups.entry(g).or_default() += 1.0;
            }
        }
        let rank = |of: BTreeMap<&str, f64>, name: &dyn Fn(&str) -> String, order: &[&str]| {
            let at = |k: &str| order.iter().position(|o| *o == k).unwrap_or(usize::MAX);
            let mut v: Vec<SetsOf> = of
                .into_iter()
                .map(|(k, sets)| SetsOf {
                    key: k.into(),
                    name: name(k),
                    sets: sets / weeks,
                })
                .collect();
            v.sort_by(|a, b| {
                b.sets
                    .total_cmp(&a.sets)
                    .then(at(&a.key).cmp(&at(&b.key)))
                    .then(a.name.cmp(&b.name))
            });
            v
        };
        Ok(TrainingTrends {
            times: sessions.len() as i64,
            minutes: (sessions.iter().map(|s| s.seconds).sum::<f64>() / 60.0).round(),
            sets: work.len() as i64,
            kg: lifted(work.iter().map(|s| (&s.did, s.count, s.sides))),
            weeks,
            weekly,
            by_minutes: column(|v| v.0),
            by_times: column(|v| v.1),
            muscles: rank(
                muscles,
                &|k| known::muscle(k).unwrap_or(k).into(),
                &MUSCLES.map(|m| m.0),
            ),
            groups: rank(groups, &known::group, &GROUPS.map(|g| g.0)),
            progress: progress(&sessions, &by_id),
        })
    }
}

/// The best set of a time: what it was, what is counted, and whether one's body is the weight.
type Top = (Did, Count, bool);

/// The best set of the first time and of the last, for what was done more than once.
fn progress(sessions: &[Session], by_id: &BTreeMap<&str, &Exercise>) -> Vec<ProgressRow> {
    let mut times: Vec<(&str, Vec<Top>)> = vec![];
    for s in sessions {
        let mut here: Vec<&str> = vec![];
        for x in &s.sets {
            if !here.contains(&x.exercise.as_str()) {
                here.push(&x.exercise);
            }
        }
        for id in here {
            let mine: Vec<&Set> = s
                .sets
                .iter()
                .filter(|x| x.exercise == id && !x.warm)
                .collect();
            let Some(first) = mine.first() else { continue };
            let dids: Vec<Did> = mine.iter().map(|x| x.did).collect();
            let Some(top) = best(first.count, &dids) else {
                continue;
            };
            let top = (top, first.count, first.body);
            match times.iter_mut().find(|t| t.0 == id) {
                Some(t) => t.1.push(top),
                None => times.push((id, vec![top])),
            }
        }
    }
    times.retain(|t| t.1.len() > 1);
    times.sort_by_key(|t| std::cmp::Reverse(t.1.len()));
    times
        .into_iter()
        .filter_map(|(id, tops)| {
            let ((a, count, body), (b, ..)) = (tops[0], tops[tops.len() - 1]);
            let of = |d: &Did| (d.weight.unwrap_or(0.0), d.amount(count).unwrap_or(0.0));
            Some(ProgressRow {
                id: id.into(),
                name: by_id.get(id)?.name.clone(),
                times: tops.len() as i64,
                from: set_text(&a, count, body),
                to: set_text(&b, count, body),
                better: of(&b) > of(&a),
            })
        })
        .collect()
}
