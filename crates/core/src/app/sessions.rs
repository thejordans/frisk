//! What has been trained: the sessions in the log, and an exercise's times. A session is
//! frozen as it was: changing an exercise or a workout later doesn't change what was done.

use serde_json::json;

use super::training::{set_text, sets_text};
use super::view::*;
use super::{App, now, opt, text};
use crate::Id;
use crate::food::week::is_day;
use crate::store::{Error, Fields, Result, new_id};
use crate::training::burn::{self, ACTIVITIES, activity, is_effort};
use crate::training::{Count, Did};

/// Longer than this is a slip of the finger.
const DAY: f64 = 24.0 * 3600.0;

pub(super) struct SetRow {
    pub did: Did,
    pub warm: bool,
}

/// One time an exercise was done.
pub(super) struct TimeOf {
    pub session: Id,
    pub day: String,
    pub variant: Option<String>,
    /// The workout's rows it was, and what was aimed for.
    pub rows: Vec<Id>,
    pub aim: Option<String>,
    pub sets: Vec<SetRow>,
}

/// kg lifted; one's own body isn't counted, only what is on top of it.
pub(super) fn lifted<'a>(sets: impl Iterator<Item = (&'a Did, Count, bool)>) -> Option<f64> {
    let kg: f64 = sets
        .filter(|s| s.1 == Count::Reps)
        .map(|(d, _, sides)| {
            let twice = if sides { 2.0 } else { 1.0 };
            d.weight.unwrap_or(0.0).max(0.0) * d.reps.unwrap_or(0.0) * twice
        })
        .sum();
    (kg > 0.0).then_some(kg)
}

fn number(r: &rusqlite::Row, i: usize) -> rusqlite::Result<Option<f64>> {
    r.get(i)
}

impl App {
    /// The times an exercise was done, the latest first.
    pub(super) fn times_of(&self, exercise: &str) -> Result<Vec<TimeOf>> {
        let mut st = self.store.conn().prepare_cached(
            "SELECT s.id, s.day, x.variant, x.row_id, x.aim, x.reps, x.seconds, x.meters, x.weight, x.warm
             FROM session_set x JOIN session s ON s.id = x.session_id
             WHERE x.exercise_id = ?1 AND x.deleted = 0 AND s.deleted = 0
             ORDER BY s.day DESC, s.started_at DESC, s.id DESC, x.position, x.id",
        )?;
        let mut out: Vec<TimeOf> = vec![];
        let mut rows = st.query([exercise])?;
        while let Some(r) = rows.next()? {
            let session: Id = r.get(0)?;
            let set = SetRow {
                did: Did {
                    reps: number(r, 5)?,
                    seconds: number(r, 6)?,
                    meters: number(r, 7)?,
                    weight: number(r, 8)?,
                },
                warm: r.get::<_, Option<i64>>(9)? == Some(1),
            };
            let variant: Option<String> = r.get(2)?;
            let row: Option<Id> = r.get(3)?;
            let aim: Option<String> = r.get(4)?;
            match out.last_mut() {
                // the same time, unless it was done in two ways
                Some(t) if t.session == session && t.variant == variant && t.aim == aim => {
                    t.rows.extend(row.filter(|x| !t.rows.contains(x)));
                    t.sets.push(set);
                }
                _ => out.push(TimeOf {
                    session,
                    day: r.get(1)?,
                    variant,
                    rows: row.into_iter().collect(),
                    aim,
                    sets: vec![set],
                }),
            }
        }
        Ok(out)
    }

    /// About how many kcal, with the weight one had.
    pub(super) fn burned_by(
        &self,
        day: &str,
        met: f64,
        effort: Option<&str>,
        seconds: f64,
    ) -> Result<Option<f64>> {
        Ok(self
            .weight_on(day)?
            .map(|w| burn::kcal(met, effort, w.kg, seconds))
            .filter(|k| *k > 0.0))
    }

