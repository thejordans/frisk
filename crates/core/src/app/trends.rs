//! The log over time: the calendar's dots and the trends for the days picked. All of
//! it is worked out from what the entries froze and the weighings; nothing is stored.

use std::collections::BTreeMap;

use serde_json::Value;

use super::log::{balance_entry, balance_for, entry_points, key};
use super::view::*;
use super::{App, json as parse};
use crate::food::balance::{BalanceEntry, day_balance, points_budget};
use crate::food::format::lang;
use crate::food::goals::{DayKcal, Tracking, measured_over, whole_day};
use crate::food::log::{Meal, calendar_dot};
use crate::food::nutrients::{Nutrition, fmt_amount, nutrient};
use crate::food::shopping::name_key;
use crate::food::trends::*;
use crate::food::week::{
    add_days, days_between, is_day, is_month, monday, month_grid, month_of, week_of,
};
use crate::store::{Error, Result};

/// The most days shown at once: a year and a leap day, whole weeks.
const MAX_DAYS: i64 = 372;

fn tracking(p: &ProfileView) -> Tracking {
    serde_json::from_value(Value::from(p.tracking.clone())).unwrap_or_default()
}

/// The days picked, checked; how many they are.
fn span(from: &str, to: &str) -> Result<i64> {
    let n = if is_day(from) && is_day(to) {
        days_between(from, to) + 1
    } else {
        0
    };
    if (1..=MAX_DAYS).contains(&n) {
        Ok(n)
    } else {
        Err(Error::Bad(format!("days {from} {to}")))
    }
}

fn columns(rows: Vec<DayRow>, weekly: bool) -> Vec<TrendColumn> {
    let values: Vec<_> = rows.iter().map(|r| r.kcal).collect();
    let smooth = rolling(&values, if weekly { 4 } else { 7 });
    rows.into_iter()
        .zip(smooth)
        .map(|(r, smooth)| TrendColumn {
            day: r.day,
            value: r.kcal,
            // on a day with nothing logged the average would only drift
            smooth: r.kcal.and(smooth),
        })
        .collect()
}

/// A day's food against what was burned.
struct Burned {
    eaten: f64,
    burned: f64,
    half: u32,
}

fn weekly(days: i64) -> bool {
    days > 91
}

