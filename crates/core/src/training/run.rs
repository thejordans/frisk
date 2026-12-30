//! A workout while it is done: which set it is, and the clocks. Everything is told what
//! time it is (milliseconds) and keeps when a clock ends, never how much is left: so it is
//! right again after the phone has been locked, or the app closed. What happens by itself
//! (a rest that is over, a hold that has been held long enough) happens in `tick`, however
//! late it is asked, and `alarms` says it beforehand, for the sounds and notifications.

use serde::{Deserialize, Serialize};

use super::aim::{self, Aim, Rests};
use super::{Count, Did, Mode};
use crate::Id;
use crate::food::format::say;

/// Seconds to get into place before a clock starts.
pub const LEAD: i64 = 5;
/// Between rounds, when the part doesn't say.
pub const ROUND_REST: i64 = 60;
/// No more is told beforehand: a phone takes 64 notifications.
const MAX_ALARMS: usize = 40;

/// A row to do, with all that is known of it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlanRow {
    /// The workout's row it comes from.
    pub id: Option<Id>,
    /// None: only words, to tick off, or to do for as long as `aims` says.
    pub exercise: Option<Id>,
    pub title: String,
    pub note: String,
    pub variant: Option<String>,
    pub count: Count,
    /// One side at a time.
    pub sides: bool,
    pub sets: usize,
    pub aims: Vec<Aim>,
    /// None: by the aim.
    pub rest: Option<i64>,
    /// To begin with, when there is nothing from before.
    pub weight: Option<f64>,
    /// How it was last time, set by set.
    pub last: Vec<Did>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlanPart {
    pub name: String,
    pub mode: Mode,
    /// 0 (`Rounds`): until one stops.
    pub rounds: usize,
    /// How long (`Amrap`), or how often (`Every`).
    pub seconds: i64,
    /// Between rounds.
    pub rest: Option<i64>,
    /// The clocks go on by themselves.
    pub flow: bool,
    pub rows: Vec<PlanRow>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Part {
    pub name: String,
    pub mode: Mode,
    pub rounds: usize,
    pub seconds: i64,
    pub flow: bool,
    /// When its own clock started.
    pub started: Option<i64>,
}

impl Part {
    /// Has a clock of its own, to be started before the first set.
    fn timed(&self) -> bool {
        matches!(self.mode, Mode::Amrap | Mode::Every)
    }

    /// Nobody knows how many rounds it will be.
    fn open(&self) -> bool {
        self.mode == Mode::Amrap || self.mode == Mode::Rounds && self.rounds == 0
    }
}

/// One set, or some words to do.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Step {
    pub part: usize,
    /// The sets that belong together: one row of the workout.
    pub group: usize,
    pub row: Option<Id>,
    pub exercise: Option<Id>,
    pub title: String,
    pub note: String,
    pub variant: Option<String>,
    pub count: Count,
    pub sides: bool,
    pub aim: Option<Aim>,
    /// 2 of 3; of 0: nobody knows.
    pub nr: usize,
    pub of: usize,
    pub rest: i64,
    pub did: Did,
    pub done: bool,
    pub skipped: bool,
    /// To warm up: not counted among one's bests.
    pub warm: bool,
}

impl Step {
    fn left(&self) -> bool {
        !self.done && !self.skipped
    }

    fn words(&self) -> bool {
        self.exercise.is_none()
    }

    /// Has a clock that decides when it is over, or at least says how long it was.
    pub fn timed(&self) -> bool {
        self.count == Count::Time
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Phase {
    /// Doing it, or about to.
    Do,
    /// Getting into place.
    Ready {
        from: i64,
        until: i64,
    },
    /// The clock of a set runs.
    Clock {
        from: i64,
    },
    Rest {
        from: i64,
        until: i64,
    },
}

/// How a row was when the workout began, to tell what was changed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Was {
    pub group: usize,
    pub row: Option<Id>,
    pub exercise: Option<Id>,
    pub sets: usize,
    /// `Run::how`.
    #[serde(default)]
    pub how: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Run {
    /// Its id once it is in the log.
    pub id: Id,
    /// None: without a workout.
    pub workout: Option<Id>,
    /// Only a clock: nothing to log.
    pub timer: bool,
    pub title: String,
    pub day: String,
    pub started: i64,
    pub parts: Vec<Part>,
    pub steps: Vec<Step>,
    /// None: nothing left to do.
    pub at: Option<usize>,
    pub phase: Phase,
    /// The set done last, and when.
    pub last: Option<(usize, i64)>,
    /// The first side is done, for this long.
    pub side: Option<f64>,
    pub paused: Option<i64>,
    pub was: Vec<Was>,
}

/// A clock to show: from, until (None: it counts up), and a time worth a sound on the way.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Clock {
    pub kind: &'static str,
    pub from: i64,
    pub until: Option<i64>,
    pub mark: Option<i64>,
}

/// Something that will happen by itself: go | mark | stop | end.
#[derive(Debug, Clone, PartialEq)]
pub struct Alarm {
    pub at: i64,
    pub kind: &'static str,
    /// What is next then.
    pub title: String,
}

#[derive(Clone, Copy, PartialEq)]
enum Event {
    Ready,
    Clock,
    Rest,
    PartEnd(usize),
}

/// What a set begins with: as last time, or what to aim for.
fn first(r: &PlanRow, set: usize, aim: Option<Aim>) -> Did {
    let was = r.last.get(set).or(r.last.last()).copied();
    let mut d = Did {
        weight: was.map_or(r.weight, |w| w.weight),
        ..Did::default()
    };
    let from = was
        .and_then(|w| w.amount(r.count))
        .or(aim.and_then(|a| a.start()));
    // a clock with an end has that, whatever it was before
    let set = match aim.and_then(|a| a.exact()) {
        Some(x) if r.count == Count::Time => Some(x),
        _ => from,
    };
    d.set_amount(r.count, set);
    d
}

fn step(r: &PlanRow, part: usize, group: usize, set: usize, of: usize) -> Step {
    let aim = aim::at(&r.aims, set);
    Step {
        part,
        group,
        row: r.id.clone(),
        exercise: r.exercise.clone(),
        title: r.title.clone(),
        note: r.note.clone(),
        variant: r.variant.clone(),
        count: r.count,
        sides: r.sides,
        aim,
        nr: set + 1,
        of,
        rest: 0,
        did: first(r, set, aim),
        done: false,
        skipped: false,
        warm: false,
    }
}

/// The rest after a set done set by set.
fn row_rest(r: &PlanRow, set: usize, rests: &Rests) -> i64 {
    match (r.rest, &r.exercise) {
        (Some(s), _) => s,
        (None, None) => 0,
        (None, Some(_)) => aim::rest_after(r.count, aim::at(&r.aims, set), rests),
    }
}

/// What was aimed for, set by set; once when it is the same in all of them.
pub fn aims_of(steps: &[&Step]) -> Vec<Aim> {
    let mut v: Vec<Aim> = steps.iter().filter_map(|s| s.aim).collect();
    if v.iter().all(|a| Some(a) == v.first()) {
        v.truncate(1);
    }
    v
}

impl Run {
    pub fn new(
        id: Id,
        workout: Option<Id>,
        title: String,
        day: String,
        parts: &[PlanPart],
        rests: &Rests,
        now: i64,
    ) -> Run {
        let mut run = Run {
            id,
            workout,
            timer: false,
            title,
            day,
            started: now,
            parts: vec![],
            steps: vec![],
            at: None,
            phase: Phase::Do,
            last: None,
            side: None,
            paused: None,
            was: vec![],
        };
        for p in parts {
            run.add_part(p, rests);
        }
        run.at = run.next_after(None);
        run
    }

