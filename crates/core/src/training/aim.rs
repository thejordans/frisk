//! What to aim for in a set, as it is written: "8", "8–12", "21+", "max", and "12/10/8" for
//! sets that differ. The same for time ("30–60 s", "1:30", "5 min") and distance ("400 m",
//! "2 km"). Kept as text in reps, seconds or metres: "8-12", "21+", "max", "12/10/8".

use serde::{Deserialize, Serialize};

use super::Count;
use crate::food::format::{js_number, lang};
use crate::food::parse::parse_number;

/// From `lo` to `hi`; without a `hi` it is open. "max" is open from nothing.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Aim {
    pub lo: f64,
    pub hi: Option<f64>,
}

impl Aim {
    /// One number and not a range.
    pub fn exact(&self) -> Option<f64> {
        self.hi.filter(|h| *h == self.lo)
    }

    /// What to begin with when there is nothing from before.
    pub fn start(&self) -> Option<f64> {
        Some(self.lo).filter(|l| *l > 0.0)
    }
}

/// The ranges offered to choose from, each with a rest of its own (`Rests`).
pub const RANGES: [&str; 5] = ["1-3", "4-7", "8-12", "13-20", "21+"];
/// The same for what is done for a time.
pub const TIME_RANGES: [&str; 5] = ["1-10", "10-30", "30-60", "60-120", "120+"];

/// Seconds to rest after a set.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rests {
    /// By `RANGES`: the fewer reps, the longer.
    pub reps: [i64; 5],
    /// By `TIME_RANGES`: a hold rests like the reps that take about as long.
    pub time: [i64; 5],
    /// However far it is.
    pub distance: i64,
}

pub const RESTS: Rests = Rests {
    reps: [180, 120, 90, 60, 30],
    time: [120, 90, 60, 30, 30],
    distance: 90,
};

impl Rests {
    /// Each with what it is counted in and its range, in the order of `list`.
    pub fn table(&self) -> Vec<(Count, &'static str, i64)> {
        let of = |count, ranges: [&'static str; 5], rests: [i64; 5]| {
            ranges
                .into_iter()
                .zip(rests)
                .map(move |(r, s)| (count, r, s))
        };
        of(Count::Reps, RANGES, self.reps)
            .chain(of(Count::Time, TIME_RANGES, self.time))
            .chain([(Count::Distance, "", self.distance)])
            .collect()
    }

    /// As they are kept.
    pub fn list(&self) -> Vec<i64> {
        self.table().into_iter().map(|t| t.2).collect()
    }

    /// What `list` gave; from before there were any by time, only those by reps.
    pub fn read(list: &[i64]) -> Option<Rests> {
        let five = |i: usize| list.get(i..i + 5)?.try_into().ok();
        match list.len() {
            5 => Some(Rests {
                reps: five(0)?,
                ..RESTS
            }),
            11 => Some(Rests {
                reps: five(0)?,
                time: five(5)?,
                distance: list[10],
            }),
            _ => None,
        }
    }
}

/// How long to rest after a set with this aim; without one like the middle of them.
pub fn rest_after(count: Count, aim: Option<Aim>, rests: &Rests) -> i64 {
    let top = aim.filter(|a| a.lo > 0.0).map(|a| a.hi.unwrap_or(a.lo));
    let at = |most: [f64; 4], none: usize| {
        top.map_or(none, |t| most.iter().position(|m| t <= *m).unwrap_or(4))
    };
    match count {
        Count::Reps => rests.reps[at([3.0, 7.0, 12.0, 20.0], 2)],
        Count::Time => rests.time[at([10.0, 30.0, 60.0, 120.0], 1)],
        Count::Distance => rests.distance,
    }
}

/// One number with its unit, in reps, seconds or metres. `unit`: what the other end of a
/// range said, for "1–2 min".
fn number(text: &str, count: Count, unit: Option<f64>) -> Option<(f64, Option<f64>)> {
    let t = text.trim().to_lowercase();
    if count == Count::Time
        && let Some((m, s)) = t.split_once(':')
    {
        let (m, s): (f64, f64) = (m.trim().parse().ok()?, s.trim().parse().ok()?);
        return (s < 60.0).then_some((m * 60.0 + s, None));
    }
    let end = t.find(|c: char| c.is_alphabetic()).unwrap_or(t.len());
    let n = parse_number(t[..end].trim())?;
    let said = match (count, t[end..].trim_end_matches('.').trim()) {
        (_, "") => None,
        (Count::Reps, "reps" | "rep" | "r") => Some(1.0),
        (Count::Time, "s" | "sek" | "sec" | "sekunder" | "seconds") => Some(1.0),
        (Count::Time, "m" | "min" | "minuter" | "minutes" | "minut" | "minute") => Some(60.0),
        (Count::Time, "h" | "tim" | "timme" | "timmar" | "hour" | "hours") => Some(3600.0),
        (Count::Distance, "m" | "meter" | "metres" | "meters") => Some(1.0),
        (Count::Distance, "km") => Some(1000.0),
        _ => return None,
    };
    Some((n * said.or(unit).unwrap_or(1.0), said))
}

