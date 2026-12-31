//! Doing a workout: `training::run` with what the app knows of the exercises, kept as a
//! note of this device between every tap, so that it is there again if the app is closed. It
//! isn't data and doesn't sync until it is done and in the log.
//!
//! Every function that says how it stands or changes it is told the time (`now`, ms).

use serde_json::json;

use super::sessions::{TimeOf, check_values, lifted, set_rows};
use super::training::{Exercise, new_part, part_text, set_text, sets_text};
use super::view::*;
use super::{App, opt, text};
use crate::Id;
use crate::food::format::say;
use crate::food::week::is_day;
use crate::store::{Error, Fields, Result, new_id};
use crate::training::aim::{self, Aim};
use crate::training::burn;
use crate::training::run::{Clock, PlanPart, PlanRow, Run, Step, aims_of};
use crate::training::{Count, Did, Mode, best, is_best};

const NOTE: &str = "training";
/// So many moments ahead are told: a locked phone can show them without the app.
const AHEAD: usize = 60;

fn clock(c: Clock) -> ClockView {
    ClockView {
        kind: c.kind.into(),
        from: c.from,
        until: c.until,
        mark: c.mark,
    }
}

fn dids(t: &TimeOf) -> Vec<Did> {
    let work: Vec<Did> = t.sets.iter().filter(|s| !s.warm).map(|s| s.did).collect();
    if work.is_empty() {
        t.sets.iter().map(|s| s.did).collect()
    } else {
        work
    }
}

impl App {
    fn run(&self) -> Result<Option<Run>> {
        // one that can't be read (from an older version) is gone
        Ok(self
            .store
            .note(NOTE)?
            .and_then(|t| serde_json::from_str(&t).ok()))
    }

    fn keep(&mut self, run: &Run) -> Result<()> {
        let t = serde_json::to_string(run).map_err(|e| Error::Bad(e.to_string()))?;
        self.store.set_note(NOTE, Some(&t))
    }

    /// Changes the workout going on, and says how it is then.
    fn change(
        &mut self,
        now: i64,
        f: impl FnOnce(&mut Run, &App) -> Result<()>,
    ) -> Result<Option<TrainingView>> {
        let Some(mut run) = self.run()? else {
            return Ok(None);
        };
        run.tick(now);
        f(&mut run, self)?;
        run.tick(now);
        self.keep(&run)?;
        self.shown(&run, now).map(Some)
    }

    // ------------------------------------------------------------ what one did before