    fn add_part(&mut self, p: &PlanPart, rests: &Rests) {
        let at = self.parts.len();
        self.parts.push(Part {
            name: p.name.clone(),
            mode: p.mode,
            rounds: p.rounds.max((p.mode != Mode::Rounds) as usize),
            seconds: p.seconds,
            flow: p.flow,
            started: None,
        });
        let group = self.next_group();
        for (j, r) in p.rows.iter().enumerate() {
            self.was.push(Was {
                group: group + j,
                row: r.id.clone(),
                exercise: r.exercise.clone(),
                sets: r.sets.max(1),
                how: None,
            });
        }
        let rows = p.rows.len();
        self.add_steps(p, at, group, rests);
        for g in group..group + rows {
            let how = self.how(g);
            if let Some(w) = self.was.iter_mut().find(|w| w.group == g) {
                w.how = Some(how);
            }
        }
    }

    fn add_steps(&mut self, p: &PlanPart, at: usize, group: usize, rests: &Rests) {
        if p.mode == Mode::Sets {
            for (j, r) in p.rows.iter().enumerate() {
                let sets = if r.exercise.is_none() {
                    1
                } else {
                    r.sets.max(1)
                };
                for k in 0..sets {
                    self.steps.push(Step {
                        rest: row_rest(r, k, rests),
                        ..step(r, at, group + j, k, sets)
                    });
                }
            }
            return;
        }
        let open = self.parts[at].open();
        let rounds = if open { 1 } else { p.rounds.max(1) };
        for k in 0..rounds {
            for (j, r) in p.rows.iter().enumerate() {
                let last = j + 1 == p.rows.len();
                self.steps.push(Step {
                    rest: match p.mode {
                        Mode::Rounds if last => p.rest.unwrap_or(ROUND_REST),
                        Mode::Rounds => r.rest.unwrap_or(0),
                        _ => 0,
                    },
                    ..step(r, at, group + j, k, if open { 0 } else { rounds })
                });
            }
        }
    }

    fn next_group(&self) -> usize {
        self.steps.iter().map(|s| s.group + 1).max().unwrap_or(0)
    }

    /// The first set left after one, or before it when there is none.
    fn next_after(&self, i: Option<usize>) -> Option<usize> {
        let from = i.map_or(0, |i| i + 1);
        (from..self.steps.len())
            .chain(0..from.min(self.steps.len()))
            .find(|j| self.steps[*j].left())
    }

    pub fn now(&self) -> Option<&Step> {
        self.steps.get(self.at?)
    }

    fn part(&self) -> Option<&Part> {
        self.parts.get(self.now()?.part)
    }

    /// The part's own clock has to be started first.
    pub fn starts_part(&self) -> bool {
        self.part()
            .is_some_and(|p| p.timed() && p.started.is_none())
    }

    // ------------------------------------------------------------ the clocks

    fn event(&self) -> Option<(i64, Event)> {
        let phase = match self.phase {
            Phase::Do => None,
            Phase::Ready { until, .. } => Some((until, Event::Ready)),
            Phase::Rest { until, .. } => Some((until, Event::Rest)),
            Phase::Clock { from } => self
                .now()
                .filter(|s| s.timed())
                .and_then(|s| s.aim?.hi)
                .map(|h| (from + (h * 1000.0) as i64, Event::Clock)),
        };
        let part = self.now().and_then(|s| {
            let p = &self.parts[s.part];
            (p.mode == Mode::Amrap)
                .then(|| Some((p.started? + p.seconds * 1000, Event::PartEnd(s.part))))
                .flatten()
        });
        // at the same moment the set comes first
        match (phase, part) {
            (Some(a), Some(b)) => Some(if b.0 < a.0 { b } else { a }),
            (a, b) => a.or(b),
        }
    }