    /// What was trained on a day, for the log.
    pub(super) fn sessions_on(&self, day: &str) -> Result<Vec<SessionRow>> {
        let mut st = self.store.conn().prepare_cached(
            "SELECT s.id, s.title, s.activity, s.seconds, s.meters, s.kcal, s.effort,
               (SELECT count(*) FROM session_set x WHERE x.session_id = s.id AND x.deleted = 0 AND x.exercise_id IS NOT NULL)
             FROM session s WHERE s.day = ?1 AND s.deleted = 0 ORDER BY s.started_at, s.id",
        )?;
        let v = st
            .query_map([day], |r| {
                let kind: Option<String> = r.get(2)?;
                let title: Option<String> = r.get(1)?;
                Ok(SessionRow {
                    id: r.get(0)?,
                    title: title_of(title, kind.as_deref()),
                    activity: kind,
                    minutes: whole(r.get::<_, Option<f64>>(3)?.unwrap_or(0.0)),
                    meters: r.get(4)?,
                    kcal: r.get(5)?,
                    effort: r.get(6)?,
                    sets: r.get(7)?,
                })
            })?
            .collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    pub fn activities(&self) -> Vec<ActivityView> {
        ACTIVITIES
            .iter()
            .map(|a| ActivityView {
                key: a.key.into(),
                name: a.name().into(),
                far: a.far,
            })
            .collect()
    }

    pub fn session(&self, id: &str) -> Result<SessionView> {
        self.must_exist("session", id)?;
        let mut v = self.store.conn().query_row(
            "SELECT s.day, s.title, s.activity, w.id, s.seconds, s.meters, s.effort, s.note, s.kcal
             FROM session s LEFT JOIN workout w ON w.id = s.workout_id AND w.deleted = 0 WHERE s.id = ?1",
            [id],
            |r| {
                let kind: Option<String> = r.get(2)?;
                Ok(SessionView {
                    id: id.into(),
                    day: r.get::<_, Option<String>>(0)?.unwrap_or_default(),
                    title: title_of(r.get(1)?, kind.as_deref()),
                    activity: kind,
                    workout: r.get(3)?,
                    seconds: r.get::<_, Option<f64>>(4)?.unwrap_or(0.0),
                    meters: r.get(5)?,
                    effort: r.get(6)?,
                    note: r.get::<_, Option<String>>(7)?.unwrap_or_default(),
                    kcal: r.get(8)?,
                    kg: None,
                    sets: 0,
                    rows: vec![],
                })
            },
        )?;
        let there: Vec<Id> = self
            .all_exercises()?
            .into_iter()
            .filter(|e| !e.gone)
            .map(|e| e.id)
            .collect();
        let mut st = self.store.conn().prepare_cached(
            "SELECT id, part, grp, nr, exercise_id, title, variant, count, body, sides, reps, seconds, meters, weight, warm
             FROM session_set WHERE session_id = ?1 AND deleted = 0 ORDER BY position, id",
        )?;
        let flag =
            |r: &rusqlite::Row, i| Ok::<_, rusqlite::Error>(r.get::<_, Option<i64>>(i)? == Some(1));
        let mut groups: Vec<(i64, Count, Vec<Did>)> = vec![];
        let mut rows = st.query([id])?;
        while let Some(r) = rows.next()? {
            let grp: i64 = r.get::<_, Option<i64>>(2)?.unwrap_or(0);
            let count = r
                .get::<_, Option<String>>(7)?
                .and_then(|c| Count::of(&c))
                .unwrap_or_default();
            let did = Did {
                reps: number(r, 10)?,
                seconds: number(r, 11)?,
                meters: number(r, 12)?,
                weight: number(r, 13)?,
            };
            let (body, sides) = (flag(r, 8)?, flag(r, 9)?);
            let at = groups.iter().position(|g| g.0 == grp).unwrap_or_else(|| {
                groups.push((grp, count, vec![]));
                groups.len() - 1
            });
            let exercise: Option<Id> = r.get(4)?;
            v.sets += i64::from(exercise.is_some());
            if v.rows.len() <= at {
                v.rows.push(SessionLine {
                    section: r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                    title: r.get::<_, Option<String>>(5)?.unwrap_or_default(),
                    exercise: exercise.filter(|e| there.contains(e)),
                    variant: r.get(6)?,
                    text: String::new(),
                    sets: vec![],
                });
            }
            groups[at].2.push(did);
            v.rows[at].sets.push(SessionSet {
                id: r.get(0)?,
                nr: r.get::<_, Option<i64>>(3)?.unwrap_or(1),
                text: set_text(&did, count, body),
                count: count.key().into(),
                body,
                sides,
                values: SetValues {
                    reps: did.reps,
                    seconds: did.seconds,
                    meters: did.meters,
                    weight: did.weight,
                    warm: flag(r, 14)?,
                },
            });
        }
        for (line, (_, count, dids)) in v.rows.iter_mut().zip(&groups) {
            let body = line.sets.first().is_some_and(|s| s.body);
            // words that were only ticked off say nothing more
            let said = dids.iter().any(|d| d.amount(*count).is_some());
            line.text = if said {
                sets_text(dids, *count, body)
            } else {
                String::new()
            };
        }
        v.kg = lifted(
            v.rows
                .iter()
                .zip(&groups)
                .flat_map(|(l, (_, count, dids))| {
                    let sides = l.sets.first().is_some_and(|s| s.sides);
                    dids.iter().map(move |d| (d, *count, sides))
                }),
        );
        Ok(v)
    }

    /// What can be changed of a session; without an id something new to log.
    pub fn session_draft(&self, id: Option<&str>, day: &str) -> Result<SessionDraft> {
        let Some(id) = id else {
            return Ok(SessionDraft {
                id: None,
                day: day.into(),
                activity: Some(ACTIVITIES[0].key.into()),
                workout: None,
                title: String::new(),
                minutes: 30,
                km: None,
                effort: "ok".into(),
                note: String::new(),
            });
        };
        let v = self.session(id)?;
        Ok(SessionDraft {
            minutes: whole(v.seconds),
            km: v.meters.map(|m| m / 1000.0),
            effort: v.effort.unwrap_or_else(|| "ok".into()),
            // the activity says it by itself
            title: match &v.activity {
                Some(a) if title_of(None, Some(a)) == v.title => String::new(),
                _ => v.title,
            },
            id: Some(v.id),
            day: v.day,
            activity: v.activity,
            workout: v.workout,
            note: v.note,
        })
    }

    /// Logs something done without the app: an activity, or one of my workouts, with the
    /// sets it says. Or changes what was logged.
    pub fn save_session(&mut self, d: &SessionDraft) -> Result<String> {
        if !is_day(&d.day) {
            return Err(Error::Bad(format!("day {}", d.day)));
        }
        let seconds = d.minutes as f64 * 60.0;
        if !(60.0..=DAY).contains(&seconds) {
            return Err(Error::Bad("minutes".into()));
        }
        if d.km.is_some_and(|k| !(0.0..=1000.0).contains(&k)) || !is_effort(&d.effort) {
            return Err(Error::Bad("amount".into()));
        }
        let kind = match &d.activity {
            Some(a) => Some(activity(a).ok_or_else(|| Error::Bad(format!("nothing called {a}")))?),
            None => None,
        };
        if let Some(id) = &d.id {
            self.must_exist("session", id)?;
        }
        let id = d.id.clone().unwrap_or_else(new_id);
        let mut out: Vec<Fields> = vec![];
        let (mut met, mut title) = (kind.map_or(burn::STRENGTH, |a| a.met), text(&d.title));
        if d.id.is_none()
            && let Some(w) = &d.workout
        {
            let v = self.workout(w)?;
            met = self.met_of(w)?;
            title = json!(v.name);
            out.extend(self.sets_as_planned(&id, w)?);
        } else if let Some(w) = d.workout.as_ref().filter(|_| kind.is_none()) {
            met = self.met_of(w)?;
        }
        let mut head = vec![
            ("deleted", json!(0)),
            ("day", json!(d.day)),
            ("activity", json!(kind.map(|a| a.key))),
            ("title", title),
            ("seconds", json!(seconds)),
            (
                "meters",
                opt(d.km.filter(|k| *k > 0.0).map(|k| (k * 1000.0).round())),
            ),
            ("effort", json!(d.effort)),
            ("note", text(&d.note)),
            (
                "kcal",
                opt(self.burned_by(&d.day, met, Some(&d.effort), seconds)?),
            ),
        ];
        if d.id.is_none() {
            head.push(("workout_id", json!(d.workout)));
            head.push(("started_at", json!(now())));
        }
        out.insert(0, ("session", id.clone(), head));
        self.store.write_changed(&out)?;
        Ok(id)
    }

    /// A workout's sets as if all of them had been done as last time, or as it says.
    fn sets_as_planned(&self, session: &str, workout: &str) -> Result<Vec<Fields<'static>>> {
        let run = self.run_of(session.into(), workout, "", 0)?;
        Ok(set_rows(session, &run.steps, &run.parts))
    }

