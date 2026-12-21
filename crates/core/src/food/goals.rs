//! Daily goals worked out from a person's body and aims (ported from Food's
//! `src/lib/goals.ts`):
//!   1. resting burn (BMR) by Mifflin–St Jeor (height, weight, age, sex);
//!   2. × an activity factor = what you burn in a day (TDEE);
//!   3. adaptive: with a few weeks of log and weighings, what you actually burn is
//!      measured instead (eaten − what the weight change says);
//!   4. + the pace you want (kg a week; 1 kg of body fat ≈ 7 700 kcal), never below a floor;
//!   5. macros: protein per kg of body weight, fat as a share of the kcal, carbohydrate the rest.

use serde::{Deserialize, Serialize};

use super::week::days_between;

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

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Measured {
    /// kcal a day, measured
    pub tdee: f64,
    /// logged days and weighings it is based on, and the span of the weighings
    pub days: usize,
    pub weighings: usize,
    pub span: i64,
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

/// What you actually burn, from the last weeks: the average eaten on logged days
/// minus what the weight trend says was stored (a straight line through the
/// weighings; kg a day × 7 700). Needs at least 14 logged days and 4 weighings
/// spread over 14 days or more. Days without entries are left out, and a result
/// more than 30 % from the formula is not trusted (probably meals not logged).
pub fn measured_tdee(eaten: &[DayKcal], weighings: &[Weighing], formula: f64) -> Option<Measured> {
    let days: Vec<&DayKcal> = eaten.iter().filter(|x| x.kcal > 0.0).collect();
    if days.len() < 14 || weighings.len() < 4 {
        return None;
    }
    let first = &weighings[0].day;
    let t: Vec<f64> = weighings
        .iter()
        .map(|w| days_between(first, &w.day) as f64)
        .collect();
    let span =
        t.iter().cloned().fold(f64::MIN, f64::max) - t.iter().cloned().fold(f64::MAX, f64::min);
    if span < 14.0 {
        return None;
    }
    let n = weighings.len() as f64;
    let mt = t.iter().sum::<f64>() / n;
    let mw = weighings.iter().map(|w| w.kg).sum::<f64>() / n;
    let (mut num, mut den) = (0.0, 0.0);
    for (w, ti) in weighings.iter().zip(&t) {
        num += (ti - mt) * (w.kg - mw);
        den += (ti - mt).powi(2);
    }
    let slope = if den != 0.0 { num / den } else { 0.0 }; // kg a day
    let avg = days.iter().map(|x| x.kcal).sum::<f64>() / days.len() as f64;
    let tdee = avg - slope * KCAL_PER_KG;
    if tdee <= 0.0 || (tdee - formula).abs() / formula > 0.3 {
        return None;
    }
    Some(Measured {
        tdee,
        days: days.len(),
        weighings: weighings.len(),
        span: span.round() as i64,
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

    #[test]
    fn measures_the_burn_from_the_log_and_the_weight_trend() {
        let start = "2026-10-01";
        let eaten: Vec<_> = (0..28)
            .map(|i| DayKcal {
                day: add_days(start, i),
                kcal: 2200.0,
            })
            .collect();
        // losing 0.5 kg a week: 550 kcal a day more burnt than eaten
        let weighings: Vec<_> = [0, 7, 14, 21, 27]
            .iter()
            .map(|&i| Weighing {
                day: add_days(start, i),
                kg: 90.0 - 0.5 * i as f64 / 7.0,
            })
            .collect();
        let m = measured_tdee(&eaten, &weighings, 2700.0).unwrap();
        assert!(close(m.tdee, 2750.0, 0));
        assert_eq!(m.days, 28);
        assert_eq!(
            goals_for(&ALEX, &DEFAULT_PLAN, Some(&m)).source,
            GoalSource::Measured
        );
    }

    #[test]
    fn needs_enough_data_and_a_believable_result() {
        let eaten: Vec<_> = (0..10)
            .map(|i| DayKcal {
                day: add_days("2026-10-01", i),
                kcal: 2200.0,
            })
            .collect();
        let w: Vec<_> = [0, 7, 14, 21]
            .iter()
            .map(|&i| Weighing {
                day: add_days("2026-10-01", i),
                kg: 90.0,
            })
            .collect();
        assert_eq!(measured_tdee(&eaten, &w, 2200.0), None); // too few days
        let lots: Vec<_> = (0..20)
            .map(|i| DayKcal {
                day: add_days("2026-10-01", i),
                kcal: 900.0,
            })
            .collect();
        assert_eq!(measured_tdee(&lots, &w, 2600.0), None); // far from the formula
    }
}
