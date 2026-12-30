//! Training: exercises, what to aim for in a set, how long to rest, and a workout while it
//! is done. Not in Food. The rules only; what is stored and shown is in `app::training`.
//!
//! What it takes to fit most ways to train (docs/ARCHITECTURE.md, "Träning"): a set is
//! counted in reps, time or distance, and any of them can have a weight; what to aim for is
//! a number, a range ("8–12"), open ("21+") or different for each set ("12/10/8"); a part of
//! a workout is done set by set, in rounds, as many rounds as there is time for, or a round
//! every so often.

pub mod aim;
pub mod burn;
pub mod far;
pub mod known;
pub mod reminder;
pub mod run;

use serde::{Deserialize, Serialize};

/// What is counted in a set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Count {
    #[default]
    Reps,
    /// Seconds.
    Time,
    /// Metres.
    Distance,
}

impl Count {
    pub fn key(self) -> &'static str {
        match self {
            Count::Reps => "reps",
            Count::Time => "time",
            Count::Distance => "distance",
        }
    }

    pub fn of(key: &str) -> Option<Count> {
        [Count::Reps, Count::Time, Count::Distance]
            .into_iter()
            .find(|c| c.key() == key)
    }
}

/// How a part of a workout is done.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// All sets of one exercise, then the next.
    #[default]
    Sets,
    /// One set of each, and around: supersets, circuits, intervals.
    Rounds,
    /// As many rounds as there is time for (AMRAP).
    Amrap,
    /// A new round every so often, resting what is left (EMOM).
    Every,
}

impl Mode {
    pub const ALL: [Mode; 4] = [Mode::Sets, Mode::Rounds, Mode::Amrap, Mode::Every];

    pub fn key(self) -> &'static str {
        match self {
            Mode::Sets => "sets",
            Mode::Rounds => "rounds",
            Mode::Amrap => "amrap",
            Mode::Every => "every",
        }
    }

    pub fn of(key: &str) -> Option<Mode> {
        Mode::ALL.into_iter().find(|m| m.key() == key)
    }
}

/// A set done, or as it was last time.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Did {
    pub reps: Option<f64>,
    pub seconds: Option<f64>,
    pub meters: Option<f64>,
    pub weight: Option<f64>,
}

impl Did {
    /// The one that is counted.
    pub fn amount(&self, count: Count) -> Option<f64> {
        match count {
            Count::Reps => self.reps,
            Count::Time => self.seconds,
            Count::Distance => self.meters,
        }
    }

    pub fn set_amount(&mut self, count: Count, v: Option<f64>) {
        match count {
            Count::Reps => self.reps = v,
            Count::Time => self.seconds = v,
            Count::Distance => self.meters = v,
        }
    }

    /// (weight, amount): the heaviest first, then the most.
    fn weighed(&self, count: Count) -> Option<(f64, f64)> {
        let a = self.amount(count).filter(|a| *a > 0.0)?;
        Some((self.weight.unwrap_or(0.0), a))
    }
}

/// The best set of some: the heaviest, and of those the one with the most.
pub fn best(count: Count, sets: &[Did]) -> Option<Did> {
    sets.iter()
        .filter(|s| s.weighed(count).is_some())
        .max_by(|a, b| {
            let (a, b) = (a.weighed(count).unwrap(), b.weighed(count).unwrap());
            a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1))
        })
        .copied()
}

/// Whether a set beats all before it: heavier than ever, or more than ever with a weight
/// one has had before. A first time is not a best, nor is a light set with many reps.
pub fn is_best(count: Count, before: &[Did], set: &Did) -> bool {
    let Some((w, a)) = set.weighed(count) else {
        return false;
    };
    let was: Vec<(f64, f64)> = before.iter().filter_map(|d| d.weighed(count)).collect();
    if was.is_empty() {
        return false;
    }
    let heavier = was.iter().all(|x| w > x.0);
    let had = was.iter().any(|x| x.0 == w);
    let most = was.iter().filter(|x| x.0 >= w).all(|x| a > x.1);
    heavier || (had && most)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lift(weight: f64, reps: f64) -> Did {
        Did {
            reps: Some(reps),
            weight: Some(weight),
            ..Did::default()
        }
    }

    #[test]
    fn the_best_is_the_heaviest_and_then_the_most() {
        let sets = [lift(60.0, 8.0), lift(62.5, 5.0), lift(62.5, 6.0)];
        assert_eq!(best(Count::Reps, &sets), Some(sets[2]));
        assert_eq!(best(Count::Time, &sets), None);
    }

    #[test]
    fn a_new_best_beats_what_was_done_before() {
        let was = [lift(60.0, 8.0), lift(62.5, 5.0)];
        let new = |w, r| is_best(Count::Reps, &was, &lift(w, r));
        assert!(new(65.0, 1.0)); // heavier than ever
        assert!(new(60.0, 9.0)); // more than ever at 60
        assert!(new(62.5, 6.0));
        assert!(!new(60.0, 8.0)); // the same again
        assert!(!new(20.0, 30.0)); // warming up
        assert!(!new(55.0, 9.0));
        // the first time there is nothing to beat
        assert!(!is_best(Count::Reps, &[], &lift(60.0, 8.0)));
        // without a weight it is the most that counts
        let hold = |s| Did {
            seconds: Some(s),
            ..Did::default()
        };
        assert!(is_best(Count::Time, &[hold(20.0)], &hold(25.0)));
        assert!(!is_best(Count::Time, &[hold(20.0)], &hold(20.0)));
        // the best of 60 kg is not beaten with fewer than was done with more
        let odd = [lift(60.0, 5.0), lift(70.0, 8.0)];
        assert!(!is_best(Count::Reps, &odd, &lift(60.0, 6.0)));
    }
}