    fn happen(&mut self, at: i64, e: Event) {
        match e {
            Event::Ready => self.phase = Phase::Clock { from: at },
            Event::Clock => {
                let s = self.now().and_then(|s| s.aim?.hi).unwrap_or(0.0);
                self.held(s, at);
            }
            Event::Rest => self.begin(at, true),
            Event::PartEnd(p) => {
                let mut last = None;
                for (i, s) in self.steps.iter_mut().enumerate() {
                    if s.part == p {
                        last = Some(i);
                        s.skipped |= !s.done;
                    }
                }
                self.side = None;
                self.at = self.next_after(last);
                self.phase = Phase::Do;
            }
        }
    }

    /// Lets happen what has had its time. Whether anything did.
    pub fn tick(&mut self, now: i64) -> bool {
        let mut any = false;
        while self.paused.is_none()
            && let Some((at, e)) = self.event().filter(|(at, _)| *at <= now)
        {
            self.happen(at, e);
            any = true;
        }
        any
    }

    /// The set now showing begins: by itself when the part flows and it has a clock.
    fn begin(&mut self, at: i64, rested: bool) {
        self.phase = Phase::Do;
        let Some(s) = self.now() else { return };
        let same = self.last.is_some_and(|(l, _)| self.steps[l].part == s.part);
        if s.timed() && self.parts[s.part].flow && same {
            self.phase = if rested {
                Phase::Clock { from: at }
            } else {
                Phase::Ready {
                    from: at,
                    until: at + LEAD * 1000,
                }
            };
        }
    }

    /// The clock was stopped, or came to its end, after so long.
    fn held(&mut self, seconds: f64, at: i64) {
        let Some(i) = self.at else { return };
        if self.steps[i].sides && self.side.is_none() {
            self.side = Some(seconds);
            self.phase = Phase::Ready {
                from: at,
                until: at + LEAD * 1000,
            };
            return;
        }
        // both sides: what both of them managed
        let s = self.side.take().map_or(seconds, |a| a.min(seconds));
        self.steps[i].did.seconds = Some(s);
        self.complete(at);
    }

    fn complete(&mut self, at: i64) {
        let Some(i) = self.at else { return };
        self.side = None;
        self.steps[i].done = true;
        self.steps[i].skipped = false;
        self.last = Some((i, at));
        self.pass_on(i);
        let part = self.steps[i].part;
        let round_over = self.steps[i].part != self.steps.get(i + 1).map_or(usize::MAX, |s| s.part)
            || self.steps[i + 1].nr != self.steps[i].nr;
        if self.parts[part].open() && round_over {
            self.one_more_round(part);
        }
        self.at = self.next_after(Some(i));
        let Some(next) = self.now() else {
            self.phase = Phase::Do;
            return;
        };
        let until = match (self.parts[part].mode, self.parts[part].started) {
            (Mode::Every, Some(from)) if round_over && next.part == part => {
                from + self.steps[i].nr as i64 * self.parts[part].seconds * 1000
            }
            _ => at + self.steps[i].rest * 1000,
        };
        if until > at {
            self.phase = Phase::Rest { from: at, until };
        } else {
            self.begin(at, false);
        }
        self.forget();
    }

    /// Rounds without an end, of a clock: what is long done isn't kept.
    fn forget(&mut self) {
        let Some(at) = self.at.filter(|at| self.timer && *at > 50) else {
            return;
        };
        let n = at - 1;
        self.steps.drain(..n);
        self.at = Some(at - n);
        self.last = self.last.and_then(|(i, t)| Some((i.checked_sub(n)?, t)));
    }

    /// The weight just used is what the next sets begin with.
    fn pass_on(&mut self, i: usize) {
        let (group, did, count) = (self.steps[i].group, self.steps[i].did, self.steps[i].count);
        for s in self.steps.iter_mut().skip(i + 1) {
            if s.group == group && s.left() {
                s.did.weight = did.weight;
                if s.did.amount(count).is_none() {
                    s.did.set_amount(count, did.amount(count));
                }
            }
        }
    }

    fn one_more_round(&mut self, part: usize) {
        let Some(end) = self.steps.iter().rposition(|s| s.part == part) else {
            return;
        };
        let nr = self.steps[end].nr;
        let round: Vec<Step> = self
            .steps
            .iter()
            .filter(|s| s.part == part && s.nr == nr)
            .map(|s| Step {
                nr: nr + 1,
                done: false,
                skipped: false,
                ..s.clone()
            })
            .collect();
        self.steps.splice(end + 1..end + 1, round);
    }

    // ------------------------------------------------------------ what one does

    /// "Klart": the set is done, as it says; a clock that runs is stopped.
    pub fn done(&mut self, now: i64) {
        self.resume(now);
        self.tick(now);
        match self.phase {
            Phase::Clock { from } => {
                let s = ((now - from) as f64 / 1000.0).round().max(1.0);
                let distance = self.now().is_some_and(|s| s.count == Count::Distance);
                match (distance, self.at) {
                    // how long it took is not all there is to it
                    (true, Some(i)) => {
                        self.steps[i].did.seconds = Some(s);
                        self.complete(now);
                    }
                    _ => self.held(s, now),
                }
            }
            _ if self.at.is_some() => self.complete(now),
            _ => {}
        }
    }