    /// Changes one set that is logged.
    pub fn change_set(&mut self, id: &str, v: &SetValues) -> Result<()> {
        self.must_exist("session_set", id)?;
        check_values(v)?;
        self.store.write_changed(&[(
            "session_set",
            id.to_string(),
            vec![
                ("reps", opt(v.reps)),
                ("seconds", opt(v.seconds)),
                ("meters", opt(v.meters)),
                ("weight", opt(v.weight)),
                ("warm", json!(i64::from(v.warm))),
            ],
        )])
    }

    pub(super) fn delete_session(&mut self, id: &str) -> Result<()> {
        self.must_exist("session", id)?;
        self.store.delete("session", id)
    }

    pub(super) fn delete_set(&mut self, id: &str) -> Result<()> {
        self.must_exist("session_set", id)?;
        self.store.delete("session_set", id)
    }
}

pub(super) fn check_values(v: &SetValues) -> Result<()> {
    let ok = |v: Option<f64>, lo: f64, hi: f64| v.is_none_or(|x| (lo..=hi).contains(&x));
    if ok(v.reps, 0.0, 10_000.0)
        && ok(v.seconds, 0.0, DAY)
        && ok(v.meters, 0.0, 1_000_000.0)
        && ok(v.weight, -500.0, 1000.0)
    {
        Ok(())
    } else {
        Err(Error::Bad("amount".into()))
    }
}