fn one(text: &str, count: Count) -> Option<Aim> {
    let t = text.trim();
    if matches!(&*t.to_lowercase(), "max" | "amrap") {
        return Some(Aim { lo: 0.0, hi: None });
    }
    // "21+" and "30+ s"
    if let Some((a, b)) = t.split_once('+') {
        let (lo, _) = number(&format!("{a}{b}"), count, None)?;
        return (lo > 0.0).then_some(Aim { lo, hi: None });
    }
    if let Some((a, b)) = t.split_once(['-', '–']) {
        let (hi, unit) = number(b, count, None)?;
        let (lo, _) = number(a, count, unit)?;
        return (lo > 0.0 && hi >= lo).then_some(Aim { lo, hi: Some(hi) });
    }
    let (n, _) = number(t, count, None)?;
    (n > 0.0).then_some(Aim { lo: n, hi: Some(n) })
}

/// What is written, one for each set that differs. Nothing written is nothing to aim for;
/// `None` when it can't be read.
pub fn read(text: &str, count: Count) -> Option<Vec<Aim>> {
    if text.trim().is_empty() {
        return Some(vec![]);
    }
    let v: Vec<Aim> = text
        .split('/')
        .map(|t| one(t, count))
        .collect::<Option<_>>()?;
    let limit = if count == Count::Reps {
        1000.0
    } else {
        360_000.0
    };
    v.iter()
        .all(|a| a.lo <= limit && a.hi.is_none_or(|h| h <= limit))
        .then_some(v)
}

/// As it is kept.
pub fn write(aims: &[Aim]) -> String {
    aims.iter()
        .map(|a| match (a.lo, a.hi) {
            (lo, None) if lo <= 0.0 => "max".into(),
            (lo, None) => format!("{}+", js_number(lo)),
            (lo, Some(hi)) if lo == hi => js_number(lo),
            (lo, Some(hi)) => format!("{}-{}", js_number(lo), js_number(hi)),
        })
        .collect::<Vec<_>>()
        .join("/")
}

fn decimals(v: f64) -> String {
    let s = js_number((v * 100.0).round() / 100.0);
    match lang() {
        crate::food::format::Lang::Sv => s.replace('.', ","),
        crate::food::format::Lang::En => s,
    }
}

/// "45 s", "1:30", "5 min".
pub fn time_text(seconds: f64) -> String {
    let s = seconds.round() as i64;
    match s {
        s if s < 60 => format!("{s} s"),
        s if s >= 3600 => format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60),
        s if s % 60 == 0 => format!("{} min", s / 60),
        s => format!("{}:{:02}", s / 60, s % 60),
    }
}

/// "400 m", "2,5 km".
pub fn distance_text(meters: f64) -> String {
    if meters < 1000.0 {
        format!("{} m", decimals(meters.round()))
    } else {
        format!("{} km", decimals(meters / 1000.0))
    }
}

/// "8", "45 s", "400 m".
pub fn amount_text(v: f64, count: Count) -> String {
    match count {
        Count::Reps => decimals(v),
        Count::Time => time_text(v),
        Count::Distance => distance_text(v),
    }
}

/// To read: "8–12", "30–60 s", "1–2 min", "21+", "12/10/8".
pub fn show(aims: &[Aim], count: Count) -> String {
    let unit = |s: &str| s.split_once(' ').map(|(_, u)| u.to_string());
    let bare = |s: &str| s.split(' ').next().unwrap_or(s).to_string();
    aims.iter()
        .map(|a| match (a.lo, a.hi) {
            (lo, None) if lo <= 0.0 => "max".into(),
            (lo, None) => {
                let t = amount_text(lo, count);
                match unit(&t) {
                    Some(u) => format!("{}+ {u}", bare(&t)),
                    None => format!("{t}+"),
                }
            }
            (lo, Some(hi)) if lo == hi => amount_text(lo, count),
            (lo, Some(hi)) => {
                let (a, b) = (amount_text(lo, count), amount_text(hi, count));
                if unit(&a).is_some() && unit(&a) == unit(&b) {
                    format!("{}–{b}", bare(&a))
                } else if count == Count::Time && lo >= 30.0 && hi == 60.0 {
                    // "30–60 s" says more than "30 s–1 min"
                    format!("{}–60 s", bare(&a))
                } else {
                    format!("{a}–{b}")
                }
            }
        })
        .collect::<Vec<_>>()
        .join("/")
}