impl App {
    /// What was logged each day, as one entry a day.
    fn day_sums(&self, from: &str, to: &str) -> Result<Vec<TrendEntry>> {
        let of = |k: &str| format!("coalesce(sum(json_extract(nutrition, '$.{k}')), 0)");
        let mut st = self.store.conn().prepare_cached(&format!(
            "SELECT day, {}, {}, {}, {} FROM log_entry WHERE deleted = 0 AND day BETWEEN ?1 AND ?2 GROUP BY day ORDER BY day",
            of("kcal"), of("protein"), of("fat"), of("carbs")
        ))?;
        let v = st
            .query_map([from, to], |r| {
                Ok(TrendEntry {
                    day: r.get(0)?,
                    meal: Meal::Snack,
                    kcal: r.get(1)?,
                    protein: r.get(2)?,
                    fat: r.get(3)?,
                    carbs: r.get(4)?,
                    out: false,
                    key: String::new(),
                    title: String::new(),
                })
            })?
            .collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    /// Balans of each logged day; the 6 days before each count for its weekly advice.
    fn balance_days(
        &mut self,
        from: &str,
        to: &str,
        profile: &ProfileView,
    ) -> Result<BTreeMap<String, f64>> {
        let mut by: BTreeMap<String, Vec<BalanceEntry>> = BTreeMap::new();
        for e in self.entries(&add_days(from, -6), to)? {
            by.entry(e.day.clone()).or_default().push(balance_entry(&e));
        }
        let targets = self.targets()?;
        Ok(by
            .range(from.to_string()..=to.to_string())
            .map(|(day, list)| {
                let week: Vec<BalanceEntry> = by
                    .range(add_days(day, -6)..=day.clone())
                    .flat_map(|(_, l)| l.iter().cloned())
                    .collect();
                let who = balance_for(profile, day);
                (
                    day.clone(),
                    day_balance(list, &week, day, &who, &targets).score,
                )
            })
            .collect())
    }

    /// A month's days ("2026-12") with a dot for each one logged.
    pub fn calendar(&mut self, month: &str, today: &str) -> Result<CalendarView> {
        if !is_month(month) {
            return Err(Error::Bad(format!("month {month}")));
        }
        let grid: Vec<String> = month_grid(month).into_iter().flatten().collect();
        let (from, to) = (grid[0].clone(), grid[grid.len() - 1].clone());
        let profile = self.profile(today)?;
        let how = tracking(&profile);
        let budget = points_budget(profile.kcal, Some(self.targets()?.points));
        let kcal: BTreeMap<String, f64> = self
            .day_sums(&from, &to)?
            .into_iter()
            .map(|d| (d.day, d.kcal))
            .collect();
        let mut points: BTreeMap<String, f64> = BTreeMap::new();
        if how == Tracking::Points {
            for e in self.entries(&from, &to)? {
                *points.entry(e.day.clone()).or_default() += entry_points(&e);
            }
        }
        let balance = if how == Tracking::Balance {
            self.balance_days(&from, &to, &profile)?
        } else {
            BTreeMap::new()
        };
        let of = |m: &BTreeMap<String, f64>, d: &str| m.get(d).copied().unwrap_or(0.0);
        Ok(CalendarView {
            goal: match how {
                Tracking::Kcal => profile.kcal,
                Tracking::Points => Some(budget),
                Tracking::Balance => None,
            },
            days: grid
                .into_iter()
                .map(|d| CalendarDay {
                    in_month: month_of(&d) == month,
                    kcal: kcal.get(&d).copied(),
                    dot: kcal.get(&d).map(|k| {
                        key(calendar_dot(
                            how,
                            *k,
                            of(&points, &d),
                            of(&balance, &d),
                            profile.kcal,
                            budget,
                        ))
                    }),
                    day: d,
                })
                .collect(),
            tracking: profile.tracking,
        })
    }

    fn logged_days(&self) -> Result<Vec<String>> {
        let mut st = self.store.conn().prepare_cached(
            "SELECT DISTINCT day FROM log_entry WHERE deleted = 0 AND day IS NOT NULL ORDER BY day",
        )?;
        let v = st
            .query_map([], |r| r.get(0))?
            .collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    /// What was eaten a day against what was burned, over some of the days. For a body known,
    /// weighed against the formula as the goal is; else from the log and the weight alone.
    fn burned(
        &self,
        days: &[DayRow],
        trend: &[TrendPoint],
        profile: &ProfileView,
        from: &str,
        to: &str,
    ) -> Result<Option<Burned>> {
        let Some((formula, resting)) = profile.burn.zip(profile.resting) else {
            return Ok(energy_balance(days, trend, from, to).map(|b| Burned {
                eaten: b.eaten,
                burned: b.burned,
                half: 0,
            }));
        };
        let eaten: Vec<DayKcal> = days
            .iter()
            .filter(|d| d.day.as_str() >= from && d.day.as_str() <= to)
            .filter_map(|d| {
                let kcal = d.kcal.filter(|k| *k > 0.0)?;
                Some(DayKcal {
                    day: d.day.clone(),
                    kcal,
                })
            })
            .collect();
        let whole: Vec<f64> = eaten
            .iter()
            .map(|d| d.kcal)
            .filter(|k| whole_day(*k, resting))
            .collect();
        if days_between(from, to) < 6 || whole.len() < 5 {
            return Ok(None);
        }
        let weighed = self.weighings(from, to)?;
        Ok(
            measured_over(&eaten, &weighed, formula, resting).map(|m| Burned {
                eaten: whole.iter().sum::<f64>() / whole.len() as f64,
                burned: m.tdee,
                half: m.half as u32,
            }),
        )
    }

    /// How it goes over the days picked: logging, energy, and what is burned.
    pub fn trends(&mut self, from: &str, to: &str, today: &str) -> Result<TrendsView> {
        let n = span(from, to)?;
        let profile = self.profile(today)?;
        let days = per_day(&self.day_sums(from, to)?, from, to);
        let sum = summary(&days, profile.kcal);
        let logged = self.logged_days()?;
        let (streak, best) = streaks(&logged, today);
        let in_span = span_logging(&logged, from, to);
        // every weighing there is: the trend needs a run-up before the days picked
        let weighed: Vec<_> = self
            .weighings("", to)?
            .into_iter()
            .map(|w| (w.day, w.kg))
            .collect();
        let trend = weight_trend(&weighed, 0.1);
        let burn = self.burned(&days, &trend, &profile, from, to)?.map(|b| {
            let mut weeks = vec![];
            let mut m = monday(&week_of(from));
            while !weekly(n) && m.as_str() <= to {
                let a = from.max(m.as_str()).to_string();
                let end = add_days(&m, 6);
                let to = to.min(end.as_str()).to_string();
                if let Ok(Some(w)) = self.burned(&days, &trend, &profile, &a, &to) {
                    weeks.push(BurnWeek {
                        day: m.clone(),
                        eaten: w.eaten,
                        burned: w.burned,
                    });
                }
                m = add_days(&m, 7);
            }
            BurnView {
                eaten: b.eaten,
                burned: b.burned,
                half: b.half,
                weeks: if weeks.len() > 1 { weeks } else { vec![] },
            }
        });
        let weekdays = if n >= 14 { by_weekday(&days) } else { vec![] };
        let average = |of: &[(Option<f64>, usize)]| {
            let days: usize = of.iter().map(|w| w.1).sum();
            let kcal: f64 = of.iter().filter_map(|w| Some(w.0? * w.1 as f64)).sum();
            (days > 0).then(|| kcal / days as f64)
        };
        let weekend = (weekdays.len() == 7)
            .then(|| Some(average(&weekdays[5..])? - average(&weekdays[..5])?))
            .flatten();
        let macros = [
            ("protein", sum.protein, profile.protein),
            ("fat", sum.fat, profile.fat),
            ("carbs", sum.carbs, profile.carbs),
        ]
        .into_iter()
        .filter_map(|(k, grams, goal)| {
            Some(MacroView {
                key: k.into(),
                grams: grams?,
                goal,
            })
        })
        .collect();
        let rows = if weekly(n) { per_week(&days) } else { days };
        let macro_days = rows
            .iter()
            .map(|d| MacroDay {
                day: d.day.clone(),
                protein: d.kcal.map(|_| d.protein),
                fat: d.kcal.map(|_| d.fat),
                carbs: d.kcal.map(|_| d.carbs),
            })
            .collect();
        let (workdays, weekend_days) = match weekdays.len() {
            7 => (average(&weekdays[..5]), average(&weekdays[5..])),
            _ => (None, None),
        };
        Ok(TrendsView {
            macro_days,
            workdays,
            weekend_days,
            streak: streak as u32,
            best_streak: best as u32,
            days: in_span.days as u32,
            logged: in_span.logged as u32,
            longest: in_span.longest as u32,
            weekly: weekly(n),
            energy: columns(rows, weekly(n)),
            kcal: sum.kcal,
            goal_kcal: profile.kcal,
            within_goal: sum.within_goal.map(|n| n as u32),
            macros,
            burn,
            weekdays: weekdays.into_iter().map(|w| w.0).collect(),
            weekend,
        })
    }

    /// What gave the most of a nutrient ("kcal", "sugars" …) over the days picked.
    pub fn trend_sources(&self, nutrient_key: &str, from: &str, to: &str) -> Result<SourcesView> {
        span(from, to)?;
        let unit = nutrient(nutrient_key)
            .ok_or_else(|| Error::Bad(format!("nutrient {nutrient_key}")))?
            .unit;
        let mut st = self.store.conn().prepare_cached(
            "SELECT l.recipe_id, l.grocery_id, l.dish_id, l.title, r.title, g.name, l.nutrition,
                    coalesce(r.deleted, g.deleted, 0)
             FROM log_entry l LEFT JOIN recipe r ON r.id = l.recipe_id LEFT JOIN grocery g ON g.id = l.grocery_id
             WHERE l.deleted = 0 AND l.day BETWEEN ?1 AND ?2 ORDER BY l.day, l.id",
        )?;
        let mut rows = st.query([from, to])?;
        let mut by: BTreeMap<String, (SourceRow, f64)> = BTreeMap::new();
        while let Some(r) = rows.next()? {
            let n: Nutrition = parse(r.get(6)?).unwrap_or_default();
            let Some(v) = n.get(nutrient_key).copied().filter(|v| *v > 0.0) else {
                continue;
            };
            let id = |i| r.get::<_, Option<String>>(i);
            let (kind, of) = match (id(0)?, id(1)?, id(2)?) {
                (Some(x), ..) => ("recipe", Some(x)),
                (_, Some(x), _) => ("grocery", Some(x)),
                (.., Some(x)) => ("dish", Some(x)),
                _ => ("quick", None),
            };
            // what it is called now, else as it was logged
            let title = id(4)?.or(id(5)?).or(id(3)?).unwrap_or_default();
            let k = of.clone().unwrap_or_else(|| name_key(&title));
            // one taken away can't be opened
            let gone = r.get::<_, i64>(7)? != 0;
            let row = by.entry(format!("{kind}/{k}")).or_insert_with(|| {
                let row = SourceRow {
                    kind: kind.into(),
                    id: of.filter(|_| !gone),
                    title: String::new(),
                    amount: String::new(),
                    times: 0,
                    share: 0.0,
                };
                (row, 0.0)
            });
            row.0.title = title;
            row.0.times += 1;
            row.1 += v;
        }
        let total: f64 = by.values().map(|r| r.1).sum();
        let say = |v: f64| {
            // whole kcal; grams as the nutrition tables have them
            let v = if nutrient_key == "kcal" { v.round() } else { v };
            format!("{} {unit}", fmt_amount(v, lang()))
        };
        let mut top: Vec<_> = by.into_values().collect();
        top.sort_by(|a, b| b.1.total_cmp(&a.1));
        Ok(SourcesView {
            total: say(total),
            top: top
                .into_iter()
                .take(6)
                .map(|(row, v)| SourceRow {
                    amount: say(v),
                    share: v / total,
                    ..row
                })
                .collect(),
        })
    }

    /// Balans over the days picked. On its own: the one trend that takes a while.
    pub fn balance_trend(&mut self, from: &str, to: &str, today: &str) -> Result<BalanceTrend> {
        let n = span(from, to)?;
        let profile = self.profile(today)?;
        let scores = self.balance_days(from, to, &profile)?;
        let mut days = per_day(&[], from, to);
        for d in &mut days {
            d.kcal = scores.get(&d.day).copied();
        }
        let average = summary(&days, None).kcal;
        let rows = if weekly(n) { per_week(&days) } else { days };
        Ok(BalanceTrend {
            average,
            days: columns(rows, weekly(n)),
        })
    }
}

/// The weight over the days picked; None without a weighing in them.
pub(super) fn weight(
    trend: &[TrendPoint],
    from: &str,
    to: &str,
    today: &str,
    goal: Option<f64>,
) -> Option<WeightTrend> {
    let goal = goal.filter(|g| *g > 0.0);
    let kg: Vec<f64> = trend
        .iter()
        .filter(|p| p.day.as_str() >= from)
        .map(|p| p.kg)
        .collect();
    let last = trend.last().filter(|_| !kg.is_empty())?;
    let by: BTreeMap<&str, &TrendPoint> = trend.iter().map(|p| (p.day.as_str(), p)).collect();
    let rate = weight_rate(trend, to, 28);
    // further away than two years isn't a forecast worth showing
    let weeks = weeks_to_goal(last.trend, goal, rate)
        .filter(|w| *w <= 104.0)
        .map(|w| w as i64);
    Some(WeightTrend {
        days: (0..=days_between(from, to))
            .map(|i| {
                let day = add_days(from, i);
                let p = by.get(day.as_str());
                TrendColumn {
                    value: p.map(|p| p.kg),
                    smooth: p.map(|p| p.trend),
                    day,
                }
            })
            .collect(),
        kg: last.kg,
        trend: last.trend,
        rate,
        goal,
        at_goal: goal.is_some_and(|g| (last.trend - g).abs() < 0.3),
        weeks_left: weeks.map(|w| w as u32),
        goal_day: weeks.map(|w| goal_day(today, w)),
        average: kg.iter().sum::<f64>() / kg.len() as f64,
        lowest: kg.iter().copied().fold(f64::INFINITY, f64::min),
        highest: kg.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        way: trend_at(trend, from).and_then(|start| {
            goal_progress(start, last.trend, goal).map(|p| GoalWay {
                from: start,
                total: p.total,
                done: p.done,
                share: p.share,
            })
        }),
    })
}
