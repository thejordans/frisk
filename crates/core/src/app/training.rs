//! Träning: the exercises (Frisk's own and mine) and the workouts made of them. Doing one is
//! in `train`, what has been done in `sessions`, the rules in `crate::training`.

use std::collections::{HashMap, HashSet};

use serde_json::{Value, json};

use super::photos::TRAINING;
use super::view::*;
use super::{App, json as parse, now, opt, text};
use crate::Id;
use crate::food::format::say;
use crate::food::shopping::name_key;
use crate::food::sv;
use crate::store::{Error, Fields, Result, new_id};
use crate::training::aim::{self, Aim, RANGES, RESTS};
use crate::training::known::{self, GROUPS, Known, MUSCLES, PREFIX};
use crate::training::run::ROUND_REST;
use crate::training::{Count, Did, Mode, best};

/// More sets, rounds or hours than this is a slip of the finger.
const MANY: i64 = 100;
const LONG: i64 = 6 * 3600;

/// An exercise, one of Frisk's own or not.
#[derive(Clone, Debug)]
pub(super) struct Exercise {
    pub id: Id,
    pub name: String,
    pub how: Vec<String>,
    pub link: Option<String>,
    /// A first guess at how it is done (`how_usually`), never shown on the exercise itself: Frisk's
    /// for its own, and what was written on others before it belonged to the row.
    pub count: Count,
    pub sides: bool,
    pub aim: Vec<Aim>,
    pub groups: Vec<String>,
    pub main: Vec<String>,
    pub also: Vec<String>,
    pub variants: Vec<String>,
    /// What it can be found by, beside its name.
    words: String,
    /// Made or changed here.
    pub own: bool,
    /// Taken away: still there for what it is used in.
    pub gone: bool,
}

impl From<&Known> for Exercise {
    fn from(k: &Known) -> Exercise {
        let list = |v: &[&str]| v.iter().map(|x| x.to_string()).collect();
        Exercise {
            id: k.id.clone(),
            name: k.name().into(),
            how: k.how().into_iter().map(Into::into).collect(),
            link: None,
            count: k.count,
            sides: k.sides,
            aim: aim::read(&k.aim, k.count).unwrap_or_default(),
            groups: list(&k.groups),
            main: list(&k.main),
            also: list(&k.also),
            variants: vec![],
            words: k.words(),
            own: false,
            gone: false,
        }
    }
}

impl Exercise {
    fn row(&self, last_day: Option<String>, photo: Option<PhotoView>) -> ExerciseRow {
        ExerciseRow {
            id: self.id.clone(),
            name: self.name.clone(),
            detail: self
                .main
                .iter()
                .filter_map(|m| known::muscle(m))
                .collect::<Vec<_>>()
                .join(", "),
            photo,
            last_day,
        }
    }
}

fn lines(text: Option<String>) -> Vec<String> {
    text.unwrap_or_default()
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect()
}

/// Words without doubles, trimmed.
fn tidy(v: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();
    v.iter()
        .map(|x| x.trim().to_string())
        .filter(|x| !x.is_empty() && seen.insert(name_key(x)))
        .collect()
}

fn names(keys: &[String]) -> Vec<KeyName> {
    keys.iter()
        .filter_map(|k| {
            Some(KeyName {
                key: k.clone(),
                name: known::muscle(k)?.into(),
            })
        })
        .collect()
}

/// "60 kg"; "−20 kg" is help from a band or a machine.
pub(super) fn weight_text(kg: f64) -> String {
    let n = super::editor::write_amount(Some(kg.abs()), None);
    let less = if kg < 0.0 { "−" } else { "" };
    format!("{less}{n} kg")
}

/// "60 kg × 8", "12", "45 s".
pub(super) fn set_text(d: &Did, count: Count) -> String {
    let much = d.amount(count).map(|a| aim::amount_text(a, count));
    // how long a distance took
    let took = d
        .seconds
        .filter(|_| count == Count::Distance)
        .map(aim::time_text);
    let much = match (much, took) {
        (Some(m), Some(t)) => Some(format!("{m}, {t}")),
        (a, b) => a.or(b),
    };
    match (d.weight.filter(|w| *w != 0.0), much) {
        (Some(w), Some(m)) => format!("{} × {m}", weight_text(w)),
        (Some(w), None) => weight_text(w),
        (None, m) => m.unwrap_or_else(|| "–".into()),
    }
}

/// Sets in a row, saying a weight once: "60 kg × 8, 8, 7".
pub(super) fn sets_text(sets: &[Did], count: Count) -> String {
    let mut out: Vec<String> = vec![];
    let mut weight = None;
    for d in sets {
        let w = d.weight.filter(|w| *w != 0.0);
        out.push(if !out.is_empty() && w == weight {
            set_text(&Did { weight: None, ..*d }, count)
        } else {
            set_text(d, count)
        });
        weight = w;
    }
    out.join(", ")
}

fn seconds_text(s: i64) -> String {
    aim::time_text(s as f64)
}

/// "3 varv", "så många varv du hinner på 12 min", "10 varv, ett varje minut".
pub(super) fn part_text(mode: Mode, rounds: i64, seconds: i64) -> String {
    let n = |n: i64| match (n, crate::food::format::lang()) {
        (1, crate::food::format::Lang::En) => "1 round".to_string(),
        (n, crate::food::format::Lang::En) => format!("{n} rounds"),
        (n, _) => format!("{n} varv"),
    };
    match mode {
        Mode::Sets => String::new(),
        Mode::Rounds => n(rounds),
        Mode::Amrap => format!(
            "{} {}",
            say("Så många varv du hinner på", "As many rounds as you can in"),
            seconds_text(seconds)
        ),
        Mode::Every => format!(
            "{}, {}",
            n(rounds),
            match seconds {
                60 => say("ett varje minut", "one every minute").to_string(),
                s => format!("{} {}", say("ett var", "one every"), seconds_text(s)),
            }
        ),
    }
}

impl RowDraft {
    /// Not an exercise.
    pub(super) fn words(&self) -> bool {
        self.exercise.is_none() && !self.fresh
    }
}