/// In minutes, never none.
fn whole(seconds: f64) -> i64 {
    ((seconds / 60.0).round() as i64).max(1)
}

fn title_of(title: Option<String>, kind: Option<&str>) -> String {
    title
        .filter(|t| !t.is_empty())
        .or_else(|| Some(activity(kind?)?.name().into()))
        .unwrap_or_default()
}

/// The sets done, to store with a session.
pub(super) fn set_rows(
    session: &str,
    steps: &[crate::training::run::Step],
    parts: &[crate::training::run::Part],
) -> Vec<Fields<'static>> {
    let mut out: Vec<Fields<'static>> = vec![];
    for (i, s) in steps.iter().enumerate() {
        let part = &parts[s.part];
        let aims: Vec<_> = s.aim.into_iter().collect();
        out.push((
            "session_set",
            new_id(),
            vec![
                ("deleted", json!(0)),
                ("session_id", json!(session)),
                ("position", json!(i as f64)),
                ("part", text(&part.name)),
                ("grp", json!(s.group)),
                ("nr", json!(s.nr)),
                (
                    "round",
                    json!(i64::from(part.mode != crate::training::Mode::Sets)),
                ),
                ("row_id", json!(s.row)),
                ("exercise_id", json!(s.exercise)),
                ("title", json!(s.title)),
                ("variant", text(s.variant.as_deref().unwrap_or(""))),
                ("count", json!(s.count.key())),
                ("body", json!(i64::from(s.body))),
                ("sides", json!(i64::from(s.sides))),
                ("aim", text(&crate::training::aim::write(&aims))),
                ("reps", opt(s.did.reps)),
                ("seconds", opt(s.did.seconds)),
                ("meters", opt(s.did.meters)),
                ("weight", opt(s.did.weight.filter(|w| *w != 0.0))),
                ("warm", json!(i64::from(s.warm))),
            ],
        ));
    }
    out
}