    /// How an exercise was last time, counted in the same way: with the same row of the workout
    /// or the same aim first, so that a heavy day has its own weight; then in the same variation.
    /// And whether it was that alike.
    fn last_time<'a>(
        &self,
        times: &'a [TimeOf],
        count: Count,
        row: Option<&Id>,
        aim: &str,
        variant: Option<&str>,
    ) -> Option<(&'a TimeOf, bool)> {
        let same = |t: &&TimeOf| t.count == count && t.variant.as_deref() == variant;
        times
            .iter()
            .filter(same)
            .find(|t| {
                row.is_some_and(|r| t.rows.contains(r))
                    || (!aim.is_empty() && t.aim.as_deref() == Some(aim))
            })
            .map(|t| (t, true))
            .or_else(|| times.iter().find(same).map(|t| (t, false)))
            .or_else(|| times.iter().find(|t| t.count == count).map(|t| (t, false)))
    }

    fn plan_row(&self, r: &RowDraft, e: Option<&Exercise>) -> Result<PlanRow> {
        let count = Count::of(&r.count).unwrap_or_default();
        let aims = aim::read(&r.aim, count).unwrap_or_default();
        let last = match e {
            Some(e) => {
                let times = self.times_of(&e.id)?;
                let first = aim::write(&aims.first().copied().into_iter().collect::<Vec<_>>());
                match self.last_time(&times, count, r.id.as_ref(), &first, r.variant.as_deref()) {
                    // what one lifted says something, but not how many
                    Some((t, false)) if !aims.is_empty() => dids(t)
                        .into_iter()
                        .map(|d| Did {
                            weight: d.weight,
                            ..Did::default()
                        })
                        .collect(),
                    Some((t, _)) => dids(t),
                    None => vec![],
                }
            }
            None => vec![],
        };
        Ok(PlanRow {
            id: r.id.clone(),
            exercise: r.exercise.clone(),
            title: r.title.clone(),
            note: r.note.clone(),
            variant: r.variant.clone(),
            count,
            sides: r.sides,
            sets: r.sets.max(1) as usize,
            aims,
            rest: r.rest,
            weight: r.weight,
            last,
        })
    }

    /// A workout, ready to begin.
    pub(super) fn run_of(&self, id: Id, workout: &str, day: &str, now: i64) -> Result<Run> {
        let v = self.workout(workout)?;
        let exercises = self.all_exercises()?;
        let mut parts = vec![];
        for p in self.parts_of(workout, &exercises)? {
            let mut rows = vec![];
            for r in &p.rows {
                let e = exercises
                    .iter()
                    .find(|e| r.exercise.as_ref() == Some(&e.id));
                rows.push(self.plan_row(r, e)?);
            }
            parts.push(PlanPart {
                name: p.name,
                mode: Mode::of(&p.mode).unwrap_or_default(),
                rounds: p.rounds.max(1) as usize,
                seconds: p.seconds,
                rest: Some(p.rest),
                flow: p.flow,
                rows,
            });
        }
        Ok(Run::new(
            id,
            Some(workout.into()),
            v.name,
            day.into(),
            &parts,
            &self.rests()?,
            now,
        ))
    }

    /// How much a workout takes: a circuit more than sets with rests, stretching less.
    pub(super) fn met_of(&self, workout: &str) -> Result<f64> {
        let run = self.run_of(String::new(), workout, "", 0)?;
        self.met_of_run(&run)
    }

    fn met_of_run(&self, run: &Run) -> Result<f64> {
        let exercises = self.all_exercises()?;
        let sets: Vec<&Step> = run.steps.iter().filter(|s| s.exercise.is_some()).collect();
        let calm = |s: &&&Step| {
            exercises.iter().any(|e| {
                Some(&e.id) == s.exercise.as_ref()
                    && e.groups.first().is_some_and(|g| g == "mobility")
            })
        };
        let round = |s: &&&Step| run.parts[s.part].mode != Mode::Sets;
        let half = |n: usize| n > 0 && n * 2 >= sets.len();
        Ok(if half(sets.iter().filter(calm).count()) {
            burn::CALM
        } else if half(sets.iter().filter(round).count()) {
            burn::CIRCUIT
        } else {
            burn::STRENGTH
        })
    }

    // ------------------------------------------------------------ beginning

    fn begin(&mut self, run: Run, now: i64) -> Result<TrainingView> {
        if self.run()?.is_some() {
            return Err(Error::Bad("already training".into()));
        }
        self.keep(&run)?;
        self.shown(&run, now)
    }

    /// Starts a workout; without one it is empty, and exercises are added on the way.
    pub fn start_training(
        &mut self,
        workout: Option<&str>,
        day: &str,
        now: i64,
    ) -> Result<TrainingView> {
        if !is_day(day) {
            return Err(Error::Bad(format!("day {day}")));
        }
        let run = match workout {
            Some(w) => self.run_of(new_id(), w, day, now)?,
            None => Run::new(
                new_id(),
                None,
                say("Eget pass", "Own workout").into(),
                day.into(),
                &[],
                &self.rests()?,
                now,
            ),
        };
        self.begin(run, now)
    }

    /// Starts one exercise by itself, done as `r` says.
    pub fn start_exercise(&mut self, r: &RowDraft, day: &str, now: i64) -> Result<TrainingView> {
        if !is_day(day) {
            return Err(Error::Bad(format!("day {day}")));
        }
        if r.words() {
            return Err(Error::Bad("no such exercise".into()));
        }
        let r = self.there(r, Mode::Sets)?;
        let (r, row) = self.checked(&r, Mode::Sets)?;
        let run = Run::new(
            new_id(),
            None,
            r.title,
            day.into(),
            &[PlanPart {
                rows: vec![row],
                ..PlanPart::default()
            }],
            &self.rests()?,
            now,
        );
        self.begin(run, now)
    }

    /// The row, with its exercise made if it only had a name.
    fn there(&mut self, r: &RowDraft, mode: Mode) -> Result<RowDraft> {
        let r = self.check_row(r, mode.key())?;
        let mut out = vec![];
        let r = self.settled(&r, &mut vec![], &mut out)?;
        self.store.write_changed(&out)?;
        Ok(r)
    }

    /// A row as it is to be done, read and with what is known from before.
    fn checked(&self, r: &RowDraft, mode: Mode) -> Result<(RowDraft, PlanRow)> {
        let r = self.check_row(r, mode.key())?;
        let e = match &r.exercise {
            Some(id) => Some(self.an_exercise(id)?),
            None => None,
        };
        let row = self.plan_row(&r, e.as_ref())?;
        Ok((r, row))
    }

    /// Only a clock: down | up | intervals. `rounds`: 0 for intervals until one stops.
    pub fn start_timer(
        &mut self,
        kind: &str,
        seconds: i64,
        rest: i64,
        rounds: i64,
        now: i64,
    ) -> Result<TrainingView> {
        if !(1..=24 * 3600).contains(&seconds)
            || !(0..=3600).contains(&rest)
            || !(0..=100).contains(&rounds)
        {
            return Err(Error::Bad("amount".into()));
        }
        let s = seconds as f64;
        let (title, aim) = match kind {
            "down" => (say("Nedräkning", "Countdown"), Aim { lo: s, hi: Some(s) }),
            "up" => (say("Stoppur", "Stopwatch"), Aim { lo: 0.0, hi: None }),
            "intervals" => (say("Intervaller", "Intervals"), Aim { lo: s, hi: Some(s) }),
            _ => return Err(Error::Bad(format!("nothing called {kind}"))),
        };
        let many = kind == "intervals";
        let part = PlanPart {
            mode: if many { Mode::Rounds } else { Mode::Sets },
            rounds: if many { rounds as usize } else { 1 },
            rest: Some(rest),
            flow: many,
            rows: vec![PlanRow {
                title: if many {
                    say("Intervall", "Work").into()
                } else {
                    title.into()
                },
                count: Count::Time,
                sets: 1,
                aims: vec![aim],
                ..PlanRow::default()
            }],
            ..PlanPart::default()
        };
        let mut run = Run::new(
            new_id(),
            None,
            title.into(),
            String::new(),
            &[part],
            &aim::RESTS,
            now,
        );
        run.timer = true;
        run.clock(now);
        self.begin(run, now)
    }

    // ------------------------------------------------------------ how it stands

    /// The workout going on, with what has happened by itself since it was asked last.
    pub fn training(&mut self, now: i64) -> Result<Option<TrainingView>> {
        let Some(mut run) = self.run()? else {
            return Ok(None);
        };
        if run.tick(now) {
            self.keep(&run)?;
        }
        self.shown(&run, now).map(Some)
    }

    fn shown(&self, run: &Run, now: i64) -> Result<TrainingView> {
        let mut rows: Vec<TrainRow> = vec![];
        for (i, s) in run.steps.iter().enumerate() {
            let at = rows.iter().position(|r| r.group == s.group as i64);
            let at = match at {
                Some(at) => at,
                None => {
                    rows.push(TrainRow {
                        group: s.group as i64,
                        section: run.parts[s.part].name.clone(),
                        title: title(s),
                        exercise: s.exercise.clone(),
                        by_sets: run.parts[s.part].mode == Mode::Sets && s.exercise.is_some(),
                        last: self.before(s)?.0,
                        weight: match &s.exercise {
                            Some(e) => self
                                .times_of(e)?
                                .iter()
                                .flat_map(|t| &t.sets)
                                .find_map(|x| x.did.weight.filter(|w| *w != 0.0)),
                            None => None,
                        },
                        sets: vec![],
                    });
                    rows.len() - 1
                }
            };
            rows[at].sets.push(TrainSet {
                index: i as i64,
                nr: s.nr as i64,
                done: s.done,
                skipped: s.skipped,
                warm: s.warm,
                text: if s.exercise.is_none() && s.did == Did::default() {
                    String::new()
                } else {
                    set_text(&s.did, s.count)
                },
                count: s.count.key().into(),
                sides: s.sides,
                reps: s.did.reps,
                seconds: s.did.seconds,
                meters: s.did.meters,
                weight: s.did.weight,
            });
        }
        let mut current = None;
        if let (Some(i), Some(s)) = (run.at, run.now()) {
            let p = &run.parts[s.part];
            let (last, last_day) = self.before(s)?;
            let aims: Vec<Aim> = s.aim.into_iter().collect();
            current = Some(TrainNow {
                index: i as i64,
                group: s.group as i64,
                section: p.name.clone(),
                title: title(s),
                note: s.note.clone(),
                variant: s.variant.clone(),
                photo: match &s.exercise {
                    Some(e) => self.cover(super::photos::TRAINING, e)?,
                    None => None,
                },
                aim: aim::show(&aims, s.count),
                nr: s.nr as i64,
                of: s.of as i64,
                round: p.mode != Mode::Sets,
                starts_part: run.starts_part(),
                part_text: part_text(p.mode, p.rounds as i64, p.seconds),
                timed: s.timed(),
                other_side: run.side.is_some(),
                last,
                last_day,
                exercise: s.exercise.clone(),
            });
        }
        let glance: Vec<GlanceView> = run
            .ahead(now, AHEAD)
            .iter()
            .map(|(r, ends)| glance(r, *ends))
            .collect();
        // a signal says what comes, as the locked phone does then
        let next = |at: i64| {
            let i = glance.iter().position(|g| g.ends == Some(at))?;
            glance.get(i + 1)
        };
        let alarms = run
            .alarms(now)
            .into_iter()
            .map(|a| {
                let (title, body) = match next(a.at) {
                    Some(g) if a.kind != "mark" => (g.title.clone(), g.detail.clone()),
                    _ if a.kind == "mark" => (
                        a.title,
                        say("Du har nått målet", "You have reached the goal").into(),
                    ),
                    _ => (a.title, String::new()),
                };
                AlarmView {
                    title: if title.is_empty() {
                        run.title.clone()
                    } else {
                        title
                    },
                    body,
                    at: a.at,
                    kind: a.kind.into(),
                }
            })
            .collect();
        Ok(TrainingView {
            title: run.title.clone(),
            day: run.day.clone(),
            workout: run.workout.clone(),
            timer: run.timer,
            started: run.started,
            rows,
            now: current,
            clock: run.shown_clock().map(clock),
            part_clock: run.part_clock().map(clock),
            paused: run.paused,
            last: run
                .last
                .filter(|(i, _)| run.steps.get(*i).is_some_and(|s| s.done))
                .map(|l| l.0 as i64),
            last_at: run.last.map(|l| l.1),
            alarms,
            glance,
        })
    }

    /// "60 kg × 8, 8, 7", and when.
    fn before(&self, s: &Step) -> Result<(String, Option<String>)> {
        let Some(e) = &s.exercise else {
            return Ok(Default::default());
        };
        let times = self.times_of(e)?;
        let aims: Vec<Aim> = s.aim.into_iter().collect();
        Ok(self
            .last_time(
                &times,
                s.count,
                s.row.as_ref(),
                &aim::write(&aims),
                s.variant.as_deref(),
            )
            .map_or(Default::default(), |(t, _)| {
                (sets_text(&dids(t), s.count), Some(t.day.clone()))
            }))
    }

    // ------------------------------------------------------------ on the way

    /// "Klart": the set is done; a clock that runs is stopped.
    pub fn train_done(&mut self, now: i64) -> Result<Option<TrainingView>> {
        self.change(now, |r, _| {
            r.done(now);
            Ok(())
        })
    }

    /// Starts the clock of the part or the set; while getting into place, at once.
    pub fn train_clock(&mut self, now: i64) -> Result<Option<TrainingView>> {
        self.change(now, |r, _| {
            r.clock(now);
            Ok(())
        })
    }

    pub fn train_skip_rest(&mut self, now: i64) -> Result<Option<TrainingView>> {
        self.change(now, |r, _| {
            r.skip_rest(now);
            Ok(())
        })
    }

    pub fn train_add_rest(&mut self, seconds: i64, now: i64) -> Result<Option<TrainingView>> {
        self.change(now, |r, _| {
            r.add_rest(seconds, now);
            Ok(())
        })
    }

    pub fn train_pause(&mut self, now: i64) -> Result<Option<TrainingView>> {
        self.change(now, |r, _| {
            r.pause(now);
            Ok(())
        })
    }

    /// Goes to a set, also one that is done: to do it again.
    pub fn train_jump(&mut self, index: i64, now: i64) -> Result<Option<TrainingView>> {
        self.change(now, |r, _| {
            r.jump(index.max(0) as usize, now);
            Ok(())
        })
    }

    pub fn train_set(
        &mut self,
        index: i64,
        v: &SetValues,
        now: i64,
    ) -> Result<Option<TrainingView>> {
        check_values(v)?;
        self.change(now, |r, _| {
            r.set(
                index.max(0) as usize,
                Did {
                    reps: v.reps,
                    seconds: v.seconds,
                    meters: v.meters,
                    weight: v.weight,
                },
                v.warm,
            );
            Ok(())
        })
    }

    /// Leaves out what is left of a row.
    pub fn train_skip(&mut self, group: i64, now: i64) -> Result<Option<TrainingView>> {
        self.change(now, |r, _| {
            r.skip(group.max(0) as usize, now);
            Ok(())
        })
    }

    /// One set more, or one less.
    pub fn train_sets(&mut self, group: i64, more: bool, now: i64) -> Result<Option<TrainingView>> {
        self.change(now, |r, _| {
            let g = group.max(0) as usize;
            if more {
                r.add_set(g)
            } else {
                r.drop_set(g)
            }
            Ok(())
        })
    }

    /// Another exercise for what is left of a row (`group`), or one more, last.
    pub fn train_exercise(
        &mut self,
        group: Option<i64>,
        exercise: &str,
        now: i64,
    ) -> Result<Option<TrainingView>> {
        self.change(now, |r, app| {
            let e = app.an_exercise(exercise)?;
            // as many sets as the others
            let sets = r
                .steps
                .iter()
                .rev()
                .find(|s| s.exercise.is_some() && r.parts[s.part].mode == Mode::Sets)
                .map_or(3, |s| s.of as i64);
            let d = app.new_row(exercise, sets, Mode::Sets.key())?;
            let row = app.plan_row(&d, Some(&e))?;
            let rests = app.rests()?;
            match group {
                Some(g) => {
                    r.swap(g.max(0) as usize, &row, &rests, now);
                }
                None => r.add(&row, &rests),
            }
            Ok(())
        })
    }

    /// How a row of the workout going on is done, to change it for what is left.
    pub fn train_row(&self, group: i64) -> Result<Option<RowDraft>> {
        let Some(run) = self.run()? else {
            return Ok(None);
        };
        let mine: Vec<&Step> = run
            .steps
            .iter()
            .filter(|s| s.group as i64 == group)
            .collect();
        let Some(mode) = mine.first().map(|s| run.parts[s.part].mode) else {
            return Ok(None);
        };
        self.row_of(&mine, mode, None).map(Some)
    }

    /// One more exercise (or words), last, done as `d` says; or (`group`) what is left of a row
    /// done so.
    pub fn train_as(
        &mut self,
        group: Option<i64>,
        d: &RowDraft,
        now: i64,
    ) -> Result<Option<TrainingView>> {
        if self.run()?.is_none() {
            return Ok(None);
        }
        let d = self.there(d, Mode::Sets)?;
        self.change(now, |r, app| {
            let rests = app.rests()?;
            let g = group.map(|g| g.max(0) as usize);
            let mode = g
                .and_then(|g| r.steps.iter().find(|s| s.group == g))
                .map_or(Mode::Sets, |s| r.parts[s.part].mode);
            let (d, row) = app.checked(&d, mode)?;
            let Some(g) = g else {
                r.add(&row, &rests);
                return Ok(());
            };
            let done = r.steps.iter().filter(|s| s.group == g && s.done).count();
            let to = r.swap(g, &row, &rests, now);
            if mode == Mode::Sets {
                let sets = d.sets.max(1) as usize;
                // a row of its own has what is left of them
                r.set_sets(
                    to,
                    if to == g {
                        sets
                    } else {
                        sets.saturating_sub(done)
                    },
                );
            }
            Ok(())
        })
    }

    /// A row as its sets are; `was`: the workout's own row, for what they don't say.
    fn row_of(&self, mine: &[&Step], mode: Mode, was: Option<&RowDraft>) -> Result<RowDraft> {
        let s = mine[mine.len() - 1];
        let aims = aims_of(mine);
        let rest = match mode {
            Mode::Sets => {
                let auto = aim::rest_after(s.count, s.aim, &self.rests()?);
                (s.rest != auto).then_some(s.rest)
            }
            _ => was.and_then(|w| w.rest),
        };
        self.check_row(
            &RowDraft {
                id: was.and_then(|w| w.id.clone()),
                exercise: s.exercise.clone(),
                fresh: false,
                title: s.title.clone(),
                sets: match mode {
                    Mode::Sets => mine.len() as i64,
                    _ => was.map_or(1, |w| w.sets),
                },
                aim: aim::show(&aims, s.count),
                rest,
                note: s.note.clone(),
                variant: s.variant.clone(),
                sides: s.sides,
                weight: was.and_then(|w| w.weight),
                count: s.count.key().into(),
                variants: vec![],
                auto_rest: 0,
                detail: String::new(),
            },
            mode.key(),
        )
    }

    // ------------------------------------------------------------ the end

    /// How it went, if it is over now.
    pub fn training_summary(&self, now: i64) -> Result<Option<TrainingSummary>> {
        let Some(mut run) = self.run()? else {
            return Ok(None);
        };
        run.tick(now);
        let done: Vec<&Step> = run
            .steps
            .iter()
            .filter(|s| s.done && s.exercise.is_some())
            .collect();
        let mut bests = vec![];
        let mut seen: Vec<(&Id, Count)> = vec![];
        for s in &done {
            let id = s.exercise.as_ref().unwrap();
            // seconds don't beat reps
            if seen.contains(&(id, s.count)) {
                continue;
            }
            seen.push((id, s.count));
            let before: Vec<Did> = self
                .times_of(id)?
                .iter()
                .filter(|t| t.count == s.count)
                .flat_map(|t| t.sets.iter().filter(|x| !x.warm).map(|x| x.did))
                .collect();
            let new: Vec<Did> = done
                .iter()
                .filter(|x| x.exercise.as_ref() == Some(id) && x.count == s.count && !x.warm)
                .map(|x| x.did)
                .filter(|d| is_best(s.count, &before, d))
                .collect();
            if let Some(b) = best(s.count, &new) {
                bests.push(format!("{}: {}", s.title, set_text(&b, s.count)));
            }
        }
        Ok(Some(TrainingSummary {
            title: run.title.clone(),
            seconds: took(&run, now),
            sets: done.len() as i64,
            kg: lifted(done.iter().map(|s| (&s.did, s.count, s.sides))),
            bests,
            changed: run.workout.is_some() && run.changed(),
            workout: run.workout.is_some(),
        }))
    }

    /// Ends it, and logs what was done. `keep`: the workout is changed to what it became, or
    /// one is made of it when there was none. Returns the session; none when nothing was
    /// done.
    pub fn finish_training(
        &mut self,
        title: &str,
        effort: &str,
        note: &str,
        keep: bool,
        now: i64,
    ) -> Result<Option<String>> {
        let Some(mut run) = self.run()? else {
            return Ok(None);
        };
        run.tick(now);
        if !burn::is_effort(effort) {
            return Err(Error::Bad("effort".into()));
        }
        let any = run.steps.iter().any(|s| s.done);
        if run.timer || (!any && !keep) {
            self.store.set_note(NOTE, None)?;
            return Ok(None);
        }
        let title = match title.trim() {
            "" => run.title.clone(),
            t => t.to_string(),
        };
        let mut out: Vec<Fields> = vec![];
        let mut workout = run.workout.clone();
        if keep {
            let id = workout.clone().unwrap_or_else(new_id);
            let parts = self.became(&run)?;
            if workout.is_none() {
                out.push((
                    "workout",
                    id.clone(),
                    vec![
                        ("deleted", json!(0)),
                        ("name", json!(title)),
                        ("position", json!(self.next_position("workout", "1", [])?)),
                        ("created_at", json!(super::now())),
                    ],
                ));
            }
            out.extend(self.part_changes(&id, &parts)?);
            workout = Some(id);
        }
        let id = run.id.clone();
        if any {
            let seconds = took(&run, now);
            let met = self.met_of_run(&run)?;
            let started = jiff::Timestamp::from_millisecond(run.started)
                .map_err(|_| Error::Bad("time".into()))?
                .strftime("%Y-%m-%d %H:%M:%S")
                .to_string();
            out.push((
                "session",
                id.clone(),
                vec![
                    ("deleted", json!(0)),
                    ("day", json!(run.day)),
                    ("started_at", json!(started)),
                    ("workout_id", json!(workout)),
                    ("title", json!(title)),
                    ("seconds", json!(seconds)),
                    ("effort", json!(effort)),
                    ("note", text(note)),
                    (
                        "kcal",
                        opt(self.burned_by(&run.day, met, Some(effort), seconds)?),
                    ),
                ],
            ));
            let done: Vec<Step> = run.steps.iter().filter(|s| s.done).cloned().collect();
            out.extend(set_rows(&id, &done, &run.parts));
        }
        self.store.write_changed(&out)?;
        self.store.set_note(NOTE, None)?;
        Ok(any.then_some(id))
    }

    /// Ends it without a trace.
    pub fn throw_training(&mut self) -> Result<()> {
        self.store.set_note(NOTE, None)
    }

    /// The workout as it became while it was done: the rows it had, with what was changed.
    fn became(&self, run: &Run) -> Result<Vec<BlockDraft>> {
        let exercises = self.all_exercises()?;
        let was = match &run.workout {
            Some(w) => self.parts_of(w, &exercises)?,
            None => vec![],
        };
        let mut out: Vec<BlockDraft> = vec![];
        for (p, part) in run.parts.iter().enumerate() {
            let mut d = was.get(p).cloned().unwrap_or_else(|| BlockDraft {
                name: part.name.clone(),
                ..new_part()
            });
            let old = std::mem::take(&mut d.rows);
            let mut groups: Vec<usize> = vec![];
            for s in run.steps.iter().filter(|s| s.part == p) {
                if !groups.contains(&s.group) {
                    groups.push(s.group);
                }
            }
            for g in groups {
                let mine: Vec<&Step> = run.steps.iter().filter(|s| s.group == g).collect();
                let s = mine[0];
                // one that became two: the first keeps its place
                let row = old.iter().find(|r| {
                    r.id.is_some()
                        && r.id == s.row
                        && r.exercise == s.exercise
                        && d.rows.iter().all(|x| x.id != r.id)
                });
                d.rows.push(match (row, &s.exercise) {
                    (Some(r), Some(_)) if !run.as_begun(g) => {
                        self.row_of(&mine, part.mode, Some(r))?
                    }
                    (Some(r), _) => RowDraft {
                        sets: if part.mode == Mode::Sets {
                            mine.len() as i64
                        } else {
                            r.sets
                        },
                        ..r.clone()
                    },
                    (None, Some(_)) => self.row_of(&mine, part.mode, None)?,
                    // words added on the way
                    (None, None) => self.row_of(&mine, part.mode, None)?,
                });
            }
            out.push(d);
        }
        Ok(out)
    }
}

