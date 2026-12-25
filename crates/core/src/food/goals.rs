//! Daily goals worked out from a person's body and aims (ported from Food's
//! `src/lib/goals.ts`):
//!   1. resting burn (BMR) by Mifflin–St Jeor (height, weight, age, sex);
//!   2. × an activity factor = what you burn in a day (TDEE);
//!   3. adaptive: moved towards what the log and the weighings say (eaten − what the weight
//!      change says), the more of them the further: not Food's rule, see `measured_over`;
//!   4. + the pace you want (kg a week; 1 kg of body fat ≈ 7 700 kcal), never below a floor;
//!   5. macros: protein per kg of body weight, fat as a share of the kcal, carbohydrate the rest.

use serde::{Deserialize, Serialize};

use super::week::{add_days, days_between};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sex {
    Female,
    Male,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Activity {
    Sedentary,
    Light,
    Moderate,
    Active,
    Very,
}

impl Activity {
    pub const ALL: [Activity; 5] = [
        Activity::Sedentary,
        Activity::Light,
        Activity::Moderate,
        Activity::Active,
        Activity::Very,
    ];

    pub fn factor(self) -> f64 {
        match self {
            Activity::Sedentary => 1.2,
            Activity::Light => 1.375,
            Activity::Moderate => 1.55,
            Activity::Active => 1.725,
            Activity::Very => 1.9,
        }
    }
}

/// kg a week the person can pick: lose, keep, gain.
pub const PACES: [f64; 5] = [-0.75, -0.5, -0.25, 0.0, 0.25];

pub const KCAL_PER_KG: f64 = 7700.0;

/// The lowest daily goal we suggest (commonly used floors).
pub fn kcal_floor(sex: Sex) -> f64 {
    match sex {
        Sex::Female => 1200.0,
        Sex::Male => 1500.0,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Body {
    pub sex: Sex,
    /// cm
    pub height: f64,
    /// kg, the latest weighing
    pub weight: f64,
    /// years
    pub age: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Plan {
    pub activity: Activity,
    /// kg a week, negative = lose
    pub pace: f64,
    /// grams of protein per kg of body weight
    pub protein_per_kg: f64,
    /// share of the kcal from fat, %
    pub fat_pct: f64,
}

pub const DEFAULT_PLAN: Plan = Plan {
    activity: Activity::Light,
    pace: -0.25,
    protein_per_kg: 1.6,
    fat_pct: 30.0,
};

/// Whole years from a birth date ("1993-04-02") to a day.
pub fn age_on(birth: &str, day: &str) -> i32 {
    let p = |s: &str| -> Vec<i32> { s.split('-').map(|x| x.parse().unwrap_or(0)).collect() };
    let (b, d) = (p(birth), p(day));
    d[0] - b[0] - i32::from(d[1] < b[1] || (d[1] == b[1] && d[2] < b[2]))
}

/// Resting burn, kcal a day (Mifflin–St Jeor).
pub fn bmr(b: &Body) -> f64 {
    10.0 * b.weight + 6.25 * b.height - 5.0 * b.age + if b.sex == Sex::Male { 5.0 } else { -161.0 }
}

/// What the body burns in a day by the formula.
pub fn formula_tdee(b: &Body, activity: Activity) -> f64 {
    bmr(b) * activity.factor()
}

/// What a body burns by the formula, moved towards what the log and the scale say.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Measured {
    /// kcal a day
    pub tdee: f64,
    /// How much of the way from the formula to the log it went, 0–1.
    pub share: f64,
    /// Days logged in full, days that look half logged (not counted), and weighings.
    pub days: usize,
    pub half: usize,
    pub weighings: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DayKcal {
    pub day: String,
    pub kcal: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Weighing {
    pub day: String,
    pub kg: f64,
}

/// How many days back `measured_tdee` looks, and how many days' answers it averages.
pub const MEASURE_DAYS: i64 = 42;
const STEADY_DAYS: i64 = 7;

/// How far off each source often is: the formula for one person (12 %), what is logged
/// (10 % over or under), one day from another (kcal), and a weighing (kg of water and food).
const OFF_FORMULA: f64 = 0.12;
const OFF_LOG: f64 = 0.10;
const OFF_DAY: f64 = 500.0;
const OFF_SCALE: f64 = 0.8;

/// Less than this share of the resting burn, and the day looks half logged.
const HALF_LOGGED: f64 = 0.75;

/// Whether all of a day seems to be in the log.
pub fn whole_day(kcal: f64, resting: f64) -> bool {
    kcal >= HALF_LOGGED * resting
}

/// What the body burns in a day: the formula, corrected by the average eaten less what the
/// weight says was stored (a straight line through the weighings; kg a day × 7 700). The two
/// are weighed by how sure each is, so a few days say little and a month says more, and
/// nothing is switched on or off. Never less than a body at rest and 20 %.
///
/// Food trusted the log fully or not at all, so its goal could jump 700 kcal when one day
/// left the four weeks it looked at.
pub fn measured_over(
    eaten: &[DayKcal],
    weighings: &[Weighing],
    formula: f64,
    resting: f64,
) -> Option<Measured> {
    let logged: Vec<f64> = eaten.iter().map(|d| d.kcal).filter(|k| *k > 0.0).collect();
    let whole: Vec<f64> = logged
        .iter()
        .copied()
        .filter(|k| whole_day(*k, resting))
        .collect();
    if whole.len() < 2 || weighings.len() < 2 {
        return None;
    }
    let t: Vec<f64> = weighings
        .iter()
        .map(|w| days_between(&weighings[0].day, &w.day) as f64)
        .collect();
    let n = t.len() as f64;
    let mt = t.iter().sum::<f64>() / n;
    let mw = weighings.iter().map(|w| w.kg).sum::<f64>() / n;
    let spread: f64 = t.iter().map(|x| (x - mt).powi(2)).sum();
    if spread == 0.0 {
        return None;
    }
    let slope = weighings
        .iter()
        .zip(&t)
        .map(|(w, x)| (x - mt) * (w.kg - mw))
        .sum::<f64>()
        / spread; // kg a day
    let eats = whole.iter().sum::<f64>() / whole.len() as f64;
    let log = eats - slope * KCAL_PER_KG;
    let off_formula = (OFF_FORMULA * formula).powi(2);
    let off_log = (KCAL_PER_KG * OFF_SCALE).powi(2) / spread
        + OFF_DAY.powi(2) / whole.len() as f64
        + (OFF_LOG * formula).powi(2);
    let share = off_formula / (off_formula + off_log);
    Some(Measured {
        tdee: (formula + share * (log - formula)).max(1.2 * resting),
        share,
        days: whole.len(),
        half: logged.len() - whole.len(),
        weighings: weighings.len(),
    })
}

/// What to count on for `day`: the average of what `measured_over` says of the six weeks up
/// to each of the last seven days, so that a goal moves gently. `None`: nothing to go by.
pub fn measured_tdee(
    day: &str,
    eaten: &[DayKcal],
    weighings: &[Weighing],
    formula: f64,
    resting: f64,
) -> Option<Measured> {
    let on = |back: i64| {
        let day = add_days(day, -back);
        let from = add_days(&day, -MEASURE_DAYS);
        let eaten: Vec<_> = eaten
            .iter()
            .filter(|d| d.day >= from && d.day < day)
            .cloned()
            .collect();
        let weighings: Vec<_> = weighings
            .iter()
            .filter(|w| w.day >= from && w.day <= day)
            .cloned()
            .collect();
        measured_over(&eaten, &weighings, formula, resting)
    };
    let all: Vec<_> = (0..STEADY_DAYS).map(on).collect();
    let last = all.iter().flatten().next().copied()?;
    let n = STEADY_DAYS as f64;
    Some(Measured {
        // a day without an answer has the formula's
        tdee: all
            .iter()
            .map(|m| m.map_or(formula, |m| m.tdee))
            .sum::<f64>()
            / n,
        share: all.iter().map(|m| m.map_or(0.0, |m| m.share)).sum::<f64>() / n,
        ..last
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GoalSource {
    Formula,
    Measured,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Goals {
    pub kcal: f64,
    pub protein: f64,
    pub fat: f64,
    pub carbs: f64,
    /// what the kcal are based on
    pub tdee: f64,
    pub source: GoalSource,
    /// the floor was used: the pace asked for would go below it
    pub floored: bool,
}

/// The daily goals for a body and a plan (measured burn when there is one).
pub fn goals_for(b: &Body, p: &Plan, measured: Option<&Measured>) -> Goals {
    let tdee = measured.map_or_else(|| formula_tdee(b, p.activity), |m| m.tdee);
    let wanted = tdee + p.pace * KCAL_PER_KG / 7.0;
    let floor = kcal_floor(b.sex);
    let kcal = (wanted.max(floor.min(tdee)) / 10.0).round() * 10.0;
    let protein = (p.protein_per_kg * b.weight).round();
    let fat = (kcal * p.fat_pct / 100.0 / 9.0).round();
    let carbs = ((kcal - protein * 4.0 - fat * 9.0) / 4.0).round().max(0.0);
    Goals {
        kcal,
        protein,
        fat,
        carbs,
        tdee: tdee.round(),
        source: if measured.is_some() {
            GoalSource::Measured
        } else {
            GoalSource::Formula
        },
        floored: wanted < floor && tdee > floor,
    }
}

/// How a person tracks what they eat (Food's ARCHITECTURE, "Tracking").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Tracking {
    #[default]
    Kcal,
    Points,
    Balance,
}

#[cfg(test)]
mod tests {
    use super::super::week::add_days;
    use super::*;

    const ALEX: Body = Body {
        sex: Sex::Male,
        height: 185.0,
        weight: 87.0,
        age: 33.0,
    };

    fn close(a: f64, b: f64, digits: i32) -> bool {
        (a - b).abs() < 10f64.powi(-digits) / 2.0
    }

    #[test]
    fn counts_age_in_whole_years() {
        assert_eq!(age_on("1993-04-02", "2026-11-20"), 33);
        assert_eq!(age_on("1993-12-24", "2026-11-20"), 32);
        assert_eq!(age_on("1993-11-20", "2026-11-20"), 33);
    }

    #[test]
    fn uses_mifflin_st_jeor_and_an_activity_factor() {
        assert!(close(
            bmr(&ALEX),
            10.0 * 87.0 + 6.25 * 185.0 - 5.0 * 33.0 + 5.0,
            2
        ));
        assert!(close(
            bmr(&Body {
                sex: Sex::Female,
                ..ALEX
            }),
            bmr(&ALEX) - 166.0,
            2
        ));
        assert!(close(
            formula_tdee(&ALEX, Activity::Sedentary),
            bmr(&ALEX) * 1.2,
            2
        ));
    }

    #[test]
    fn sets_kcal_by_pace_and_macros_by_weight_and_fat_share() {
        let g = goals_for(
            &ALEX,
            &Plan {
                activity: Activity::Moderate,
                pace: -0.5,
                ..DEFAULT_PLAN
            },
            None,
        );
        let tdee = formula_tdee(&ALEX, Activity::Moderate);
        assert_eq!(g.kcal, ((tdee - 550.0) / 10.0).round() * 10.0);
        assert_eq!(g.protein, (1.6f64 * 87.0).round());
        assert_eq!(g.fat, (g.kcal * 0.3 / 9.0).round());
        assert!((g.protein * 4.0 + g.fat * 9.0 + g.carbs * 4.0 - g.kcal).abs() < 5.0);
        assert_eq!(g.source, GoalSource::Formula);
    }

    #[test]
    fn never_goes_below_the_floor() {
        let small = Body {
            sex: Sex::Female,
            height: 155.0,
            weight: 50.0,
            age: 60.0,
        };
        let g = goals_for(
            &small,
            &Plan {
                activity: Activity::Sedentary,
                pace: -0.75,
                ..DEFAULT_PLAN
            },
            None,
        );
        assert_eq!(g.kcal, 1200.0);
        assert!(g.floored);
    }

    /// `n` days from 1 October with this much eaten each, and a weighing every third.
    fn weeks(n: i64, kcal: f64, kg_a_week: f64) -> (Vec<DayKcal>, Vec<Weighing>) {
        let day = |i| add_days("2026-10-01", i);
        (
            (0..n).map(|i| DayKcal { day: day(i), kcal }).collect(),
            (0..n)
                .step_by(3)
                .map(|i| Weighing {
                    day: day(i),
                    kg: 90.0 + kg_a_week * i as f64 / 7.0,
                })
                .collect(),
        )
    }

    #[test]
    fn moves_the_burn_towards_the_log_the_more_there_is() {
        // eats 2 200 and loses 0.5 kg a week: burns 2 750, and not 2 500 as the formula says
        let share = |n| {
            let (eaten, weighings) = weeks(n, 2200.0, -0.5);
            let m = measured_over(&eaten, &weighings, 2500.0, 1800.0).unwrap();
            assert!(close(m.tdee, 2500.0 + m.share * 250.0, 3));
            m.share
        };
        let (week, month, six) = (share(7), share(28), share(42));
        assert!(week < 0.1 && month > 0.4 && six > month && six < 0.6);
        let (eaten, weighings) = weeks(42, 2200.0, -0.5);
        let m = measured_tdee("2026-11-12", &eaten, &weighings, 2500.0, 1800.0).unwrap();
        assert!(m.tdee > 2600.0 && m.days == 42 && m.half == 0);
        assert_eq!(
            goals_for(&ALEX, &DEFAULT_PLAN, Some(&m)).source,
            GoalSource::Measured
        );
    }

    #[test]
    fn leaves_out_days_that_are_half_logged() {
        let (mut eaten, weighings) = weeks(28, 2400.0, 0.0);
        let whole = measured_over(&eaten, &weighings, 2500.0, 1800.0).unwrap();
        for d in eaten.iter_mut().step_by(4) {
            d.kcal = 600.0;
        }
        let m = measured_over(&eaten, &weighings, 2500.0, 1800.0).unwrap();
        assert_eq!((m.days, m.half), (21, 7));
        assert!((m.tdee - whole.tdee).abs() < 10.0);
    }

    #[test]
    fn says_nothing_without_a_log_or_weighings_and_never_too_little() {
        let (eaten, weighings) = weeks(28, 1400.0, 0.5);
        assert_eq!(measured_over(&[], &weighings, 2500.0, 1800.0), None);
        assert_eq!(measured_over(&eaten, &weighings[..1], 2500.0, 1800.0), None);
        // eats 1 400 and gains: that can't be all of it
        let m = measured_over(&eaten, &weighings, 2200.0, 1800.0).unwrap();
        assert_eq!(m.tdee, 1.2 * 1800.0);
    }

    #[test]
    fn a_goal_moves_gently_from_day_to_day() {
        // logs three days of four, one of them half, and stops after five weeks; the scale
        // goes up and down by a kilo
        let day = |i| add_days("2026-10-01", i);
        let eaten: Vec<_> = (0..35)
            .filter(|i| i % 4 != 3)
            .map(|i| DayKcal {
                day: day(i),
                kcal: [1900.0, 3400.0, 700.0][(i % 3) as usize],
            })
            .collect();
        let weighings: Vec<_> = (0..12)
            .map(|i| Weighing {
                day: day(i * 3),
                kg: 88.0 + [0.0, 1.0, -0.6, 0.4][(i % 4) as usize],
            })
            .collect();
        let formula = formula_tdee(&ALEX, DEFAULT_PLAN.activity);
        let goal = |i| {
            let m = measured_tdee(&day(i), &eaten, &weighings, formula, bmr(&ALEX));
            goals_for(&ALEX, &DEFAULT_PLAN, m.as_ref()).kcal
        };
        // from before there was a log until it is all forgotten
        let steps = (0..120).map(|i| (goal(i + 1) - goal(i)).abs());
        assert!(steps.fold(0.0, f64::max) <= 50.0);
        assert!((0..120).any(|i| goal(i) != goal(0)));
        assert_eq!(goal(0), goal(120));
    }
}