    /// "Starta klockan": the part's, or the set's after a few seconds to get into place;
    /// then at once.
    pub fn clock(&mut self, now: i64) {
        self.resume(now);
        self.tick(now);
        if self.starts_part()
            && let Some(p) = self.now().map(|s| s.part)
        {
            self.parts[p].started = Some(now);
            if !self.now().is_some_and(Step::timed) {
                self.phase = Phase::Do;
                return;
            }
        }
        let Some(s) = self.now() else { return };
        self.phase = match self.phase {
            Phase::Ready { .. } => Phase::Clock { from: now },
            _ if s.words() && !self.parts[s.part].flow => Phase::Clock { from: now },
            _ => Phase::Ready {
                from: now,
                until: now + LEAD * 1000,
            },
        };
    }

    /// Goes on before the rest is over.
    pub fn skip_rest(&mut self, now: i64) {
        self.resume(now);
        if matches!(self.phase, Phase::Rest { .. }) {
            self.begin(now, false);
        }
    }

    pub fn add_rest(&mut self, seconds: i64, now: i64) {
        self.tick(now);
        if let Phase::Rest { from, until } = self.phase {
            self.phase = Phase::Rest {
                from,
                until: until + seconds * 1000,
            };
            self.tick(self.paused.unwrap_or(now));
        }
    }

    /// Stops the clocks, or lets them go on from where they were.
    pub fn pause(&mut self, now: i64) {
        if self.paused.is_some() {
            self.resume(now);
        } else {
            self.tick(now);
            self.paused = Some(now);
        }
    }

    fn resume(&mut self, now: i64) {
        let Some(at) = self.paused.take() else { return };
        let by = (now - at).max(0);
        self.phase = match self.phase {
            Phase::Do => Phase::Do,
            Phase::Ready { from, until } => Phase::Ready {
                from: from + by,
                until: until + by,
            },
            Phase::Clock { from } => Phase::Clock { from: from + by },
            Phase::Rest { from, until } => Phase::Rest {
                from: from + by,
                until: until + by,
            },
        };
        if let Some(p) = self.now().map(|s| s.part)
            && let Some(s) = &mut self.parts[p].started
        {
            *s += by;
        }
    }

    /// Goes to a set, also one that is done or skipped: to do it again.
    pub fn jump(&mut self, i: usize, now: i64) {
        self.resume(now);
        let Some(s) = self.steps.get_mut(i) else {
            return;
        };
        (s.done, s.skipped) = (false, false);
        self.at = Some(i);
        self.side = None;
        self.phase = Phase::Do;
    }

    /// Leaves out what is left of a row.
    pub fn skip(&mut self, group: usize, now: i64) {
        self.resume(now);
        let here = self.now().is_some_and(|s| s.group == group);
        let mut last = None;
        for (i, s) in self.steps.iter_mut().enumerate() {
            if s.group == group {
                s.skipped |= !s.done;
                last = Some(i);
            }
        }
        if here {
            self.side = None;
            self.at = self.next_after(last);
            self.phase = Phase::Do;
        }
    }

    /// Changes what a set says. The weight of one to do is that of those after it too.
    pub fn set(&mut self, i: usize, did: Did, warm: bool) {
        let Some(s) = self.steps.get_mut(i) else {
            return;
        };
        s.did = did;
        s.warm = warm;
        let (group, left) = (s.group, s.left());
        if left && !warm {
            for s in self.steps.iter_mut().skip(i + 1) {
                if s.group == group && s.left() {
                    s.did.weight = did.weight;
                }
            }
        }
    }

    fn number(&mut self, group: usize) {
        let mut mine: Vec<&mut Step> = self.steps.iter_mut().filter(|s| s.group == group).collect();
        let of = mine.len();
        for (k, s) in mine.iter_mut().enumerate() {
            (s.nr, s.of) = (k + 1, of);
        }
    }

    fn by_sets(&self, group: usize) -> bool {
        self.steps
            .iter()
            .find(|s| s.group == group)
            .is_some_and(|s| self.parts[s.part].mode == Mode::Sets)
    }

    /// One more set of a row done set by set.
    pub fn add_set(&mut self, group: usize) {
        let Some(end) = self.steps.iter().rposition(|s| s.group == group) else {
            return;
        };
        if !self.by_sets(group) || self.steps[end].words() {
            return;
        }
        let new = Step {
            done: false,
            skipped: false,
            warm: false,
            ..self.steps[end].clone()
        };
        self.insert(end + 1, vec![new]);
        self.number(group);
        if self.at.is_none() {
            self.at = self.next_after(None);
        }
    }

    fn insert(&mut self, i: usize, steps: Vec<Step>) {
        let n = steps.len();
        self.steps.splice(i..i, steps);
        let moved = |x: usize| if x >= i { x + n } else { x };
        self.at = self.at.map(moved);
        self.last = self.last.map(|(x, t)| (moved(x), t));
    }

    /// One set less, the last that isn't done.
    pub fn drop_set(&mut self, group: usize) {
        let mine = self.steps.iter().filter(|s| s.group == group).count();
        let Some(i) = self
            .steps
            .iter()
            .rposition(|s| s.group == group && !s.done)
            .filter(|_| mine > 1 && self.by_sets(group))
        else {
            return;
        };
        self.steps.remove(i);
        self.last = self.last.map(|(x, t)| (if x > i { x - 1 } else { x }, t));
        self.at = match self.at {
            Some(a) if a == i => {
                self.phase = Phase::Do;
                self.side = None;
                self.next_after(i.checked_sub(1))
            }
            Some(a) if a > i => Some(a - 1),
            a => a,
        };
        self.number(group);
    }