/// The aim for a set (0, 1 …): its own, or the last there is.
pub fn at(aims: &[Aim], set: usize) -> Option<Aim> {
    aims.get(set).or(aims.last()).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(text: &str, count: Count) -> String {
        read(text, count).map_or("?".into(), |a| show(&a, count))
    }
    fn kept(text: &str, count: Count) -> String {
        read(text, count).map_or("?".into(), |a| write(&a))
    }

    #[test]
    fn reads_reps_as_people_write_them() {
        for (typed, keep, show) in [
            ("8", "8", "8"),
            ("8-12", "8-12", "8–12"),
            (" 8 – 12 ", "8-12", "8–12"),
            ("21+", "21+", "21+"),
            ("max", "max", "max"),
            ("12/10/8", "12/10/8", "12/10/8"),
            ("5/3/1+", "5/3/1+", "5/3/1+"),
            ("8 reps", "8", "8"),
            ("", "", ""),
        ] {
            assert_eq!(kept(typed, Count::Reps), keep, "{typed}");
            assert_eq!(shown(typed, Count::Reps), show, "{typed}");
        }
        for bad in ["många", "0", "12-8", "8-", "-3", "8//10", "8 kg", "99999"] {
            assert_eq!(kept(bad, Count::Reps), "?", "{bad}");
        }
    }

    #[test]
    fn reads_time_and_distance() {
        for (typed, keep, show) in [
            ("30", "30", "30 s"),
            ("30-60", "30-60", "30–60 s"),
            ("30–60 sek", "30-60", "30–60 s"),
            ("10-30 sec", "10-30", "10–30 s"),
            ("1:30", "90", "1:30"),
            ("5 min", "300", "5 min"),
            ("1-2 min", "60-120", "1–2 min"),
            ("30 s-2 min", "30-120", "30 s–2 min"),
            ("30+ s", "30+", "30+ s"),
            ("1,5 min", "90", "1:30"),
        ] {
            assert_eq!(kept(typed, Count::Time), keep, "{typed}");
            assert_eq!(shown(typed, Count::Time), show, "{typed}");
        }
        assert_eq!(kept("1:75", Count::Time), "?");
        for (typed, keep, show) in [
            ("400 m", "400", "400 m"),
            ("400", "400", "400 m"),
            ("2,5 km", "2500", "2,5 km"),
            ("1-2 km", "1000-2000", "1–2 km"),
        ] {
            assert_eq!(kept(typed, Count::Distance), keep, "{typed}");
            assert_eq!(shown(typed, Count::Distance), show, "{typed}");
        }
    }

    #[test]
    fn what_is_kept_reads_the_same_again() {
        for t in ["8", "4-7", "21+", "max", "12/10/8-10/max"] {
            assert_eq!(kept(t, Count::Reps), t);
        }
    }

    #[test]
    fn the_fewer_reps_the_longer_the_rest() {
        let rest = |t: &str, c| rest_after(c, at(&read(t, c).unwrap(), 0), &RESTS);
        for (range, want) in RANGES.into_iter().zip(RESTS.reps) {
            assert_eq!(rest(range, Count::Reps), want, "{range}");
        }
        for (range, want) in TIME_RANGES.into_iter().zip(RESTS.time) {
            assert_eq!(rest(range, Count::Time), want, "{range}");
        }
        assert_eq!(rest("5", Count::Reps), 120);
        assert_eq!(rest("8", Count::Reps), 90);
        assert_eq!(rest("", Count::Reps), 90);
        assert_eq!(rest("max", Count::Reps), 90);
        assert_eq!(rest("max", Count::Time), 90);
        assert_eq!(rest("400 m", Count::Distance), 90);
        assert_eq!(rest("10-30", Count::Time), 90);
        assert_eq!(rest("30-60", Count::Time), 60);
        assert_eq!(rest("5 min", Count::Time), 30);
    }

    #[test]
    fn rests_are_kept_and_read_again() {
        let mut r = RESTS;
        (r.reps[1], r.time[2], r.distance) = (150, 45, 100);
        assert_eq!(Rests::read(&r.list()), Some(r));
        // from before the ones by time
        let old = Rests::read(&[240, 150, 90, 60, 30]).unwrap();
        assert_eq!((old.reps[0], old.time), (240, RESTS.time));
        assert_eq!(Rests::read(&[1, 2]), None);
    }

    #[test]
    fn a_set_without_an_aim_of_its_own_has_the_last() {
        let a = read("12/10/8", Count::Reps).unwrap();
        let lo = |i| at(&a, i).unwrap().lo;
        assert_eq!([lo(0), lo(1), lo(2), lo(3)], [12.0, 10.0, 8.0, 8.0]);
    }
}
