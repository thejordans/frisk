//! One workout in a file, to give to someone else with Frisk: like a recipe (`share`), with
//! the exercises they may lack. Their own come first: one they have is used as it is.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::json;

use super::photos::{TRAINING, is_hash};
use super::share::{Package, Shot, is_id, not_ours, pack};
use super::training::{Exercise, new_part, part_text, row_title};
use super::view::*;
use super::{App, now, text};
use crate::Id;
use crate::food::shopping::name_key;
use crate::store::{Fields, Result, new_id};
use crate::training::known::{self, MUSCLES, PREFIX};
use crate::training::{Count, Mode, aim};

const FILE: &str = "workout.json";
const FORMAT: &str = "frisk-workout";
/// Raised when an older Frisk could no longer read the file rightly.
/// 2: how an exercise is counted is said by the row, and no longer by the exercise.
const VERSION: u32 = 2;
/// No workout is near this.
const MANY: usize = 500;

#[derive(Serialize, Deserialize)]
struct Shared {
    format: String,
    version: u32,
    workout: Workout,
    #[serde(default)]
    exercises: Vec<Sent>,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Workout {
    id: Id,
    name: String,
    note: String,
    groups: Vec<String>,
    photos: Vec<Shot>,
    parts: Vec<Part>,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Part {
    name: String,
    mode: String,
    rounds: i64,
    seconds: i64,
    rest: i64,
    flow: bool,
    rows: Vec<Row>,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Row {
    exercise: Option<Id>,
    text: String,
    /// Empty in version 1: as its exercise says.
    count: String,
    sets: i64,
    aim: String,
    rest: Option<i64>,
    note: String,
    variant: Option<String>,
    sides: bool,
    weight: Option<f64>,
}

/// An exercise that isn't one of Frisk's as they are.
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Sent {
    id: Id,
    name: String,
    how: Vec<String>,
    link: Option<String>,
    /// Only in version 1.
    count: String,
    groups: Vec<String>,
    main: Vec<String>,
    also: Vec<String>,
    variants: Vec<String>,
    photos: Vec<Shot>,
}

struct Opened {
    workout: Workout,
    exercises: HashMap<Id, Sent>,
    photos: HashMap<String, Vec<u8>>,
}

fn read(file: &Path) -> Result<Option<Opened>> {
    let mut z = Package::open(file)?;
    if !z.has(FILE) {
        return Ok(None);
    }
    let raw = z.text(FILE, FORMAT, VERSION)?;
    let s: Shared = serde_json::from_value(raw).map_err(|_| not_ours("no workout"))?;
    let rows: usize = s.workout.parts.iter().map(|p| p.rows.len() + 1).sum();
    if rows + s.exercises.len() > MANY || s.workout.name.trim().is_empty() {
        return Err(not_ours("no workout"));
    }
    let mut out = Opened {
        exercises: s
            .exercises
            .into_iter()
            .filter(|e| {
                let id = e.id.strip_prefix(PREFIX).unwrap_or(&e.id);
                is_id(id) && !name_key(&e.name).is_empty()
            })
            .map(|e| (e.id.clone(), e))
            .collect(),
        workout: s.workout,
        photos: HashMap::new(),
    };
    let shots = out
        .exercises
        .values_mut()
        .map(|e| &mut e.photos)
        .chain([&mut out.workout.photos]);
    for list in shots {
        for p in list.iter() {
            if !out.photos.contains_key(&p.blob)
                && let Some(bytes) = z.photo(&p.blob)?
            {
                out.photos.insert(p.blob.clone(), bytes);
            }
        }
        list.retain(|p| out.photos.contains_key(&p.blob));
    }
    Ok(Some(out))
}

impl Opened {
    /// What a row is counted in: said by itself, or by its exercise in version 1.
    fn count(&self, r: &Row) -> Option<Count> {
        Count::of(&r.count).or_else(|| {
            let e = self.exercises.get(r.exercise.as_ref()?)?;
            Count::of(&e.count)
        })
    }
}

/// An exercise as it is called here: its id, its name, and what it is counted in when the file
/// doesn't say.
type Here = (Id, String, Count);

/// Photos from a file, as the editor has them; the files are in `drafts` already.
fn drafts(shots: &[Shot]) -> Vec<DraftPhoto> {
    shots
        .iter()
        .filter(|p| is_hash(&p.blob))
        .map(|p| DraftPhoto {
            id: None,
            blob: p.blob.clone(),
            path: None,
            quarter_turns: p.turns.rem_euclid(4),
            crop: None,
        })
        .collect()
}

impl App {
    /// Writes a workout with the exercises it needs to `to`. Not when it was done, nor how
    /// heavy.
    pub fn share_workout(&self, id: &str, to: impl AsRef<Path>) -> Result<()> {
        let d = self.workout_draft(Some(id))?;
        let all = self.all_exercises()?;
        let mut photos = BTreeMap::new();
        let mut exercises: Vec<Sent> = vec![];
        let used = d.parts.iter().flat_map(|p| &p.rows);
        for x in used.filter_map(|r| r.exercise.as_ref()) {
            let Some(e) = all.iter().find(|e| e.id == *x && e.own) else {
                continue;
            };
            if exercises.iter().any(|s| s.id == *x) {
                continue;
            }
            exercises.push(Sent {
                id: e.id.clone(),
                name: e.name.clone(),
                how: e.how.clone(),
                link: e.link.clone(),
                count: String::new(),
                groups: e.groups.clone(),
                main: e.main.clone(),
                also: e.also.clone(),
                variants: e.variants.clone(),
                photos: self.shots(TRAINING, x, &mut photos)?,
            });
        }
        let workout = Workout {
            photos: self.shots(TRAINING, id, &mut photos)?,
            id: id.into(),
            name: d.name,
            note: d.note,
            groups: d.groups.iter().map(|g| known::group_key(g)).collect(),
            parts: d
                .parts
                .into_iter()
                .map(|p| Part {
                    rows: p
                        .rows
                        .into_iter()
                        .map(|r| {
                            let count = Count::of(&r.count).unwrap_or_default();
                            Row {
                                // an exercise's name too: what it is if it isn't known there
                                text: r.title,
                                aim: aim::write(&aim::read(&r.aim, count).unwrap_or_default()),
                                count: r
                                    .exercise
                                    .as_ref()
                                    .map_or(String::new(), |_| r.count.clone()),
                                exercise: r.exercise,
                                sets: r.sets,
                                rest: r.rest,
                                note: r.note,
                                variant: r.variant,
                                sides: r.sides,
                                weight: r.weight,
                            }
                        })
                        .collect(),
                    name: p.name,
                    mode: p.mode,
                    rounds: p.rounds,
                    seconds: p.seconds,
                    rest: p.rest,
                    flow: p.flow,
                })
                .collect(),
        };
        let shared = Shared {
            format: FORMAT.into(),
            version: VERSION,
            workout,
            exercises,
        };
        pack(to.as_ref(), FILE, &json!(shared), photos)
    }

    /// The exercise of mine a file's is: the same one, or one called the same.
    fn mine_for(&self, all: &[Exercise], f: &Opened, id: &str) -> Option<Id> {
        let here = |e: &&Exercise| !e.gone;
        all.iter()
            .filter(here)
            .find(|e| e.id == id)
            .or_else(|| {
                let name = name_key(&f.exercises.get(id)?.name);
                all.iter().filter(here).find(|e| name_key(&e.name) == name)
            })
            .map(|e| e.id.clone())
    }

    /// A file's workout as the editor would have it, with the exercises called what they
    /// will be here: `ids` for the file's.
    fn draft_of(&self, f: &Opened, ids: &HashMap<Id, Here>, checked: bool) -> Result<WorkoutDraft> {
        let w = &f.workout;
        let mut parts = vec![];
        for p in &w.parts {
            let mode = Mode::of(&p.mode).unwrap_or_default();
            let mut rows = vec![];
            for r in &p.rows {
                let x = r.exercise.as_ref().and_then(|e| ids.get(e));
                let count = x.map_or(Count::Time, |x| f.count(r).unwrap_or(x.2));
                let row = RowDraft {
                    id: None,
                    exercise: x.map(|x| x.0.clone()),
                    fresh: false,
                    // an exercise that didn't come along is its name, if there is one
                    title: x.map_or_else(|| r.text.clone(), |x| x.1.clone()),
                    sets: r.sets.clamp(1, 100),
                    aim: if x.is_none() && r.exercise.is_some() {
                        // reps, which words don't have
                        String::new()
                    } else {
                        aim::show(&aim::read(&r.aim, count).unwrap_or_default(), count)
                    },
                    rest: r.rest.filter(|s| (0..=3600).contains(s)),
                    note: r.note.clone(),
                    variant: r.variant.clone(),
                    sides: r.sides,
                    weight: r.weight.filter(|w| (-500.0..=1000.0).contains(w)),
                    count: count.key().into(),
                    variants: vec![],
                    auto_rest: 0,
                    detail: String::new(),
                };
                if row.title.trim().is_empty() {
                    continue;
                }
                rows.push(if checked {
                    self.check_row(&row, mode.key())?
                } else {
                    row
                });
            }
            parts.push(BlockDraft {
                name: p.name.clone(),
                mode: mode.key().into(),
                rounds: p.rounds.clamp(1, 100),
                seconds: p.seconds.clamp(1, 6 * 3600),
                rest: p.rest.clamp(0, 3600),
                flow: p.flow,
                rows,
                ..new_part()
            });
        }
        Ok(WorkoutDraft {
            id: None,
            name: w.name.trim().into(),
            note: w.note.clone(),
            groups: w.groups.clone(),
            photos: vec![],
            parts,
        })
    }

    /// The workout in a file, to look at before adding it. `None`: it is another file.
    pub fn look_at_workout(&self, file: impl AsRef<Path>) -> Result<Option<SharedWorkout>> {
        let Some(f) = read(file.as_ref())? else {
            return Ok(None);
        };
        let all = self.all_exercises()?;
        let mut ids = HashMap::new();
        let mut new = vec![];
        for (id, e) in &f.exercises {
            if self.mine_for(&all, &f, id).is_none() {
                new.push(e.name.trim().to_string());
                ids.insert(
                    id.clone(),
                    (
                        id.clone(),
                        e.name.trim().to_string(),
                        Count::of(&e.count).unwrap_or_default(),
                    ),
                );
            }
        }
        new.sort_by(|a, b| crate::food::sv::cmp(a, b));
        for e in all.iter().filter(|e| !e.gone) {
            ids.insert(e.id.clone(), (e.id.clone(), e.name.clone(), e.count));
        }
        for id in f.exercises.keys() {
            if let Some(m) = self.mine_for(&all, &f, id)
                && let Some(x) = ids.get(&m).cloned()
            {
                ids.insert(id.clone(), x);
            }
        }
        let d = self.draft_of(&f, &ids, false)?;
        let rests = self.rests()?;
        let photo = match f.workout.photos.first() {
            Some(p) => {
                let dir = self.drafts();
                std::fs::create_dir_all(&dir)?;
                let path = dir.join(&p.blob);
                std::fs::write(&path, &f.photos[&p.blob])?;
                Some(PhotoView {
                    path: path.to_string_lossy().into_owned(),
                    quarter_turns: p.turns.rem_euclid(4),
                    crop: None,
                })
            }
            None => None,
        };
        let parts: Vec<BlockDraft> = d
            .parts
            .into_iter()
            .map(|p| BlockDraft {
                rows: p
                    .rows
                    .iter()
                    .map(|r| super::training::worded(r, &p.mode, &rests))
                    .collect(),
                ..p
            })
            .collect();
        Ok(Some(SharedWorkout {
            here: self.must_exist("workout", &f.workout.id).is_ok(),
            minutes: super::training::minutes_of(&parts),
            parts: parts
                .iter()
                .map(|p| WorkoutPart {
                    name: p.name.clone(),
                    text: part_text(Mode::of(&p.mode).unwrap_or_default(), p.rounds, p.seconds),
                    rows: p
                        .rows
                        .iter()
                        .map(|r| WorkoutLine {
                            exercise: None,
                            title: row_title(r),
                            detail: r.detail.clone(),
                            note: r.note.clone(),
                            photo: None,
                        })
                        .collect(),
                })
                .collect(),
            id: f.workout.id,
            name: d.name,
            note: d.note,
            photo,
            exercises: new,
        }))
    }

    /// Adds the workout in a file, with the exercises of it I lack; returns its id here. One
    /// that is here already gets another beside it.
    pub fn add_shared_workout(&mut self, file: impl AsRef<Path>) -> Result<String> {
        let f = read(file.as_ref())?.ok_or_else(|| not_ours("no workout"))?;
        // a row never points at a photo that isn't there
        for (hash, bytes) in &f.photos {
            let to = self.blobs.join(hash);
            if !to.exists() {
                std::fs::write(to, bytes)?;
            }
        }
        let mut out: Vec<Fields> = vec![];
        let all = self.all_exercises()?;
        let mut ids: HashMap<Id, Id> = HashMap::new();
        for (id, e) in &f.exercises {
            if let Some(m) = self.mine_for(&all, &f, id) {
                ids.insert(id.clone(), m);
                continue;
            }
            // one taken away here comes back as another
            let taken = all.iter().any(|x| x.id == *id) || id.starts_with(PREFIX);
            let to = if taken { new_id() } else { id.clone() };
            let words = |v: &[String]| json!(json!(v).to_string());
            let muscles = |v: &[String]| -> Vec<String> {
                let known = |m: &&String| MUSCLES.iter().any(|x| x.0 == **m);
                v.iter().filter(known).cloned().collect()
            };
            let link = e
                .link
                .as_ref()
                .filter(|l| l.starts_with("https://") || l.starts_with("http://"));
            out.push((
                "exercise",
                to.clone(),
                vec![
                    ("deleted", json!(0)),
                    ("hidden", json!(0)),
                    ("name", json!(e.name.trim())),
                    ("how", text(&e.how.join("\n"))),
                    ("link", json!(link)),
                    ("groups", words(&e.groups)),
                    ("main", words(&muscles(&e.main))),
                    ("also", words(&muscles(&e.also))),
                    ("variants", words(&e.variants)),
                    ("created_at", json!(now())),
                ],
            ));
            out.extend(self.photo_changes(TRAINING, &to, &drafts(&e.photos))?);
            ids.insert(id.clone(), to);
        }
        self.store.write_changed(&out)?;
        let all = self.all_exercises()?;
        let mut named = HashMap::new();
        for e in all.iter().filter(|e| !e.gone) {
            named.insert(e.id.clone(), (e.id.clone(), e.name.clone(), e.count));
        }
        for (theirs, mine) in &ids {
            if let Some(x) = named.get(mine).cloned() {
                named.insert(theirs.clone(), x);
            }
        }
        let mut d = self.draft_of(&f, &named, true)?;
        d.photos = drafts(&f.workout.photos);
        self.save_workout(&d)
    }
}