/// "3 × 8–12 · vila 1:30"; without the rest in rounds.
fn row_text(r: &RowDraft, mode: Mode) -> String {
    let count = Count::of(&r.count).unwrap_or_default();
    let aims = aim::read(&r.aim, count).unwrap_or_default();
    let much = aim::show(&aims, count);
    if r.words() {
        return much;
    }
    let mut out = vec![];
    let many = aims.len() as i64 > 1 && aims.len() as i64 == r.sets;
    out.push(match (mode, &*much) {
        (Mode::Sets, "") => format!("{} {}", r.sets, say("set", "sets")),
        // "12/10/8" says how many already
        (Mode::Sets, m) if many => m.into(),
        (Mode::Sets, m) => format!("{} × {m}", r.sets),
        (_, m) => m.into(),
    });
    if let Some(w) = r.weight.filter(|w| *w != 0.0) {
        out.push(weight_text(w));
    }
    if r.sides {
        out.push(say("per sida", "per side").into());
    }
    if mode == Mode::Sets {
        let rest = r.rest.unwrap_or(r.auto_rest);
        if rest > 0 {
            out.push(format!("{} {}", say("vila", "rest"), seconds_text(rest)));
        }
    }
    out.retain(|x| !x.is_empty());
    out.join(" · ")
}

/// About how many seconds a workout takes.
fn takes(parts: &[BlockDraft]) -> i64 {
    let row = |r: &RowDraft, set: usize| -> i64 {
        let count = Count::of(&r.count).unwrap_or_default();
        let aim = aim::at(&aim::read(&r.aim, count).unwrap_or_default(), set);
        let much = aim.map_or(0.0, |a| a.hi.unwrap_or(a.lo));
        let s = match count {
            _ if r.words() && count == Count::Reps => 60.0,
            Count::Reps => (much * 3.0).clamp(20.0, 120.0),
            Count::Time => much,
            // three metres a second
            Count::Distance => much / 3.0,
        };
        // getting there and into place
        let ready = if r.words() { 0.0 } else { 10.0 };
        ((s + ready) * if r.sides { 2.0 } else { 1.0 }) as i64
    };
    // nothing comes after the last rest
    let last = parts.last().map_or(0, |p| match Mode::of(&p.mode) {
        Some(Mode::Rounds) => p.rest,
        Some(Mode::Amrap | Mode::Every) => 0,
        _ => p.rows.last().map_or(0, |r| r.rest.unwrap_or(r.auto_rest)),
    });
    let all: i64 = parts
        .iter()
        .map(|p| match Mode::of(&p.mode).unwrap_or_default() {
            Mode::Sets => p
                .rows
                .iter()
                .map(|r| {
                    let sets = if r.words() { 1 } else { r.sets };
                    (0..sets)
                        .map(|k| row(r, k as usize) + r.rest.unwrap_or(r.auto_rest))
                        .sum::<i64>()
                })
                .sum(),
            Mode::Rounds => (0..p.rounds)
                .map(|k| p.rows.iter().map(|r| row(r, k as usize)).sum::<i64>() + p.rest)
                .sum(),
            Mode::Amrap => p.seconds,
            Mode::Every => p.rounds * p.seconds,
        })
        .sum();
    all - last
}

/// In minutes one would say: by fives from ten.
fn minutes(seconds: i64) -> i64 {
    match (seconds as f64 / 60.0).round() as i64 {
        m if m < 10 => m.max(1),
        m => (m + 2) / 5 * 5,
    }
}

impl App {
    // ------------------------------------------------------------ exercises

    /// Every exercise there is or has been: Frisk's own under those changed here.
    pub(super) fn all_exercises(&self) -> Result<Vec<Exercise>> {
        let mut st = self.store.conn().prepare_cached(
            "SELECT id, deleted, hidden, name, how, link, count, sides, aim, groups, main, also, variants FROM exercise",
        )?;
        let mut rows: HashMap<Id, Exercise> = HashMap::new();
        for r in st.query_map([], |r| {
            let id: Id = r.get(0)?;
            let (deleted, hidden): (i64, i64) = (r.get(1)?, r.get(2)?);
            let of_frisk = id.starts_with(PREFIX);
            // written here before it belonged to the row; else Frisk's own guess, or none
            let guess = known::get(&id);
            let said = r.get::<_, Option<String>>(6)?.and_then(|c| Count::of(&c));
            let count = said.or(guess.map(|k| k.count)).unwrap_or_default();
            let guess = guess.filter(|_| said.is_none());
            let e = Exercise {
                name: r.get::<_, Option<String>>(3)?.unwrap_or_default(),
                how: lines(r.get(4)?),
                link: r.get(5)?,
                count,
                sides: match guess {
                    Some(k) => k.sides,
                    None => r.get::<_, Option<i64>>(7)? == Some(1),
                },
                aim: r
                    .get::<_, Option<String>>(8)?
                    .or(guess.map(|k| k.aim.clone()))
                    .and_then(|a| aim::read(&a, count))
                    .unwrap_or_default(),
                groups: parse(r.get(9)?).unwrap_or_default(),
                main: parse(r.get(10)?).unwrap_or_default(),
                also: parse(r.get(11)?).unwrap_or_default(),
                variants: parse(r.get(12)?).unwrap_or_default(),
                words: known::get(&id).map(Known::words).unwrap_or_default(),
                own: true,
                gone: hidden == 1 || (deleted == 1 && !of_frisk),
                id,
            };
            // as it was again
            Ok((!(deleted == 1 && of_frisk)).then_some(e))
        })? {
            if let Some(e) = r? {
                rows.insert(e.id.clone(), e);
            }
        }
        let mut out: Vec<Exercise> = known::all()
            .iter()
            .map(|k| match rows.remove(&k.id) {
                // only taken away: the rest is as it was
                Some(e) if e.name.is_empty() => Exercise {
                    gone: e.gone,
                    ..k.into()
                },
                Some(e) => e,
                None => k.into(),
            })
            .collect();
        out.extend(rows.into_values().filter(|e| !e.name.is_empty()));
        out.sort_by(|a, b| sv::cmp(&a.name, &b.name));
        Ok(out)
    }

    pub(super) fn an_exercise(&self, id: &str) -> Result<Exercise> {
        self.all_exercises()?
            .into_iter()
            .find(|e| e.id == id)
            .ok_or_else(|| Error::Bad("no such exercise".into()))
    }