/// How it stands, in few words.
fn glance(r: &Run, ends: Option<i64>) -> GlanceView {
    let Some(s) = r.now() else {
        return GlanceView {
            title: if r.timer {
                say("Tiden är ute", "Time is up")
            } else if r.steps.is_empty() {
                say("Inget i passet än", "Nothing in the workout yet")
            } else {
                say("Alla set är klara", "All sets are done")
            }
            .into(),
            detail: String::new(),
            clock: None,
            ends: None,
            // a clock has nothing to keep
            act: if r.timer { "stop" } else { "" }.into(),
            index: -1,
            other: String::new(),
        };
    };
    // "Set 2 av 4", or the part's own words before its clock has started
    let which = match r.which(s) {
        _ if r.starts_part() => {
            let p = &r.parts[s.part];
            part_text(p.mode, p.rounds as i64, p.seconds)
        }
        w => capital(&w),
    };
    let own = r.shown_clock();
    let (name, detail) = match own.map(|c| c.kind) {
        Some("rest") if r.timer => (
            say("Vila", "Rest").to_string(),
            vec![format!("{} {}", say("Sedan", "Then"), r.which(s))],
        ),
        Some("rest") => (
            say("Vila", "Rest").into(),
            vec![format!("{} {}", say("Sedan", "Then"), title(s)), which],
        ),
        Some("ready") if r.side.is_some() => {
            (say("Byt sida", "Change side").into(), vec![title(s)])
        }
        Some("ready") if r.timer => (say("Gör dig redo", "Get ready").into(), vec![which]),
        Some("ready") => (
            say("Gör dig redo", "Get ready").into(),
            vec![title(s), which],
        ),
        Some(_) => (title(s), vec![which]),
        None => {
            let much = if s.did != Did::default() {
                set_text(&s.did, s.count)
            } else {
                String::new()
            };
            (title(s), vec![which, much])
        }
    };
    GlanceView {
        title: name,
        detail: detail
            .into_iter()
            .filter(|d| !d.is_empty())
            .collect::<Vec<_>>()
            .join(" · "),
        clock: own.or(r.part_clock()).map(clock),
        ends,
        act: match own.map(|c| c.kind) {
            _ if r.paused.is_some() => "go",
            Some("rest") if !r.timer => "skip",
            // what one does with a clock is to hold it
            _ if r.timer => "pause",
            Some("ready") => "",
            None if r.starts_part() || s.timed() => "clock",
            _ => "done",
        }
        .into(),
        index: r.at.map_or(-1, |i| i as i64),
        // not a workout: one tap by mistake and all of it would be gone
        other: if r.timer && r.paused.is_some() {
            "stop"
        } else {
            ""
        }
        .into(),
    }
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
}

fn title(s: &Step) -> String {
    match &s.variant {
        Some(v) => format!("{}, {}", s.title, v.to_lowercase()),
        None => s.title.clone(),
    }
}

/// From the start to the last set: a phone put away afterwards doesn't count.
fn took(run: &Run, now: i64) -> f64 {
    let end = run.last.map_or(now, |l| l.1);
    ((end - run.started).max(0) as f64 / 1000.0).round()
}