    /// What is counted, what to aim for and how a row is done, in a line that tells one from
    /// another.
    pub fn how(&self, group: usize) -> String {
        let mine: Vec<&Step> = self.steps.iter().filter(|s| s.group == group).collect();
        let Some(s) = mine.last() else {
            return String::new();
        };
        let rest = if self.by_sets(group) { s.rest } else { 0 };
        let variant = s.variant.as_deref().unwrap_or("");
        let aims = aim::write(&aims_of(&mine));
        format!(
            "{} {aims} {rest} {} {variant} {}",
            s.count.key(),
            s.sides,
            s.note
        )
    }

    /// Another exercise, or the same one done in another way, for what is left of a row. What
    /// is left becomes a row of its own when it can't be told together with what is done.
    /// Returns the row it is in then.
    pub fn swap(&mut self, group: usize, r: &PlanRow, rests: &Rests, now: i64) -> usize {
        self.resume(now);
        let was = self.steps.iter().rev().find(|s| s.group == group);
        let same = was.is_some_and(|s| s.exercise == r.exercise);
        let alike = same && was.is_some_and(|s| s.count == r.count);
        let done = self
            .steps
            .iter()
            .filter(|s| s.group == group && s.done)
            .count();
        let to = if done > 0 && !alike {
            self.next_group()
        } else {
            group
        };
        let sets = self.by_sets(group);
        let first = if to == group { done } else { 0 };
        let mut k = first;
        for s in self.steps.iter_mut() {
            if s.group == group && !s.done {
                let weight = s.did.weight.filter(|_| same);
                *s = Step {
                    rest: if sets { row_rest(r, k, rests) } else { s.rest },
                    row: s.row.clone(),
                    skipped: false,
                    ..step(r, s.part, to, k, s.of)
                };
                // the weight one has on today stays
                s.did.weight = weight.or(s.did.weight);
                if !sets {
                    s.nr = k + 1;
                }
                k += 1;
            }
        }
        if sets {
            self.number(group);
            self.number(to);
        }
        if self.at.is_none() {
            // a row that had been skipped is there to do again
            self.at = self.next_after(None);
        }
        if self.now().is_some_and(|s| s.group == to) {
            self.side = None;
            self.phase = Phase::Do;
        }
        to
    }

    /// A row done set by set gets this many sets, but never fewer than are done.
    pub fn set_sets(&mut self, group: usize, sets: usize) {
        let mine = |r: &Run| r.steps.iter().filter(|s| s.group == group).count();
        while mine(self) < sets.min(100) && mine(self) > 0 {
            let was = mine(self);
            self.add_set(group);
            if mine(self) == was {
                return;
            }
        }
        while mine(self) > sets.max(1) {
            let was = mine(self);
            self.drop_set(group);
            if mine(self) == was {
                return;
            }
        }
    }

    /// Another exercise, last, and done as `r` says.
    pub fn add(&mut self, r: &PlanRow, rests: &Rests) {
        if self.parts.last().is_none_or(|p| p.mode != Mode::Sets) {
            self.parts.push(Part {
                name: String::new(),
                mode: Mode::Sets,
                rounds: 1,
                seconds: 0,
                flow: false,
                started: None,
            });
        }
        let (part, group, sets) = (self.parts.len() - 1, self.next_group(), r.sets.max(1));
        for k in 0..sets {
            self.steps.push(Step {
                rest: row_rest(r, k, rests),
                ..step(r, part, group, k, sets)
            });
        }
        if self.at.is_none() {
            self.at = self.next_after(None);
            self.phase = Phase::Do;
        }
    }

    /// Whether a row is done as when it began.
    pub fn as_begun(&self, group: usize) -> bool {
        self.was
            .iter()
            .find(|w| w.group == group)
            .is_some_and(|w| w.how.as_ref().is_none_or(|h| *h == self.how(group)))
    }

    /// Whether the rows are others than when it began: another exercise, done in another way,
    /// more sets, fewer, or something added.
    pub fn changed(&self) -> bool {
        let added = self
            .steps
            .iter()
            .any(|s| !self.was.iter().any(|w| w.group == s.group));
        added
            || self.was.iter().any(|w| {
                let mine: Vec<&Step> = self.steps.iter().filter(|s| s.group == w.group).collect();
                mine.first().is_some_and(|s| s.exercise != w.exercise)
                    || (!mine.is_empty() && !self.as_begun(w.group))
                    || (self.by_sets(w.group) && w.exercise.is_some() && mine.len() != w.sets)
            })
    }

    // ------------------------------------------------------------ to show

    /// The clock of the set, the rest or the wait.
    pub fn shown_clock(&self) -> Option<Clock> {
        let ms = |s: f64| (s * 1000.0) as i64;
        match self.phase {
            Phase::Do => None,
            Phase::Ready { from, until } => Some(Clock {
                kind: "ready",
                from,
                until: Some(until),
                mark: None,
            }),
            Phase::Rest { from, until } => Some(Clock {
                kind: "rest",
                from,
                until: Some(until),
                mark: None,
            }),
            Phase::Clock { from } => {
                let s = self.now()?;
                let aim = s.aim.filter(|_| s.timed());
                Some(Clock {
                    kind: if aim.is_some_and(|a| a.exact().is_some()) {
                        "down"
                    } else {
                        "up"
                    },
                    from,
                    until: aim.and_then(|a| a.hi).map(|h| from + ms(h)),
                    mark: aim
                        .filter(|a| a.exact().is_none() && a.lo > 0.0)
                        .map(|a| from + ms(a.lo)),
                })
            }
        }
    }

    /// The clock of the part: how long is left of it, or when the next round begins.
    pub fn part_clock(&self) -> Option<Clock> {
        let p = self.part()?;
        let from = p.started?;
        let every = p.seconds * 1000;
        match p.mode {
            Mode::Amrap => Some(Clock {
                kind: "part",
                from,
                until: Some(from + every),
                mark: None,
            }),
            Mode::Every => {
                let k = self.now()?.nr as i64;
                Some(Clock {
                    kind: "round",
                    from: from + (k - 1) * every,
                    until: Some(from + k * every),
                    mark: None,
                })
            }
            _ => None,
        }
    }