    /// Exercise -> the day it was done last.
    fn last_days(&self) -> Result<HashMap<Id, String>> {
        let mut st = self.store.conn().prepare_cached(
            "SELECT x.exercise_id, max(s.day) FROM session_set x JOIN session s ON s.id = x.session_id
             WHERE x.deleted = 0 AND s.deleted = 0 AND x.exercise_id IS NOT NULL GROUP BY x.exercise_id",
        )?;
        let v = st
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    fn exercise_rows(
        &self,
        all: &[&Exercise],
        days: &HashMap<Id, String>,
    ) -> Result<Vec<ExerciseRow>> {
        all.iter()
            .map(|e| Ok(e.row(days.get(&e.id).cloned(), self.cover(TRAINING, &e.id)?)))
            .collect()
    }

    /// The exercises: mine first, then all by group.
    pub fn exercises(&self) -> Result<ExerciseList> {
        let all = self.all_exercises()?;
        let days = self.last_days()?;
        let used: HashSet<Id> = {
            let mut st = self.store.conn().prepare_cached(
                "SELECT DISTINCT x.exercise_id FROM workout_row x JOIN workout w ON w.id = x.workout_id
                 WHERE x.deleted = 0 AND w.deleted = 0 AND x.exercise_id IS NOT NULL",
            )?;
            st.query_map([], |r| r.get(0))?
                .collect::<std::result::Result<_, _>>()?
        };
        let there: Vec<&Exercise> = all.iter().filter(|e| !e.gone).collect();
        let mine: Vec<&Exercise> = there
            .iter()
            .filter(|e| e.own || used.contains(&e.id) || days.contains_key(&e.id))
            .copied()
            .collect();
        let mut groups = vec![];
        for key in self.group_keys(&all) {
            let of: Vec<&Exercise> = there
                .iter()
                .filter(|e| e.groups.contains(&key))
                .copied()
                .collect();
            if !of.is_empty() {
                groups.push(ExerciseGroup {
                    name: known::group(&key),
                    rows: self.exercise_rows(&of, &days)?,
                    key,
                });
            }
        }
        let loose: Vec<&Exercise> = there
            .iter()
            .filter(|e| e.groups.is_empty())
            .copied()
            .collect();
        if !loose.is_empty() {
            groups.push(ExerciseGroup {
                key: String::new(),
                name: say("Utan grupp", "No group").into(),
                rows: self.exercise_rows(&loose, &days)?,
            });
        }
        Ok(ExerciseList {
            mine: self.exercise_rows(&mine, &days)?,
            groups,
            count: there.len() as i64,
        })
    }

    /// Frisk's groups, and then one's own.
    fn group_keys(&self, all: &[Exercise]) -> Vec<String> {
        let mut own: Vec<String> = all
            .iter()
            .filter(|e| !e.gone)
            .flat_map(|e| &e.groups)
            .filter(|g| !GROUPS.iter().any(|x| x.0 == **g))
            .cloned()
            .collect();
        own.sort_by(|a, b| sv::cmp(a, b));
        own.dedup();
        GROUPS.iter().map(|g| g.0.to_string()).chain(own).collect()
    }

    /// Exercises with all the words typed: in the name (in either language), other names,
    /// the groups or the muscles. `near`: those most like this one first, to swap with.
    pub fn find_exercises(&self, q: &str, near: Option<&str>) -> Result<Vec<ExerciseRow>> {
        let k = name_key(q);
        let words: Vec<&str> = k.split_whitespace().collect();
        let all = self.all_exercises()?;
        let like = near.and_then(|id| all.iter().find(|e| e.id == id));
        let days = self.last_days()?;
        let mut hits: Vec<(i64, &Exercise)> = all
            .iter()
            .filter(|e| !e.gone && like.is_none_or(|l| l.id != e.id))
            .filter_map(|e| {
                let name = name_key(&e.name);
                let muscles = e
                    .main
                    .iter()
                    .chain(&e.also)
                    .filter_map(|m| known::muscle(m));
                let groups = e.groups.iter().map(|g| known::group(g));
                let text = name_key(&format!(
                    "{name} {} {} {}",
                    e.words,
                    groups.collect::<Vec<_>>().join(" "),
                    muscles.collect::<Vec<_>>().join(" ")
                ));
                if !words.iter().all(|w| text.contains(w)) {
                    return None;
                }
                let shared =
                    |a: &[String], b: &[String]| a.iter().filter(|x| b.contains(x)).count() as i64;
                let mut score = like.map_or(0, |l| {
                    shared(&l.groups, &e.groups) * 3 + shared(&l.main, &e.main) * 2
                });
                // what the name begins with goes before what is only in it
                if !k.is_empty() {
                    score += if name.starts_with(&k) {
                        8
                    } else if name.contains(&k) {
                        6
                    } else {
                        0
                    };
                }
                score += i64::from(days.contains_key(&e.id)) + i64::from(e.own);
                Some((score, e))
            })
            .collect();
        hits.sort_by_key(|h| -h.0);
        let hits: Vec<&Exercise> = hits.into_iter().map(|h| h.1).collect();
        self.exercise_rows(&hits, &days)
    }

    /// Workouts and exercises, for the search in Träning.
    pub fn training_search(&self, q: &str) -> Result<TrainingSearch> {
        let k = name_key(q);
        let words: Vec<&str> = k.split_whitespace().collect();
        let mut workouts = vec![];
        for g in self.workouts()? {
            for w in g.rows {
                let text = name_key(&format!("{} {}", w.name, g.name));
                if words.iter().all(|x| text.contains(x))
                    && !workouts.iter().any(|h: &WorkoutRow| h.id == w.id)
                {
                    workouts.push(w);
                }
            }
        }
        Ok(TrainingSearch {
            workouts,
            exercises: self.find_exercises(q, None)?,
        })
    }

    pub fn exercise_choices(&self) -> Result<ExerciseChoices> {
        let mut groups = self.group_keys(&self.all_exercises()?);
        for g in self.workout_groups()? {
            if !groups.contains(&g) {
                groups.push(g);
            }
        }
        Ok(ExerciseChoices {
            groups: groups.iter().map(|g| known::group(g)).collect(),
            muscles: MUSCLES
                .iter()
                .map(|m| KeyName {
                    key: m.0.into(),
                    name: say(m.1, m.2).into(),
                })
                .collect(),
            ranges: RANGES
                .iter()
                .map(|r| aim::show(&aim::read(r, Count::Reps).unwrap_or_default(), Count::Reps))
                .collect(),
        })
    }

    pub fn exercise(&self, id: &str) -> Result<ExerciseView> {
        let e = self.an_exercise(id)?;
        let mut st = self.store.conn().prepare_cached(
            "SELECT DISTINCT w.id, w.name FROM workout_row x JOIN workout w ON w.id = x.workout_id
             WHERE x.exercise_id = ?1 AND x.deleted = 0 AND w.deleted = 0 ORDER BY w.position, w.id",
        )?;
        let workouts = st
            .query_map([id], |r| {
                Ok(LinkView {
                    id: r.get(0)?,
                    title: r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                })
            })?
            .collect::<std::result::Result<_, _>>()?;
        let times = self.times_of(id)?;
        let mut ways: Vec<ExerciseWay> = vec![];
        for t in &times {
            if ways.iter().all(|w| w.count != t.count.key()) {
                ways.push(way(&times, t.count));
            }
        }
        Ok(ExerciseView {
            photos: self
                .photo_rows(TRAINING, id)?
                .into_iter()
                .filter_map(|(_, _, blob, turn, crop)| self.photo_view(blob, Some(turn), crop))
                .collect(),
            groups: e.groups.iter().map(|g| known::group(g)).collect(),
            main: names(&e.main),
            also: names(&e.also),
            workouts,
            times: times
                .into_iter()
                .map(|t| ExerciseTime {
                    text: sets_text(&t.sets.iter().map(|s| s.did).collect::<Vec<_>>(), t.count),
                    session: t.session,
                    day: t.day,
                    variant: t.variant,
                })
                .collect(),
            changed: e.own && id.starts_with(PREFIX),
            known: id.starts_with(PREFIX),
            id: e.id,
            name: e.name,
            how: e.how,
            link: e.link,
            ways,
            variants: e.variants,
        })
    }

    /// The editor for an exercise; without an id for a new one.
    pub fn exercise_draft(&self, id: Option<&str>) -> Result<ExerciseDraft> {
        let Some(id) = id else {
            return Ok(ExerciseDraft {
                id: None,
                name: String::new(),
                how: String::new(),
                link: String::new(),
                groups: vec![],
                main: vec![],
                also: vec![],
                variants: vec![],
                photos: vec![],
            });
        };
        let e = self.an_exercise(id)?;
        Ok(ExerciseDraft {
            photos: self.draft_photos(TRAINING, id)?,
            how: e.how.join("\n"),
            link: e.link.unwrap_or_default(),
            groups: e.groups.iter().map(|g| known::group(g)).collect(),
            id: Some(e.id),
            name: e.name,
            main: e.main,
            also: e.also,
            variants: e.variants,
        })
    }

    pub fn save_exercise(&mut self, d: &ExerciseDraft) -> Result<String> {
        let name = d.name.trim();
        if name.is_empty() {
            return Err(Error::Bad("name".into()));
        }
        let link = d.link.trim();
        // "youtube.com/…" is what one writes; anything else than the web is not opened
        let link = match link {
            "" => Value::Null,
            l if l.starts_with("https://") || l.starts_with("http://") => json!(l),
            l if !l.contains("://") && !l.contains(' ') && l.contains('.') => {
                json!(format!("https://{l}"))
            }
            _ => return Err(Error::Bad("link".into())),
        };
        let muscles = |v: &[String]| -> Vec<String> {
            MUSCLES
                .iter()
                .filter(|m| v.iter().any(|x| x == m.0))
                .map(|m| m.0.into())
                .collect()
        };
        let main = muscles(&d.main);
        let also: Vec<String> = muscles(&d.also)
            .into_iter()
            .filter(|m| !main.contains(m))
            .collect();
        if let Some(id) = &d.id {
            self.an_exercise(id)?;
        }
        let id = d.id.clone().unwrap_or_else(new_id);
        let before = self.draft_photos(TRAINING, &id)?;
        let how = lines(Some(d.how.clone())).join("\n");
        let mut out: Vec<Fields> = vec![(
            "exercise",
            id.clone(),
            vec![
                ("deleted", json!(0)),
                ("hidden", json!(0)),
                ("name", json!(name)),
                ("how", text(&how)),
                ("link", link),
                ("groups", json!(json!(group_keys(&d.groups)).to_string())),
                ("main", json!(json!(main).to_string())),
                ("also", json!(json!(also).to_string())),
                ("variants", json!(json!(tidy(&d.variants)).to_string())),
            ],
        )];
        if d.id.is_none() {
            out[0].2.push(("created_at", json!(now())));
        }
        out.extend(self.photo_changes(TRAINING, &id, &d.photos)?);
        self.store.write_changed(&out)?;
        self.drop_unused_photos(&before)?;
        Ok(id)
    }

    /// Takes an exercise away. What it is used in keeps its name.
    pub(super) fn delete_exercise(&mut self, id: &str) -> Result<()> {
        if self.an_exercise(id)?.gone {
            return Err(Error::Bad("no such exercise".into()));
        }
        if id.starts_with(PREFIX) {
            self.store.write_changed(&[(
                "exercise",
                id.to_string(),
                vec![("deleted", json!(0)), ("hidden", json!(1))],
            )])
        } else {
            self.store.delete("exercise", id)
        }
    }

    /// One of Frisk's own as it was before it was changed.
    pub(super) fn reset_exercise(&mut self, id: &str) -> Result<()> {
        if known::get(id).is_none() {
            return Err(Error::Bad("no such exercise".into()));
        }
        self.store.delete("exercise", id)
    }

    // ------------------------------------------------------------ how long to rest

    pub(super) fn rests(&self) -> Result<[i64; 5]> {
        let own: Option<Vec<i64>> = parse(self.one(
            "SELECT rests FROM profile WHERE id = 'profile' AND deleted = 0",
            [],
        )?);
        Ok(own.and_then(|v| v.try_into().ok()).unwrap_or(RESTS))
    }

    /// How long to rest, by how many reps.
    pub fn rest_table(&self) -> Result<Vec<RestView>> {
        Ok(self
            .rests()?
            .iter()
            .zip(RANGES)
            .map(|(s, r)| RestView {
                range: aim::show(&aim::read(r, Count::Reps).unwrap_or_default(), Count::Reps),
                seconds: *s,
            })
            .collect())
    }

    pub fn set_rests(&mut self, seconds: &[i64]) -> Result<()> {
        if seconds.len() != RESTS.len() || seconds.iter().any(|s| !(0..=3600).contains(s)) {
            return Err(Error::Bad("rest".into()));
        }
        self.store.write_changed(&[(
            "profile",
            "profile".to_string(),
            vec![
                ("deleted", json!(0)),
                ("rests", json!(json!(seconds).to_string())),
            ],
        )])
    }

    // ------------------------------------------------------------ workouts

    fn workout_groups(&self) -> Result<Vec<String>> {
        let mut st = self
            .store
            .conn()
            .prepare_cached("SELECT groups FROM workout WHERE deleted = 0 ORDER BY position, id")?;
        let all: Vec<Option<String>> = st
            .query_map([], |r| r.get(0))?
            .collect::<std::result::Result<_, _>>()?;
        let mut out: Vec<String> = vec![];
        for g in all
            .into_iter()
            .flat_map(|g| parse::<Vec<String>>(g).unwrap_or_default())
        {
            if !out.contains(&g) {
                out.push(g);
            }
        }
        Ok(out)
    }

    /// When a workout was done last, and how many times.
    fn done(&self, workout: &str) -> Result<(Option<String>, i64)> {
        Ok(self.store.conn().query_row(
            "SELECT max(day), count(*) FROM session WHERE workout_id = ?1 AND deleted = 0",
            [workout],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?)
    }

    /// My workouts, in groups when they have any.
    pub fn workouts(&self) -> Result<Vec<WorkoutGroup>> {
        let all: Vec<(Id, Option<String>, Option<String>)> = {
            let mut st = self.store.conn().prepare_cached(
                "SELECT id, name, groups FROM workout WHERE deleted = 0 ORDER BY position, id",
            )?;
            st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                .collect::<std::result::Result<_, _>>()?
        };
        let exercises = self.all_exercises()?;
        let mut rows = vec![];
        for (id, name, groups) in all {
            let parts = self.parts_of(&id, &exercises)?;
            rows.push((
                parse::<Vec<String>>(groups).unwrap_or_default(),
                WorkoutRow {
                    name: name.unwrap_or_default(),
                    minutes: minutes(takes(&parts)),
                    exercises: count_exercises(&parts),
                    last_day: self.done(&id)?.0,
                    photo: self.cover(TRAINING, &id)?,
                    id,
                },
            ));
        }
        let mut keys: Vec<String> = GROUPS.iter().map(|g| g.0.to_string()).collect();
        keys.extend(
            self.workout_groups()?
                .into_iter()
                .filter(|g| known::group_key(g) == *g && !GROUPS.iter().any(|x| x.0 == *g)),
        );
        let mut out: Vec<WorkoutGroup> = keys
            .iter()
            .map(|k| WorkoutGroup {
                name: known::group(k),
                rows: rows
                    .iter()
                    .filter(|(g, _)| g.contains(k))
                    .map(|r| r.1.clone())
                    .collect(),
            })
            .filter(|g| !g.rows.is_empty())
            .collect();
        let loose: Vec<WorkoutRow> = rows
            .into_iter()
            .filter(|(g, _)| g.is_empty())
            .map(|r| r.1)
            .collect();
        if !loose.is_empty() {
            out.push(WorkoutGroup {
                name: if out.is_empty() {
                    String::new()
                } else {
                    say("Övriga", "Others").into()
                },
                rows: loose,
            });
        }
        Ok(out)
    }

    /// A workout's parts and rows, as the editor has them.
    pub(super) fn parts_of(&self, id: &str, exercises: &[Exercise]) -> Result<Vec<BlockDraft>> {
        let rests = self.rests()?;
        let mut st = self.store.conn().prepare_cached(
            "SELECT id, name, mode, rounds, seconds, rest, flow FROM workout_part WHERE workout_id = ?1 AND deleted = 0 ORDER BY position, id",
        )?;
        let mut parts: Vec<BlockDraft> = st
            .query_map([id], |r| {
                let mode: Option<String> = r.get(2)?;
                Ok(BlockDraft {
                    id: r.get(0)?,
                    name: r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                    mode: mode
                        .and_then(|m| Mode::of(&m))
                        .unwrap_or_default()
                        .key()
                        .into(),
                    rounds: r.get::<_, Option<i64>>(3)?.unwrap_or(1),
                    seconds: r.get::<_, Option<i64>>(4)?.unwrap_or(0),
                    rest: r.get::<_, Option<i64>>(5)?.unwrap_or(ROUND_REST),
                    flow: r.get::<_, Option<i64>>(6)? == Some(1),
                    rows: vec![],
                })
            })?
            .collect::<std::result::Result<_, _>>()?;
        let mut st = self.store.conn().prepare_cached(
            "SELECT id, part_id, exercise_id, text, sets, aim, rest, note, variant, sides, weight, count FROM workout_row WHERE workout_id = ?1 AND deleted = 0 ORDER BY position, id",
        )?;
        let rows: Vec<(Option<String>, RowDraft)> = st
            .query_map([id], |r| {
                Ok((
                    r.get(1)?,
                    RowDraft {
                        id: r.get(0)?,
                        exercise: r.get(2)?,
                        fresh: false,
                        title: r.get::<_, Option<String>>(3)?.unwrap_or_default(),
                        sets: r.get::<_, Option<i64>>(4)?.unwrap_or(1),
                        aim: r.get::<_, Option<String>>(5)?.unwrap_or_default(),
                        rest: r.get(6)?,
                        note: r.get::<_, Option<String>>(7)?.unwrap_or_default(),
                        variant: r.get(8)?,
                        sides: r.get::<_, Option<i64>>(9)? == Some(1),
                        weight: r.get(10)?,
                        count: r.get::<_, Option<String>>(11)?.unwrap_or_default(),
                        variants: vec![],
                        auto_rest: 0,
                        detail: String::new(),
                    },
                ))
            })?
            .collect::<std::result::Result<_, _>>()?;
        for (part, r) in rows {
            let Some(p) = parts.iter_mut().find(|p| p.id == part) else {
                continue;
            };
            let e = exercises
                .iter()
                .find(|e| r.exercise.as_ref() == Some(&e.id));
            let mode = Mode::of(&p.mode).unwrap_or_default();
            p.rows.push(filled(r, e, mode, &rests));
        }
        Ok(parts)
    }

    pub fn workout(&self, id: &str) -> Result<WorkoutView> {
        self.must_exist("workout", id)?;
        let (name, note, groups): (Option<String>, Option<String>, Option<String>) =
            self.store.conn().query_row(
                "SELECT name, note, groups FROM workout WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )?;
        let exercises = self.all_exercises()?;
        let parts = self.parts_of(id, &exercises)?;
        let (last_day, times) = self.done(id)?;
        let mut shown = vec![];
        for p in &parts {
            let mut rows = vec![];
            for r in &p.rows {
                let there = r
                    .exercise
                    .as_ref()
                    .filter(|x| exercises.iter().any(|e| e.id == **x && !e.gone));
                rows.push(WorkoutLine {
                    title: row_title(r),
                    detail: r.detail.clone(),
                    note: r.note.clone(),
                    photo: match there {
                        Some(x) => self.cover(TRAINING, x)?,
                        None => None,
                    },
                    exercise: there.cloned(),
                });
            }
            shown.push(WorkoutPart {
                name: p.name.clone(),
                text: part_text(Mode::of(&p.mode).unwrap_or_default(), p.rounds, p.seconds),
                rows,
            });
        }
        Ok(WorkoutView {
            id: id.into(),
            name: name.unwrap_or_default(),
            note: note.unwrap_or_default(),
            photos: self
                .photo_rows(TRAINING, id)?
                .into_iter()
                .filter_map(|(_, _, blob, turn, crop)| self.photo_view(blob, Some(turn), crop))
                .collect(),
            groups: parse::<Vec<String>>(groups)
                .unwrap_or_default()
                .iter()
                .map(|g| known::group(g))
                .collect(),
            minutes: minutes(takes(&parts)),
            exercises: count_exercises(&parts),
            last_day,
            times,
            parts: shown,
        })
    }

    pub fn workout_draft(&self, id: Option<&str>) -> Result<WorkoutDraft> {
        let Some(id) = id else {
            return Ok(WorkoutDraft {
                id: None,
                name: String::new(),
                note: String::new(),
                groups: vec![],
                photos: vec![],
                parts: vec![new_part()],
            });
        };
        let v = self.workout(id)?;
        Ok(WorkoutDraft {
            photos: self.draft_photos(TRAINING, id)?,
            parts: self.parts_of(id, &self.all_exercises()?)?,
            id: Some(v.id),
            name: v.name,
            note: v.note,
            groups: v.groups,
        })
    }

    /// How an exercise is done, to begin with: as last time, else as in a workout it is in, else
    /// a first guess. `count`: only when it was counted so.
    fn how_usually(&self, e: &Exercise, count: Option<Count>) -> Result<Usually> {
        let times = self.times_of(&e.id)?;
        if let Some(t) = times.iter().find(|t| count.is_none_or(|c| c == t.count)) {
            // the sets of one time are apart when they aimed for different things
            let mut aims = vec![];
            for x in times
                .iter()
                .filter(|x| (&x.session, x.count, &x.variant) == (&t.session, t.count, &t.variant))
            {
                let a = x.aim.as_deref().and_then(|a| aim::read(a, t.count));
                let sets = x.sets.iter().filter(|s| !s.warm).count();
                aims.extend(std::iter::repeat_n(a.and_then(|a| aim::at(&a, 0)), sets));
            }
            let sets = aims.len() as i64;
            let mut aims: Vec<Aim> = aims.into_iter().flatten().collect();
            if aims.iter().all(|a| Some(a) == aims.first()) {
                aims.truncate(1);
            }
            return Ok(Usually {
                count: t.count,
                aim: aims,
                sides: t.sides,
                variant: t.variant.clone().filter(|v| e.variants.contains(v)),
                sets: (sets > 0).then_some(sets),
            });
        }
        let mut st = self.store.conn().prepare_cached(
            "SELECT x.count, x.aim, x.sides, x.variant FROM workout_row x
             JOIN workout w ON w.id = x.workout_id JOIN workout_part p ON p.id = x.part_id
             WHERE x.exercise_id = ?1 AND x.deleted = 0 AND w.deleted = 0 AND p.deleted = 0
             ORDER BY w.position DESC, w.id DESC",
        )?;
        let mut rows = st.query([&e.id])?;
        while let Some(r) = rows.next()? {
            let c: Option<String> = r.get(0)?;
            let c = c.and_then(|c| Count::of(&c)).unwrap_or(e.count);
            if count.is_none_or(|x| x == c) {
                let a: Option<String> = r.get(1)?;
                return Ok(Usually {
                    count: c,
                    aim: a.and_then(|a| aim::read(&a, c)).unwrap_or_default(),
                    sides: r.get::<_, Option<i64>>(2)? == Some(1),
                    variant: r
                        .get::<_, Option<String>>(3)?
                        .filter(|v| e.variants.contains(v)),
                    sets: None,
                });
            }
        }
        let c = count.unwrap_or(e.count);
        let guess = if c == e.count && !e.aim.is_empty() {
            e.aim.clone()
        } else {
            let a = match c {
                Count::Reps => "8-12",
                Count::Time => "30-60",
                Count::Distance => "",
            };
            aim::read(a, c).unwrap_or_default()
        };
        Ok(Usually {
            count: c,
            aim: guess,
            sides: e.sides,
            variant: None,
            sets: None,
        })
    }

    /// A row for an exercise, as one would begin: as last time, or with as many sets as the row
    /// before it had.
    pub fn new_row(&self, exercise: &str, sets: i64, mode: &str) -> Result<RowDraft> {
        let e = self.an_exercise(exercise)?;
        let u = self.how_usually(&e, None)?;
        self.check_row(
            &RowDraft {
                id: None,
                exercise: Some(e.id.clone()),
                fresh: false,
                title: String::new(),
                sets: match u.sets {
                    Some(n) => n,
                    None if u.count == Count::Distance => 1,
                    None => sets,
                },
                aim: aim::show(&u.aim, u.count),
                rest: None,
                note: String::new(),
                variant: u.variant,
                sides: u.sides,
                weight: None,
                count: u.count.key().into(),
                variants: vec![],
                auto_rest: 0,
                detail: String::new(),
            },
            mode,
        )
    }

    /// The first row for an exercise that isn't there yet.
    pub fn fresh_row(&self, name: &str, sets: i64, mode: &str) -> Result<RowDraft> {
        let r = RowDraft {
            id: None,
            exercise: None,
            fresh: true,
            title: name.trim().into(),
            sets,
            aim: String::new(),
            rest: None,
            note: String::new(),
            variant: None,
            sides: false,
            weight: None,
            count: String::new(),
            variants: vec![],
            auto_rest: 0,
            detail: String::new(),
        };
        self.count_row(&r, Count::Reps.key(), mode)
    }

    /// The exercise a row is for; none for words.
    fn exercise_of(&self, r: &RowDraft) -> Result<Option<Exercise>> {
        match &r.exercise {
            Some(id) => self.an_exercise(id).map(Some),
            None if r.fresh && r.title.trim().is_empty() => Err(Error::Bad("name".into())),
            None => Ok(r.fresh.then(|| Exercise {
                id: String::new(),
                name: r.title.trim().into(),
                how: vec![],
                link: None,
                count: Count::Reps,
                sides: false,
                aim: vec![],
                groups: vec![],
                main: vec![],
                also: vec![],
                variants: vec![],
                words: String::new(),
                own: true,
                gone: false,
            })),
        }
    }

    /// A row whose exercise is there: one with only a name is made, unless there is one called
    /// the same by now. `made`: those made for the rows before it.
    pub(super) fn settled(
        &self,
        r: &RowDraft,
        made: &mut Vec<(Id, String)>,
        out: &mut Vec<Fields<'static>>,
    ) -> Result<RowDraft> {
        if !r.fresh || r.exercise.is_some() {
            return Ok(r.clone());
        }
        let name = r.title.trim();
        if name.is_empty() {
            return Err(Error::Bad("name".into()));
        }
        let key = name_key(name);
        let there = self
            .all_exercises()?
            .into_iter()
            .find(|e| !e.gone && name_key(&e.name) == key)
            .map(|e| e.id);
        let there = there.or_else(|| made.iter().find(|m| m.1 == key).map(|m| m.0.clone()));
        let id = there.unwrap_or_else(|| {
            let id = new_id();
            out.push((
                "exercise",
                id.clone(),
                vec![
                    ("deleted", json!(0)),
                    ("name", json!(name)),
                    ("created_at", json!(now())),
                ],
            ));
            made.push((id.clone(), key));
            id
        });
        Ok(RowDraft {
            exercise: Some(id),
            fresh: false,
            ..r.clone()
        })
    }

    /// The row counted in another way, with what one then usually aims for.
    pub fn count_row(&self, r: &RowDraft, count: &str, mode: &str) -> Result<RowDraft> {
        let count = Count::of(count).ok_or_else(|| Error::Bad("count".into()))?;
        let e = self
            .exercise_of(r)?
            .ok_or_else(|| Error::Bad("count".into()))?;
        let u = self.how_usually(&e, Some(count))?;
        self.check_row(
            &RowDraft {
                count: count.key().into(),
                aim: aim::show(&u.aim, count),
                ..r.clone()
            },
            mode,
        )
    }

    /// A row as it is after a change: read, or refused, and worded.
    pub fn check_row(&self, r: &RowDraft, mode: &str) -> Result<RowDraft> {
        let mode = Mode::of(mode).ok_or_else(|| Error::Bad("mode".into()))?;
        let e = self.exercise_of(r)?;
        let count = e
            .as_ref()
            .map_or(Count::Time, |e| Count::of(&r.count).unwrap_or(e.count));
        let aims = aim::read(&r.aim, count).ok_or_else(|| Error::Bad("aim".into()))?;
        if e.is_none() && r.title.trim().is_empty() {
            return Err(Error::Bad("name".into()));
        }
        if r.rest.is_some_and(|s| !(0..=3600).contains(&s))
            || r.weight.is_some_and(|w| !(-500.0..=1000.0).contains(&w))
        {
            return Err(Error::Bad("amount".into()));
        }
        Ok(filled(
            RowDraft {
                aim: aim::write(&aims),
                sets: r.sets.clamp(1, MANY),
                ..r.clone()
            },
            e.as_ref(),
            mode,
            &self.rests()?,
        ))
    }

    pub fn save_workout(&mut self, d: &WorkoutDraft) -> Result<String> {
        let name = d.name.trim();
        if name.is_empty() {
            return Err(Error::Bad("name".into()));
        }
        if let Some(id) = &d.id {
            self.must_exist("workout", id)?;
        }
        let id = d.id.clone().unwrap_or_else(new_id);
        let before = self.draft_photos(TRAINING, &id)?;
        let mut head = vec![
            ("deleted", json!(0)),
            ("name", json!(name)),
            ("note", text(&d.note)),
            ("groups", json!(json!(group_keys(&d.groups)).to_string())),
        ];
        if d.id.is_none() {
            head.push(("position", json!(self.next_position("workout", "1", [])?)));
            head.push(("created_at", json!(now())));
        }
        let mut out: Vec<Fields> = vec![("workout", id.clone(), head)];
        out.extend(self.part_changes(&id, &d.parts)?);
        out.extend(self.photo_changes(TRAINING, &id, &d.photos)?);
        self.store.write_changed(&out)?;
        self.drop_unused_photos(&before)?;
        Ok(id)
    }

    /// What to write for a workout to have these parts. Those without anything in them are
    /// left out.
    pub(super) fn part_changes(
        &self,
        workout: &str,
        parts: &[BlockDraft],
    ) -> Result<Vec<Fields<'static>>> {
        let mut out: Vec<Fields<'static>> = vec![];
        let (mut kept, mut made) = (HashSet::new(), vec![]);
        for (i, p) in parts.iter().filter(|p| !p.rows.is_empty()).enumerate() {
            let mode = Mode::of(&p.mode).ok_or_else(|| Error::Bad("mode".into()))?;
            let clock = matches!(mode, Mode::Amrap | Mode::Every);
            if !(1..=MANY).contains(&p.rounds)
                || !(0..=3600).contains(&p.rest)
                || (clock && !(1..=LONG).contains(&p.seconds))
            {
                return Err(Error::Bad("rounds".into()));
            }
            let part = p.id.clone().unwrap_or_else(new_id);
            kept.insert(part.clone());
            out.push((
                "workout_part",
                part.clone(),
                vec![
                    ("deleted", json!(0)),
                    ("workout_id", json!(workout)),
                    ("position", json!(i as f64)),
                    ("name", text(&p.name)),
                    ("mode", json!(mode.key())),
                    ("rounds", json!(p.rounds)),
                    ("seconds", json!(p.seconds)),
                    ("rest", json!(p.rest)),
                    ("flow", json!(i64::from(p.flow))),
                ],
            ));
            for (j, r) in p.rows.iter().enumerate() {
                // checked while it only has a name: it isn't there until all of it is written
                let checked = self.check_row(r, mode.key())?;
                let r = self.settled(&checked, &mut made, &mut out)?;
                let count = Count::of(&r.count).unwrap_or_default();
                let aims = aim::read(&r.aim, count).unwrap_or_default();
                let row = r.id.clone().unwrap_or_else(new_id);
                kept.insert(row.clone());
                out.push((
                    "workout_row",
                    row,
                    vec![
                        ("deleted", json!(0)),
                        ("workout_id", json!(workout)),
                        ("part_id", json!(part)),
                        ("position", json!(j as f64)),
                        ("exercise_id", json!(r.exercise)),
                        (
                            "text",
                            if r.exercise.is_some() {
                                Value::Null
                            } else {
                                text(&r.title)
                            },
                        ),
                        ("sets", json!(r.sets)),
                        ("aim", text(&aim::write(&aims))),
                        ("rest", json!(r.rest)),
                        ("note", text(&r.note)),
                        ("variant", text(r.variant.as_deref().unwrap_or(""))),
                        ("sides", json!(i64::from(r.sides))),
                        ("weight", opt(r.weight.filter(|w| *w != 0.0))),
                        ("count", json!(r.exercise.as_ref().map(|_| count.key()))),
                    ],
                ));
            }
        }
        for table in ["workout_part", "workout_row"] {
            let mut st = self.store.conn().prepare(&format!(
                "SELECT id FROM {table} WHERE workout_id = ?1 AND deleted = 0"
            ))?;
            for r in st.query_map([workout], |r| r.get::<_, String>(0))? {
                let r = r?;
                if !kept.contains(&r) {
                    out.push((table, r, vec![("deleted", json!(1))]));
                }
            }
        }
        Ok(out)
    }

    /// The workouts in this order, from the first.
    pub fn order_workouts(&mut self, ids: &[String]) -> Result<()> {
        let rows: Vec<Fields> = ids
            .iter()
            .enumerate()
            .map(|(i, id)| ("workout", id.clone(), vec![("position", json!(i as f64))]))
            .collect();
        for r in &rows {
            self.must_exist("workout", &r.1)?;
        }
        self.store.write_changed(&rows)
    }

    /// Another one just like it, to change.
    pub fn copy_workout(&mut self, id: &str) -> Result<String> {
        let d = self.workout_draft(Some(id))?;
        let photos = d
            .photos
            .into_iter()
            .map(|p| DraftPhoto { id: None, ..p })
            .collect();
        let parts = d
            .parts
            .into_iter()
            .map(|p| BlockDraft {
                id: None,
                rows: p
                    .rows
                    .into_iter()
                    .map(|r| RowDraft { id: None, ..r })
                    .collect(),
                ..p
            })
            .collect();
        self.save_workout(&WorkoutDraft {
            id: None,
            name: format!("{} ({})", d.name, say("kopia", "copy")),
            photos,
            parts,
            ..d
        })
    }

    pub(super) fn delete_workout(&mut self, id: &str) -> Result<()> {
        self.must_exist("workout", id)?;
        self.store.delete("workout", id)
    }
}

/// How an exercise is done to begin with.
struct Usually {
    count: Count,
    aim: Vec<Aim>,
    sides: bool,
    variant: Option<String>,
    sets: Option<i64>,
}

/// How it has gone, counted in one way.
fn way(times: &[super::sessions::TimeOf], count: Count) -> ExerciseWay {
    let mine: Vec<_> = times.iter().filter(|t| t.count == count).collect();
    let all: Vec<(&String, Did)> = mine
        .iter()
        .flat_map(|t| t.sets.iter().filter(|s| !s.warm).map(|s| (&t.day, s.did)))
        .collect();
    let top = best(count, &all.iter().map(|a| a.1).collect::<Vec<_>>());
    let (curve_of, curve) = curve(&mine, count);
    ExerciseWay {
        count: count.key().into(),
        best: top.map_or(String::new(), |b| set_text(&b, count)),
        // the first time it was done so well
        best_day: top.and_then(|b| {
            all.iter()
                .filter(|a| a.1.weight == b.weight && a.1.amount(count) == b.amount(count))
                .map(|a| a.0.clone())
                .min()
        }),
        curve,
        curve_of: curve_of.into(),
    }
}

/// The best of each time, and what it is of: the weight when that is how it mostly is done,
/// else how many, how long or how far.
fn curve(times: &[&super::sessions::TimeOf], count: Count) -> (&'static str, Vec<CurvePoint>) {
    let tops: Vec<(&String, Did)> = times
        .iter()
        .rev()
        .filter_map(|t| {
            let sets: Vec<Did> = t.sets.iter().filter(|s| !s.warm).map(|s| s.did).collect();
            Some((&t.day, best(count, &sets)?))
        })
        .collect();
    let heavy = |d: &Did| d.weight.filter(|w| *w != 0.0);
    let weight = tops.iter().filter(|t| heavy(&t.1).is_some()).count() * 2 > tops.len();
    let of = match count {
        _ if weight => "weight",
        Count::Reps => "reps",
        c => c.key(),
    };
    let points = tops
        .into_iter()
        .filter_map(|(day, d)| {
            Some(CurvePoint {
                day: day.clone(),
                value: if weight {
                    heavy(&d)?
                } else {
                    d.amount(count).filter(|_| heavy(&d).is_none())?
                },
            })
        })
        .collect();
    (of, points)
}

/// How a part is done, in words; nothing when set by set.
pub fn part_words(p: &BlockDraft) -> String {
    part_text(Mode::of(&p.mode).unwrap_or_default(), p.rounds, p.seconds)
}

/// An empty part, done set by set.
pub fn new_part() -> BlockDraft {
    BlockDraft {
        id: None,
        name: String::new(),
        mode: Mode::Sets.key().into(),
        rounds: 3,
        seconds: 600,
        rest: ROUND_REST,
        flow: false,
        rows: vec![],
    }
}

fn group_keys(names: &[String]) -> Vec<String> {
    tidy(
        &names
            .iter()
            .map(|g| known::group_key(g))
            .collect::<Vec<_>>(),
    )
}

fn count_exercises(parts: &[BlockDraft]) -> i64 {
    let ids: HashSet<&String> = parts
        .iter()
        .flat_map(|p| &p.rows)
        .filter_map(|r| r.exercise.as_ref())
        .collect();
    ids.len() as i64
}

/// "Pull-up, ringar".
pub(super) fn row_title(r: &RowDraft) -> String {
    match &r.variant {
        Some(v) => format!("{}, {}", r.title, v.to_lowercase()),
        None => r.title.clone(),
    }
}

/// A row whose exercise isn't here yet, worded.
pub(super) fn worded(r: &RowDraft, mode: &str, rests: &[i64; 5]) -> RowDraft {
    let count = Count::of(&r.count).unwrap_or_default();
    let aims = aim::read(&r.aim, count).unwrap_or_default();
    let mut out = RowDraft {
        auto_rest: if !r.words() {
            aim::rest_after(count, aim::at(&aims, 0), rests)
        } else {
            0
        },
        ..r.clone()
    };
    out.detail = row_text(&out, Mode::of(mode).unwrap_or_default());
    out
}

/// About how many minutes it takes.
pub(super) fn minutes_of(parts: &[BlockDraft]) -> i64 {
    minutes(takes(parts))
}

/// A stored row with what its exercise says, worded.
fn filled(r: RowDraft, e: Option<&Exercise>, mode: Mode, rests: &[i64; 5]) -> RowDraft {
    // words are to be ticked off, or done for a time
    let count = match (e, r.aim.is_empty()) {
        (Some(e), _) => Count::of(&r.count).unwrap_or(e.count),
        // an exercise that isn't here
        (None, _) if !r.words() => Count::of(&r.count).unwrap_or(Count::Time),
        (None, true) => Count::Reps,
        (None, false) => Count::Time,
    };
    let aims = aim::read(&r.aim, count).unwrap_or_default();
    let mut out = RowDraft {
        title: e.map_or_else(|| r.title.trim().to_string(), |e| e.name.clone()),
        aim: aim::show(&aims, count),
        count: count.key().into(),
        variants: e.map_or(vec![], |e| e.variants.clone()),
        auto_rest: if !r.words() {
            aim::rest_after(count, aim::at(&aims, 0), rests)
        } else {
            0
        },
        variant: r.variant.filter(|v| !v.trim().is_empty()),
        ..r
    };
    out.detail = row_text(&out, mode);
    out
}
