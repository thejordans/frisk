//! Trends: the food log and weight over weeks and months, worked out from what
//! entries already store (their frozen values), so nothing new is saved. Ported
//! from Food's `src/lib/trends.ts` (Food's ARCHITECTURE, "Trends").

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::goals::KCAL_PER_KG;
use super::log::Meal;
use super::week::{add_days, days_between, monday, week_of};

/// The periods offered: (key, days).
pub const PERIODS: [(&str, i64); 4] = [("7d", 7), ("30d", 30), ("90d", 90), ("1a", 365)];

/// One log entry, as small as the trends need.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrendEntry {
    pub day: String,
    pub meal: Meal,
    pub kcal: f64,
    pub protein: f64,
    pub fat: f64,
    pub carbs: f64,
    /// Eaten out: a restaurant dish or a quick entry marked Ute.
    pub out: bool,
    /// What it was, for "most logged".
    pub key: String,
    pub title: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Where {
    All,
    Home,
    Out,
}

pub fn filter_entries(es: &[TrendEntry], meal: Option<Meal>, place: Where) -> Vec<TrendEntry> {
    es.iter()
        .filter(|e| {
            meal.is_none_or(|m| e.meal == m)
                && (place == Where::All || (place == Where::Out) == e.out)
        })
        .cloned()
        .collect()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DayRow {
    pub day: String,
    /// None: nothing logged (that matches the filter).
    pub kcal: Option<f64>,
    pub protein: f64,
    pub fat: f64,
    pub carbs: f64,
}

fn empty(day: &str) -> DayRow {
    DayRow {
        day: day.into(),
        kcal: None,
        protein: 0.0,
        fat: 0.0,
        carbs: 0.0,
    }
}

fn each_day(from: &str, to: &str) -> impl Iterator<Item = String> {
    let n = days_between(from, to);
    let from = from.to_string();
    (0..=n.max(-1)).map(move |i| add_days(&from, i))
}

/// Every day from `from` to `to`, with what was logged.
pub fn per_day(es: &[TrendEntry], from: &str, to: &str) -> Vec<DayRow> {
    let mut by: BTreeMap<&str, DayRow> = BTreeMap::new();
    for e in es {
        let r = by.entry(&e.day).or_insert_with(|| DayRow {
            kcal: Some(0.0),
            ..empty(&e.day)
        });
        r.kcal = Some(r.kcal.unwrap_or(0.0) + e.kcal);
        r.protein += e.protein;
        r.fat += e.fat;
        r.carbs += e.carbs;
    }
    each_day(from, to)
        .map(|d| by.get(d.as_str()).cloned().unwrap_or_else(|| empty(&d)))
        .collect()
}

fn avg(rows: &[&DayRow], f: impl Fn(&DayRow) -> f64) -> Option<f64> {
    (!rows.is_empty()).then(|| rows.iter().map(|r| f(r)).sum::<f64>() / rows.len() as f64)
}

/// Days grouped by ISO week (Monday's date), averaged over the days logged that week.
pub fn per_week(days: &[DayRow]) -> Vec<DayRow> {
    let mut by: BTreeMap<String, Vec<&DayRow>> = BTreeMap::new();
    for d in days {
        by.entry(monday(&week_of(&d.day))).or_default().push(d);
    }
    by.into_iter()
        .map(|(day, ds)| {
            let logged: Vec<&DayRow> = ds.into_iter().filter(|d| d.kcal.is_some()).collect();
            DayRow {
                day,
                kcal: avg(&logged, |d| d.kcal.unwrap_or(0.0)),
                protein: avg(&logged, |d| d.protein).unwrap_or(0.0),
                fat: avg(&logged, |d| d.fat).unwrap_or(0.0),
                carbs: avg(&logged, |d| d.carbs).unwrap_or(0.0),
            }
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Summary {
    pub days: usize,
    pub logged: usize,
    pub kcal: Option<f64>,
    pub protein: Option<f64>,
    pub fat: Option<f64>,
    pub carbs: Option<f64>,
    /// Logged days within the kcal goal (up to 5 % over counts), when there is one.
    pub within_goal: Option<usize>,
}

/// Averages over the logged days.
pub fn summary(days: &[DayRow], kcal_goal: Option<f64>) -> Summary {
    let l: Vec<&DayRow> = days.iter().filter(|d| d.kcal.is_some()).collect();
    Summary {
        days: days.len(),
        logged: l.len(),
        kcal: avg(&l, |d| d.kcal.unwrap_or(0.0)),
        protein: avg(&l, |d| d.protein),
        fat: avg(&l, |d| d.fat),
        carbs: avg(&l, |d| d.carbs),
        within_goal: kcal_goal.filter(|g| *g != 0.0).map(|g| {
            l.iter()
                .filter(|d| d.kcal.unwrap_or(0.0) <= g * 1.05)
                .count()
        }),
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrendPoint {
    pub day: String,
    pub kg: f64,
    pub trend: f64,
}

/// The weight trend: an exponentially smoothed average of the weighings (each new
/// one counts 10 %, spread over the days between), so one heavy morning doesn't
/// look like a change. Starts at the first weighing.
pub fn weight_trend(ws: &[(String, f64)], alpha: f64) -> Vec<TrendPoint> {
    let mut sorted = ws.to_vec();
    sorted.sort_by(|a, b| a.0.cmp(&b.0));
    let mut out = vec![];
    let mut t: Option<f64> = None;
    let mut last: Option<String> = None;
    for (day, kg) in sorted {
        let v = match (t, &last) {
            (Some(t), Some(l)) => {
                let gap = days_between(l, &day).clamp(0, 60);
                let a = 1.0 - (1.0 - alpha).powi(gap.max(1) as i32);
                t + a * (kg - t)
            }
            _ => kg,
        };
        t = Some(v);
        last = Some(day.clone());
        out.push(TrendPoint {
            day,
            kg,
            trend: (v * 100.0).round() / 100.0,
        });
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpanLogging {
    pub logged: usize,
    pub days: usize,
    pub longest: usize,
}

/// The days picked: how many had something logged, and the longest run in a row.
pub fn span_logging(logged: &[String], from: &str, to: &str) -> SpanLogging {
    let set: BTreeSet<&str> = logged.iter().map(String::as_str).collect();
    let (mut n, mut days, mut run, mut longest) = (0, 0, 0, 0);
    for d in each_day(from, to) {
        days += 1;
        if set.contains(d.as_str()) {
            n += 1;
            run += 1;
            longest = longest.max(run);
        } else {
            run = 0;
        }
    }
    SpanLogging {
        logged: n,
        days,
        longest,
    }
}

/// The share of the kcal eaten out.
pub fn out_share(es: &[TrendEntry]) -> Option<f64> {
    let all: f64 = es.iter().map(|e| e.kcal).sum();
    (all > 0.0).then(|| es.iter().filter(|e| e.out).map(|e| e.kcal).sum::<f64>() / all)
}

/// Logging streaks: the current one (ending today, or yesterday while today is
/// still empty) and the longest ever.
pub fn streaks(logged: &[String], today: &str) -> (usize, usize) {
    let set: BTreeSet<&str> = logged.iter().map(String::as_str).collect();
    let (mut best, mut run) = (0, 0);
    let mut prev: Option<&str> = None;
    for d in &set {
        run = if prev.is_some_and(|p| add_days(p, 1) == *d) {
            run + 1
        } else {
            1
        };
        best = best.max(run);
        prev = Some(d);
    }
    let mut current = 0;
    let mut d = if set.contains(today) {
        today.to_string()
    } else {
        add_days(today, -1)
    };
    while set.contains(d.as_str()) {
        current += 1;
        d = add_days(&d, -1);
    }
    (current, best)
}

/// How fast the weight trend moves, kg a week (least squares over the trend
/// points of the last `days` days); `None` with fewer than 2 over at least a week.
pub fn weight_rate(trend: &[TrendPoint], today: &str, days: i64) -> Option<f64> {
    let from = add_days(today, -days);
    let pts: Vec<&TrendPoint> = trend
        .iter()
        .filter(|p| p.day.as_str() > from.as_str() && p.day.as_str() <= today)
        .collect();
    if pts.len() < 2 {
        return None;
    }
    let x = |d: &str| days_between(&pts[0].day, d) as f64;
    if x(&pts[pts.len() - 1].day) < 7.0 {
        return None;
    }
    let n = pts.len() as f64;
    let mx = pts.iter().map(|p| x(&p.day)).sum::<f64>() / n;
    let my = pts.iter().map(|p| p.trend).sum::<f64>() / n;
    let (mut num, mut den) = (0.0, 0.0);
    for p in &pts {
        num += (x(&p.day) - mx) * (p.trend - my);
        den += (x(&p.day) - mx).powi(2);
    }
    (den != 0.0).then(|| num / den * 7.0)
}

/// Weeks until the goal weight at this pace; `None` without a goal or when it moves the other way.
pub fn weeks_to_goal(now: f64, goal: Option<f64>, rate: Option<f64>) -> Option<f64> {
    let (goal, rate) = (goal?, rate?);
    if (now - goal).abs() < 0.3 {
        return None;
    }
    let left = goal - now;
    if left.signum() != rate.signum() || rate.abs() < 0.02 {
        return None;
    }
    Some((left / rate).ceil())
}

/// The day the goal weight is reached: `weeks` from today.
pub fn goal_day(today: &str, weeks: i64) -> String {
    add_days(today, weeks * 7)
}

/// Average kcal per weekday (Monday first) over the logged days.
pub fn by_weekday(days: &[DayRow]) -> Vec<(Option<f64>, usize)> {
    let mut out = [(0.0, 0usize); 7];
    for d in days {
        let Some(k) = d.kcal else { continue };
        let w = (days_between("2026-11-23", &d.day).rem_euclid(7)) as usize; // 2026-11-23 is a Monday
        out[w].0 += k;
        out[w].1 += 1;
    }
    out.iter()
        .map(|(s, n)| ((*n > 0).then(|| s / *n as f64), *n))
        .collect()
}

/// The weight trend on a day: a straight line between two trend points; outside them, the nearest.
pub fn trend_at(trend: &[TrendPoint], day: &str) -> Option<f64> {
    let first = trend.first()?;
    let last = trend.last()?;
    if day <= first.day.as_str() {
        return Some(first.trend);
    }
    if day >= last.day.as_str() {
        return Some(last.trend);
    }
    let i = trend.iter().position(|p| p.day.as_str() >= day)?;
    let (a, b) = (&trend[i - 1], &trend[i]);
    Some(
        a.trend
            + (b.trend - a.trend) * days_between(&a.day, day) as f64
                / days_between(&a.day, &b.day) as f64,
    )
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EnergyBalance {
    /// Average kcal eaten on the logged days.
    pub eaten: f64,
    /// What was burned: eaten minus what the weight trend stored.
    pub burned: f64,
    /// kg the trend moved over the days.
    pub kg: f64,
    pub logged: usize,
}

/// Intake against measured burn over `from`–`to`: the average eaten on logged
/// days, and the burn that matches how the weight trend moved. Needs a week and 5
/// logged days, and weighings on both sides of it or within it.
pub fn energy_balance(
    days: &[DayRow],
    trend: &[TrendPoint],
    from: &str,
    to: &str,
) -> Option<EnergyBalance> {
    let logged: Vec<f64> = days
        .iter()
        .filter(|d| d.day.as_str() >= from && d.day.as_str() <= to)
        .filter_map(|d| d.kcal)
        .filter(|k| *k > 0.0)
        .collect();
    let span = days_between(from, to) as f64;
    if span < 6.0 || logged.len() < 5 {
        return None;
    }
    let inside = trend
        .iter()
        .filter(|p| p.day.as_str() >= from && p.day.as_str() <= to)
        .count();
    if inside < 2
        && !(trend.iter().any(|p| p.day.as_str() <= from)
            && trend.iter().any(|p| p.day.as_str() >= to))
    {
        return None;
    }
    let (a, b) = (trend_at(trend, from)?, trend_at(trend, to)?);
    let eaten = logged.iter().sum::<f64>() / logged.len() as f64;
    let kg = b - a;
    Some(EnergyBalance {
        eaten,
        burned: eaten - kg * KCAL_PER_KG / span,
        kg,
        logged: logged.len(),
    })
}

/// `energy_balance` week by week (ISO weeks inside `from`–`to`), where it can say something.
pub fn weekly_balance(
    days: &[DayRow],
    trend: &[TrendPoint],
    from: &str,
    to: &str,
) -> Vec<(String, EnergyBalance)> {
    let mut out = vec![];
    let mut m = monday(&week_of(from));
    while m.as_str() <= to {
        let a = if m.as_str() < from {
            from.to_string()
        } else {
            m.clone()
        };
        let end = add_days(&m, 6);
        let b = if end.as_str() > to {
            to.to_string()
        } else {
            end
        };
        if let Some(r) = energy_balance(days, trend, &a, &b) {
            out.push((m.clone(), r));
        }
        m = add_days(&m, 7);
    }
    out
}

/// A running average: each slot the average of the values in it and the `n − 1`
/// before it (empty days left out).
pub fn rolling(values: &[Option<f64>], n: usize) -> Vec<Option<f64>> {
    (0..values.len())
        .map(|i| {
            let win: Vec<f64> = values[i.saturating_sub(n - 1)..=i]
                .iter()
                .flatten()
                .copied()
                .collect();
            (!win.is_empty()).then(|| win.iter().sum::<f64>() / win.len() as f64)
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct GoalProgress {
    pub total: f64,
    /// Negative: further away than at the start.
    pub done: f64,
    /// 0–1
    pub share: f64,
}

/// The way to the goal weight from `start` to `now`.
pub fn goal_progress(start: f64, now: f64, goal: Option<f64>) -> Option<GoalProgress> {
    let goal = goal?;
    if (start - goal).abs() < 0.3 {
        return None;
    }
    let total = (start - goal).abs();
    let done = if goal < start {
        start - now
    } else {
        now - start
    };
    Some(GoalProgress {
        total,
        done,
        share: (done / total).clamp(0.0, 1.0),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(day: &str, meal: Meal, kcal: f64, key: &str, out: bool) -> TrendEntry {
        TrendEntry {
            day: day.into(),
            meal,
            kcal,
            protein: kcal / 20.0,
            fat: 0.0,
            carbs: 0.0,
            out,
            key: key.into(),
            title: key.into(),
        }
    }
    fn es() -> Vec<TrendEntry> {
        vec![
            e("2026-11-16", Meal::Lunch, 600.0, "r1", false),
            e("2026-11-16", Meal::Dinner, 800.0, "d1", true),
            e("2026-11-18", Meal::Breakfast, 400.0, "g1", false),
            e("2026-11-23", Meal::Dinner, 700.0, "r1", false),
        ]
    }
    fn close(a: f64, b: f64, eps: f64) -> bool {
        (a - b).abs() < eps
    }
    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn filters_by_meal_and_home_or_out() {
        assert_eq!(
            filter_entries(&es(), Some(Meal::Dinner), Where::All).len(),
            2
        );
        assert_eq!(
            filter_entries(&es(), None, Where::Out)
                .iter()
                .map(|x| x.key.as_str())
                .collect::<Vec<_>>(),
            vec!["d1"]
        );
        assert_eq!(filter_entries(&es(), None, Where::Home).len(), 3);
    }

    #[test]
    fn sums_per_day_and_averages_weeks_over_logged_days() {
        let d = per_day(&es(), "2026-11-16", "2026-11-23");
        assert_eq!(d.len(), 8);
        assert_eq!(
            (d[0].day.as_str(), d[0].kcal, d[0].protein),
            ("2026-11-16", Some(1400.0), 70.0)
        );
        assert_eq!(d[1].kcal, None);
        let w = per_week(&d);
        assert_eq!(
            w.iter()
                .map(|x| (x.day.as_str(), x.kcal))
                .collect::<Vec<_>>(),
            vec![("2026-11-16", Some(900.0)), ("2026-11-23", Some(700.0))]
        );
    }

    #[test]
    fn summarises_the_logged_days_against_the_goal() {
        let s = summary(&per_day(&es(), "2026-11-16", "2026-11-23"), Some(1000.0));
        assert_eq!((s.days, s.logged, s.within_goal), (8, 3, Some(2)));
        assert!(close(s.kcal.unwrap(), 2500.0 / 3.0, 1e-9));
        let n = summary(&per_day(&[], "2026-11-16", "2026-11-17"), None);
        assert_eq!((n.logged, n.kcal, n.within_goal), (0, None, None));
    }

    #[test]
    fn smooths_the_weight_more_after_a_longer_gap() {
        let t = weight_trend(
            &[
                ("2026-11-01".into(), 80.0),
                ("2026-11-02".into(), 82.0),
                ("2026-11-12".into(), 79.0),
            ],
            0.1,
        );
        assert_eq!(t[0].trend, 80.0);
        assert_eq!(t[1].trend, 80.2);
        assert!(close(
            t[2].trend,
            80.2 + (1.0 - 0.9f64.powi(10)) * (79.0 - 80.2),
            0.05
        ));
    }

    #[test]
    fn share_eaten_out_and_streaks() {
        assert!(close(out_share(&es()).unwrap(), 800.0 / 2500.0, 1e-9));
        assert_eq!(out_share(&[]), None);
        let days = s(&[
            "2026-11-01",
            "2026-11-02",
            "2026-11-03",
            "2026-11-10",
            "2026-11-11",
        ]);
        assert_eq!(streaks(&days, "2026-11-12"), (2, 3));
        assert_eq!(streaks(&days, "2026-11-11"), (2, 3));
        assert_eq!(streaks(&days, "2026-11-13"), (0, 3));
        assert_eq!(streaks(&[], "2026-11-13"), (0, 0));
    }

    #[test]
    fn finds_the_pace_and_the_weeks_to_the_goal() {
        let tr: Vec<TrendPoint> = [0, 7, 14, 21]
            .iter()
            .map(|&i| TrendPoint {
                day: format!("2026-11-{:02}", 1 + i),
                kg: 0.0,
                trend: 85.0 - i as f64 / 7.0 * 0.5,
            })
            .collect();
        assert!(close(
            weight_rate(&tr, "2026-11-22", 28).unwrap(),
            -0.5,
            1e-9
        ));
        assert_eq!(weight_rate(&tr[..1], "2026-11-22", 28), None);
        assert_eq!(weeks_to_goal(83.5, Some(80.0), Some(-0.5)), Some(7.0));
        assert_eq!(weeks_to_goal(83.5, Some(80.0), Some(0.2)), None);
        assert_eq!(weeks_to_goal(83.5, None, Some(-0.5)), None);
        assert_eq!(goal_day("2026-11-27", 2), "2026-12-11");
    }

    #[test]
    fn span_logging_counts_days_and_the_longest_run() {
        let logged = s(&[
            "2026-11-01",
            "2026-11-03",
            "2026-11-04",
            "2026-11-05",
            "2026-11-09",
        ]);
        assert_eq!(
            span_logging(&logged, "2026-11-02", "2026-11-08"),
            SpanLogging {
                logged: 3,
                days: 7,
                longest: 3
            }
        );
        assert_eq!(
            span_logging(&logged, "2026-11-09", "2026-11-09"),
            SpanLogging {
                logged: 1,
                days: 1,
                longest: 1
            }
        );
        assert_eq!(
            span_logging(&[], "2026-11-01", "2026-11-02"),
            SpanLogging {
                logged: 0,
                days: 2,
                longest: 0
            }
        );
    }

    fn row(day: &str, kcal: Option<f64>) -> DayRow {
        DayRow {
            day: day.into(),
            kcal,
            protein: 0.0,
            fat: 0.0,
            carbs: 0.0,
        }
    }
    fn tp(day: &str, trend: f64) -> TrendPoint {
        TrendPoint {
            day: day.into(),
            kg: trend,
            trend,
        }
    }

    #[test]
    fn averages_kcal_per_weekday_monday_first() {
        let w = by_weekday(&[
            row("2026-11-23", Some(2000.0)),
            row("2026-11-30", Some(2400.0)),
            row("2026-11-29", Some(3000.0)),
            row("2026-11-24", None),
        ]);
        assert_eq!(w[0], (Some(2200.0), 2));
        assert_eq!(w[6], (Some(3000.0), 1));
        assert_eq!(w[1], (None, 0));
    }

    #[test]
    fn reads_the_trend_between_and_outside_its_points() {
        let t = [tp("2026-11-01", 90.0), tp("2026-11-11", 89.0)];
        assert!(close(trend_at(&t, "2026-11-06").unwrap(), 89.5, 1e-9));
        assert_eq!(trend_at(&t, "2026-10-01"), Some(90.0));
        assert_eq!(trend_at(&t, "2026-12-01"), Some(89.0));
    }

    #[test]
    fn works_out_the_burn_from_what_was_eaten_and_the_trend() {
        let days: Vec<DayRow> = (1..=14)
            .map(|i| row(&format!("2026-11-{i:02}"), Some(2000.0)))
            .collect();
        let t = [tp("2026-11-01", 90.0), tp("2026-11-14", 89.0)];
        let b = energy_balance(&days, &t, "2026-11-01", "2026-11-14").unwrap();
        assert_eq!(b.eaten, 2000.0);
        assert!(close(b.kg, -1.0, 1e-9));
        assert!(close(b.burned, 2000.0 + 7700.0 / 13.0, 1e-6));
        assert_eq!(
            energy_balance(&days[..3], &t, "2026-11-01", "2026-11-14"),
            None
        );
        assert_eq!(energy_balance(&days, &[], "2026-11-01", "2026-11-14"), None);
        assert!(!weekly_balance(&days, &t, "2026-11-01", "2026-11-14").is_empty());
    }

    #[test]
    fn rolling_averages_leaving_empty_days_out() {
        assert_eq!(
            rolling(&[Some(2.0), None, Some(4.0), Some(6.0)], 2),
            vec![Some(2.0), Some(2.0), Some(4.0), Some(5.0)]
        );
        assert_eq!(rolling(&[None, None], 3), vec![None, None]);
    }

    #[test]
    fn measures_the_way_to_the_goal_either_way() {
        let p = goal_progress(89.1, 88.7, Some(80.0)).unwrap();
        assert!(
            close(p.total, 9.1, 1e-9)
                && close(p.done, 0.4, 1e-9)
                && close(p.share, 0.4 / 9.1, 1e-9)
        );
        assert!(close(
            goal_progress(60.0, 62.0, Some(65.0)).unwrap().share,
            0.4,
            1e-9
        ));
        let back = goal_progress(88.0, 88.3, Some(80.0)).unwrap();
        assert_eq!(back.share, 0.0);
        assert!(close(back.done, -0.3, 1e-9));
        assert_eq!(goal_progress(80.1, 80.0, Some(80.0)), None);
        assert_eq!(goal_progress(88.0, 87.0, None), None);
    }
}