    /// "set 2 av 3"; nothing for the only one.
    pub fn which(&self, s: &Step) -> String {
        if s.of == 1 {
            return String::new();
        }
        let round = self.parts[s.part].mode != Mode::Sets;
        let what = if round {
            say("varv", "round")
        } else {
            say("set", "set")
        };
        match s.of {
            0 => format!("{what} {}", s.nr),
            of => format!("{what} {} {} {of}", s.nr, say("av", "of")),
        }
    }

    /// "Bänkpress, set 2 av 3".
    fn name(&self, s: &Step) -> String {
        match self.which(s) {
            w if w.is_empty() => s.title.clone(),
            w => format!("{}, {w}", s.title),
        }
    }

    /// How it is now, and then after each thing that happens by itself, at most so many: each
    /// with when the next one comes.
    pub fn ahead(&self, now: i64, most: usize) -> Vec<(Run, Option<i64>)> {
        let mut out: Vec<(Run, Option<i64>)> = vec![];
        let mut run = self.clone();
        if self.paused.is_some() {
            return vec![(run, None)];
        }
        run.tick(now);
        while out.len() < most {
            let next = run.event();
            // what takes no time isn't seen
            if next.is_none() || out.last().is_none_or(|l| l.1 != next.map(|n| n.0)) {
                out.push((run.clone(), next.map(|n| n.0)));
            }
            let Some((at, e)) = next else { break };
            run.happen(at, e);
        }
        out
    }

    /// What will happen by itself from now on, until one has to do something.
    pub fn alarms(&self, now: i64) -> Vec<Alarm> {
        let mut out = vec![];
        if self.paused.is_some() {
            return out;
        }
        let mut run = self.clone();
        run.tick(now);
        while out.len() < MAX_ALARMS {
            if let Some(at) = run.shown_clock().and_then(|c| c.mark).filter(|m| *m > now) {
                out.push(Alarm {
                    at,
                    kind: "mark",
                    title: run.now().map(|s| s.title.clone()).unwrap_or_default(),
                });
            }
            let Some((at, e)) = run.event() else { break };
            run.happen(at, e);
            let kind = match e {
                _ if run.at.is_none() => "end",
                Event::Ready | Event::Rest => "go",
                Event::Clock => "stop",
                Event::PartEnd(_) => "end",
            };
            let title = run.now().map(|s| run.name(s)).unwrap_or_default();
            // two that come together are one: the one that says more
            match out.last_mut() {
                Some(l) if l.at == at => *l = Alarm { at, kind, title },
                _ => out.push(Alarm { at, kind, title }),
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::super::aim::{RESTS, read};
    use super::*;

    fn row(title: &str, sets: usize, aim: &str) -> PlanRow {
        PlanRow {
            id: Some(format!("row-{title}")),
            exercise: Some(title.into()),
            title: title.into(),
            sets,
            aims: read(aim, Count::Reps).unwrap(),
            ..PlanRow::default()
        }
    }
    fn hold(title: &str, sets: usize, aim: &str) -> PlanRow {
        PlanRow {
            count: Count::Time,
            aims: read(aim, Count::Time).unwrap(),
            ..row(title, sets, "")
        }
    }
    fn words(title: &str, aim: &str) -> PlanRow {
        PlanRow {
            id: None,
            exercise: None,
            count: if aim.is_empty() {
                Count::Reps
            } else {
                Count::Time
            },
            ..hold(title, 1, aim)
        }
    }
    fn part(mode: Mode, rows: Vec<PlanRow>) -> PlanPart {
        PlanPart {
            mode,
            rows,
            rounds: 1,
            ..PlanPart::default()
        }
    }
    fn run(parts: &[PlanPart]) -> Run {
        Run::new(
            "s".into(),
            None,
            "Pass".into(),
            "2026-12-26".into(),
            parts,
            &RESTS,
            0,
        )
    }
    fn now(r: &Run) -> (String, usize, usize) {
        r.now()
            .map_or(("-".into(), 0, 0), |s| (s.title.clone(), s.nr, s.of))
    }
    /// Seconds, as the clock has them.
    fn s(n: i64) -> i64 {
        n * 1000
    }

    #[test]
    fn set_by_set_with_the_rest_that_the_reps_ask_for() {
        let mut r = run(&[
            part(Mode::Sets, vec![words("Hoppa rep", "")]),
            part(
                Mode::Sets,
                vec![row("Pull", 2, "4-7"), row("Row", 1, "8-12")],
            ),
        ]);
        assert_eq!(now(&r), ("Hoppa rep".into(), 1, 1));
        r.done(s(10));
        // no rest after words
        assert_eq!((now(&r), r.phase), (("Pull".into(), 1, 2), Phase::Do));
        r.done(s(20));
        assert_eq!(
            r.phase,
            Phase::Rest {
                from: s(20),
                until: s(140)
            }
        );
        assert_eq!(now(&r), ("Pull".into(), 2, 2));
        r.add_rest(-15, s(30));
        assert!(!r.tick(s(124)));
        assert!(r.tick(s(125)));
        assert_eq!(r.phase, Phase::Do);
        r.done(s(150));
        r.skip_rest(s(151));
        r.done(s(160));
        // the last set has nothing after it to rest for
        assert_eq!((r.at, r.phase), (None, Phase::Do));
        assert!(!r.changed());
    }

    #[test]
    fn what_was_done_last_time_is_filled_in() {
        let last = |reps, weight| Did {
            reps: Some(reps),
            weight: Some(weight),
            ..Did::default()
        };
        let mut r = run(&[part(
            Mode::Sets,
            vec![
                PlanRow {
                    last: vec![last(8.0, 60.0), last(7.0, 60.0)],
                    ..row("Bench", 3, "8-12")
                },
                PlanRow {
                    weight: Some(20.0),
                    ..row("New", 1, "4-7")
                },
            ],
        )]);
        let did: Vec<_> = r.steps.iter().map(|x| (x.did.reps, x.did.weight)).collect();
        assert_eq!(
            did,
            [
                (Some(8.0), Some(60.0)),
                (Some(7.0), Some(60.0)),
                (Some(7.0), Some(60.0)),
                (Some(4.0), Some(20.0))
            ]
        );
        // a new weight goes on to the sets after it
        r.set(0, last(6.0, 62.5), false);
        assert_eq!(r.steps[2].did, last(7.0, 62.5));
        assert_eq!(r.steps[3].did.weight, Some(20.0));
        r.done(s(5));
        // correcting what is done changes nothing else
        r.set(0, last(5.0, 60.0), false);
        assert_eq!(r.steps[1].did, last(7.0, 62.5));
    }

    #[test]
    fn a_hold_counts_up_and_says_when_it_is_enough() {
        let mut r = run(&[part(Mode::Sets, vec![hold("Lever", 2, "10-30")])]);
        r.clock(0);
        assert_eq!(r.shown_clock().unwrap().kind, "ready");
        assert_eq!(
            r.alarms(0)
                .iter()
                .map(|a| (a.at / 1000, a.kind))
                .collect::<Vec<_>>(),
            [(5, "go"), (15, "mark"), (35, "stop"), (125, "go")]
        );
        r.tick(s(6));
        let c = r.shown_clock().unwrap();
        assert_eq!(
            (c.kind, c.from, c.until, c.mark),
            ("up", s(5), Some(s(35)), Some(s(15)))
        );
        // let go after 23 s
        r.done(s(28));
        assert_eq!(r.steps[0].did.seconds, Some(23.0));
        assert_eq!(
            r.phase,
            Phase::Rest {
                from: s(28),
                until: s(118)
            }
        );
        // the second is held to the end, and the phone looked at much later
        r.skip_rest(s(40));
        r.clock(s(40));
        r.clock(s(42)); // in place already
        r.tick(s(500));
        assert_eq!(r.steps[1].did.seconds, Some(30.0));
        assert_eq!((r.at, r.last), (None, Some((1, s(72)))));
    }

    #[test]
    fn a_clock_with_one_time_counts_down() {
        let mut r = run(&[part(Mode::Sets, vec![words("Flow", "5 min")])]);
        r.clock(0);
        let c = r.shown_clock().unwrap();
        // words need no time to get into place
        assert_eq!((c.kind, c.until), ("down", Some(s(300))));
        assert_eq!(r.alarms(s(1)).len(), 1);
        assert_eq!(r.alarms(s(1))[0].kind, "end");
    }

    #[test]
    fn one_side_and_then_the_other() {
        let mut r = run(&[part(
            Mode::Sets,
            vec![PlanRow {
                sides: true,
                ..hold("Side plank", 1, "30")
            }],
        )]);
        r.clock(0);
        r.tick(s(36));
        // changing sides
        assert_eq!(
            (r.side, r.phase),
            (
                Some(30.0),
                Phase::Ready {
                    from: s(35),
                    until: s(40)
                }
            )
        );
        r.tick(s(41));
        r.done(s(62));
        assert_eq!(r.steps[0].did.seconds, Some(22.0));
        assert_eq!(r.at, None);
    }

    #[test]
    fn rounds_go_around() {
        let mut r = run(&[PlanPart {
            rounds: 2,
            rest: Some(30),
            ..part(Mode::Rounds, vec![row("A", 1, "10"), row("B", 1, "10")])
        }]);
        let mut seen = vec![];
        let mut t = 0;
        while r.at.is_some() {
            seen.push((now(&r), matches!(r.phase, Phase::Do)));
            t += 100;
            r.done(s(t));
            t += 40;
            r.tick(s(t));
        }
        assert_eq!(
            seen.iter().map(|x| (&*x.0.0, x.0.1)).collect::<Vec<_>>(),
            [("A", 1), ("B", 1), ("A", 2), ("B", 2)]
        );
        assert!(!r.changed());
    }

    #[test]
    fn intervals_go_on_by_themselves() {
        let mut r = run(&[PlanPart {
            rounds: 3,
            rest: Some(10),
            flow: true,
            ..part(Mode::Rounds, vec![words("Intervall", "20 s")])
        }]);
        r.clock(0);
        // 5 to get ready, 20 on and 10 off, and no rest after the last
        assert_eq!(
            r.alarms(0)
                .iter()
                .map(|a| (a.at / 1000, a.kind))
                .collect::<Vec<_>>(),
            [
                (5, "go"),
                (25, "stop"),
                (35, "go"),
                (55, "stop"),
                (65, "go"),
                (85, "end")
            ]
        );
        assert_eq!(r.alarms(0)[1].title, "Intervall, varv 2 av 3");
        r.tick(s(85));
        assert_eq!(r.at, None);
        assert!(r.steps.iter().all(|x| x.did.seconds == Some(20.0)));
    }

    #[test]
    fn as_many_rounds_as_there_is_time_for() {
        let mut r = run(&[
            PlanPart {
                seconds: 60,
                ..part(Mode::Amrap, vec![row("A", 1, "5"), row("B", 1, "10")])
            },
            part(Mode::Sets, vec![row("C", 1, "8")]),
        ]);
        assert!(r.starts_part());
        r.clock(0);
        assert!(!r.starts_part());
        for t in [10, 20, 30, 40, 50] {
            r.done(s(t));
        }
        // two rounds and one of the third; and then the time is up
        assert_eq!(now(&r), ("B".into(), 3, 0));
        assert_eq!(r.part_clock().unwrap().until, Some(s(60)));
        assert_eq!(r.alarms(s(50))[0].kind, "end");
        assert!(r.tick(s(61)));
        assert_eq!(now(&r), ("C".into(), 1, 1));
        assert_eq!(r.steps.iter().filter(|x| x.done).count(), 5);
        assert_eq!(r.steps.iter().filter(|x| x.skipped).count(), 1);
    }

    #[test]
    fn a_round_every_minute() {
        let mut r = run(&[PlanPart {
            rounds: 3,
            seconds: 60,
            ..part(Mode::Every, vec![row("Swing", 1, "15")])
        }]);
        r.clock(0);
        r.done(s(40));
        assert_eq!(
            r.phase,
            Phase::Rest {
                from: s(40),
                until: s(60)
            }
        );
        r.tick(s(60));
        // took longer than there was: straight on
        r.done(s(125));
        assert_eq!((now(&r).1, r.phase), (3, Phase::Do));
        r.done(s(150));
        assert_eq!(r.at, None);
    }

    #[test]
    fn a_pause_moves_the_clocks() {
        let mut r = run(&[part(Mode::Sets, vec![row("A", 2, "8")])]);
        r.done(0);
        r.pause(s(30));
        assert!(!r.tick(s(500)));
        assert!(r.alarms(s(500)).is_empty());
        r.pause(s(500));
        assert_eq!(
            r.phase,
            Phase::Rest {
                from: s(470),
                until: s(560)
            }
        );
    }

    #[test]
    fn plans_change() {
        let mut r = run(&[part(Mode::Sets, vec![row("A", 2, "8"), row("B", 2, "8")])]);
        r.done(s(1));
        r.skip_rest(s(2));
        // the exercise after it first
        r.jump(2, s(2));
        r.done(s(3));
        r.skip_rest(s(3));
        assert_eq!(now(&r), ("B".into(), 2, 2));
        r.add_set(1);
        assert_eq!(now(&r), ("B".into(), 2, 3));
        r.drop_set(1);
        assert_eq!(now(&r), ("B".into(), 2, 2));
        assert!(!r.changed());
        // another one for what is left
        r.swap(1, &row("C", 1, "21+"), &RESTS, s(4));
        assert_eq!(now(&r), ("C".into(), 1, 1));
        assert!(r.changed());
        r.done(s(5));
        // and back to the one left before
        assert_eq!(now(&r), ("A".into(), 2, 2));
        assert_eq!(
            r.phase,
            Phase::Rest {
                from: s(5),
                until: s(35)
            }
        );
        r.skip(0, s(6));
        assert_eq!(r.at, None);
        r.add(&row("D", 1, "8"), &RESTS);
        assert_eq!(now(&r), ("D".into(), 1, 1));
        // the one done first, once more
        r.jump(0, s(7));
        assert_eq!((now(&r), r.steps[0].done), (("A".into(), 1, 2), false));
    }

    #[test]
    fn nothing_breaks_whatever_is_tapped() {
        let parts = [
            part(Mode::Sets, vec![words("W", "30 s"), row("A", 2, "4-7")]),
            PlanPart {
                rounds: 2,
                flow: true,
                ..part(Mode::Rounds, vec![hold("H", 1, "10"), row("B", 1, "max")])
            },
            PlanPart {
                seconds: 30,
                ..part(Mode::Amrap, vec![row("C", 1, "5")])
            },
            PlanPart {
                rounds: 2,
                seconds: 20,
                ..part(Mode::Every, vec![hold("I", 1, "5-10")])
            },
        ];
        // a small generator, so that it is the same every time
        let mut x: u64 = 7;
        let mut roll = |n: u64| {
            x = x
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (x >> 33) % n
        };
        for _ in 0..80 {
            let mut r = run(&parts);
            let mut t = 0;
            for _ in 0..60 {
                t += roll(25) as i64 * 1000;
                let (g, i) = (roll(8) as usize, roll(12) as usize);
                match roll(17) {
                    0..=3 => r.done(t),
                    4 | 5 => r.clock(t),
                    6 => r.skip_rest(t),
                    7 => r.add_rest(-15, t),
                    8 => r.pause(t),
                    9 => r.jump(i, t),
                    10 => r.skip(g, t),
                    11 => r.add_set(g),
                    12 => r.drop_set(g),
                    13 => r.set_sets(g, i),
                    14 => {
                        // the same exercise, held for a time
                        let title = r.steps.iter().find(|s| s.group == g);
                        let title = title.map_or(String::new(), |s| s.title.clone());
                        r.swap(g, &hold(&title, 2, "20-30"), &RESTS, t);
                    }
                    _ => {
                        r.swap(g, &row("X", 2, "8"), &RESTS, t);
                    }
                }
                r.tick(t);
                r.alarms(t);
                r.shown_clock();
                r.part_clock();
                if let Some(a) = r.at {
                    assert!(r.steps[a].left());
                } else {
                    assert!(r.steps.iter().all(|x| !x.left()));
                    assert_eq!(r.phase, Phase::Do);
                }
                // it is kept as text between every tap
                let text = serde_json::to_string(&r).unwrap();
                assert_eq!(serde_json::from_str::<Run>(&text).unwrap(), r);
            }
        }
    }
}
