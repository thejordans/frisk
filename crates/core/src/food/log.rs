//! The food log: meals, what an entry gives, and a day's totals. Ported from
//! Food's `src/lib/log.ts` (Food's ARCHITECTURE, "Food log").

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::balance::Facts;
use super::nutrients::{Nutrition, Units, add_into, grams_of, is_mass, is_volume, scaled};
use super::recipe_nutrition::LineOverride;
use crate::Id;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Meal {
    Breakfast,
    Lunch,
    Dinner,
    Snack,
}

impl Meal {
    pub const ALL: [Meal; 4] = [Meal::Breakfast, Meal::Lunch, Meal::Dinner, Meal::Snack];
}

/// The meal it probably is at this hour (local time): logging right after eating
/// is the usual case.
pub fn meal_at(hour: u32) -> Meal {
    match hour {
        4..=9 => Meal::Breakfast,
        10..=13 => Meal::Lunch,
        17..=20 => Meal::Dinner,
        _ => Meal::Snack,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EntryKind {
    Recipe,
    Grocery,
    Quick,
}

/// Quick entries: made at home, eaten out (restaurant, takeaway), something sweet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum QuickTag {
    Home,
    Out,
    Sweet,
}

/// A recipe entry's picks: kinds and alternatives (from the recipe page) and,
/// changed for this entry only, lines made with another ingredient or amount,
/// left out or added. Stored as JSON with Food's names.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogPicks {
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub kind_at: HashMap<i64, Id>,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub alt_at: HashMap<i64, i64>,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub line_at: HashMap<i64, LineOverride>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extra: Vec<LineOverride>,
}

/// Whether ingredients were changed for this entry (not just a kind or alternative picked).
pub fn changed_lines(p: Option<&LogPicks>) -> bool {
    p.is_some_and(|p| !p.line_at.is_empty() || !p.extra.is_empty())
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LogEntry {
    pub id: Id,
    pub day: String,
    pub meal: Meal,
    pub position: f64,
    pub recipe_id: Option<Id>,
    pub grocery_id: Option<Id>,
    /// A restaurant dish; amount = portions.
    pub dish_id: Option<Id>,
    pub amount: Option<f64>,
    pub unit: Option<String>,
    pub title: String,
    /// Recipe only: what was picked when logged.
    pub picks: Option<LogPicks>,
    /// For the whole entry, frozen when logged.
    pub nutrition: Nutrition,
    /// False: some of it couldn't be counted.
    pub complete: bool,
    pub note: Option<String>,
    /// What it was made of, frozen when logged; None for quick entries.
    pub facts: Option<Facts>,
    pub tag: Option<QuickTag>,
}

impl LogEntry {
    pub fn kind(&self) -> EntryKind {
        kind_of(self.recipe_id.as_deref(), self.grocery_id.as_deref())
    }
}

pub fn kind_of(recipe_id: Option<&str>, grocery_id: Option<&str>) -> EntryKind {
    if recipe_id.is_some() {
        EntryKind::Recipe
    } else if grocery_id.is_some() {
        EntryKind::Grocery
    } else {
        EntryKind::Quick
    }
}

/// What `amount` `unit` of a library entry gives, or `None` when we don't know what the unit weighs.
pub fn grocery_nutrition(
    per100: &Nutrition,
    units: &Units,
    amount: f64,
    unit: Option<&str>,
) -> Option<Nutrition> {
    grams_of(amount, unit, units).map(|g| scaled(per100, g))
}

/// The units an ingredient can be logged in: grams always, then what it has weights for.
pub fn log_units(units: &Units) -> Vec<String> {
    let mut out = vec!["g".to_string()];
    if units.contains_key("dl") {
        out.extend(["dl", "msk", "tsk"].map(String::from));
    }
    out.extend(
        units
            .keys()
            .filter(|u| *u != "dl" && !is_mass(u) && !is_volume(u))
            .cloned(),
    );
    out
}

/// A sensible first amount: one piece (or pack …) when it has a weight for that,
/// else 100 g. A pack nobody eats in one go (over 400 g) isn't offered first.
pub fn default_amount(units: &Units) -> (f64, String) {
    if units.contains_key("st") {
        return (1.0, "st".into());
    }
    let piece = units.iter().find(|(u, g)| {
        *u != "dl" && !is_mass(u) && !is_volume(u) && !(*u == "förp" && **g > 400.0)
    });
    if let Some((u, _)) = piece {
        return (1.0, u.clone());
    }
    if units.contains_key("dl") && units.contains_key("förp") {
        return (2.0, "dl".into());
    }
    (100.0, "g".into())
}

/// Sums entries (each one's values are for the whole entry).
pub fn totals<'a>(entries: impl IntoIterator<Item = &'a Nutrition>) -> Nutrition {
    let mut out = Nutrition::new();
    for n in entries {
        add_into(&mut out, n);
    }
    out
}

/// Scales an entry's frozen values to a new amount (same unit): 1 serving -> 1.5.
pub fn rescale(n: &Nutrition, from: f64, to: f64) -> Nutrition {
    if from <= 0.0 {
        return n.clone();
    }
    n.iter().map(|(k, v)| (k.clone(), v * to / from)).collect()
}

/// A day's dot in the log's calendar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CalendarDot {
    /// Within the goal (or Balans 70+).
    Within,
    /// Balans 40–69.
    Mid,
    /// Over (or Balans under 40).
    Over,
    /// Logged, with no goal to judge by.
    Logged,
}

pub fn calendar_dot(
    tracking: super::goals::Tracking,
    kcal: f64,
    points: f64,
    balance: f64,
    kcal_goal: Option<f64>,
    budget: f64,
) -> CalendarDot {
    use super::goals::Tracking;
    match tracking {
        Tracking::Points => {
            if points > budget {
                CalendarDot::Over
            } else {
                CalendarDot::Within
            }
        }
        Tracking::Balance => {
            if balance >= 70.0 {
                CalendarDot::Within
            } else if balance >= 40.0 {
                CalendarDot::Mid
            } else {
                CalendarDot::Over
            }
        }
        Tracking::Kcal => match kcal_goal.filter(|g| *g != 0.0) {
            None => CalendarDot::Logged,
            Some(g) if kcal > g => CalendarDot::Over,
            Some(_) => CalendarDot::Within,
        },
    }
}

/// A goal's share in 0–100 for a bar, and whether it's over.
pub fn progress(value: f64, goal: Option<f64>) -> Option<(f64, bool)> {
    let g = goal.filter(|g| *g > 0.0)?;
    Some(((value / g * 100.0).min(100.0), value > g))
}

#[cfg(test)]
mod tests {
    use super::super::goals::Tracking;
    use super::super::nutrients::nutrition;
    use super::*;
    use pretty_assertions::assert_eq;

    #[test]
    fn guesses_the_meal_from_the_hour() {
        use Meal::*;
        assert_eq!(
            [7, 12, 15, 18, 23, 2].map(meal_at),
            [Breakfast, Lunch, Snack, Dinner, Snack, Snack]
        );
    }

    #[test]
    fn counts_an_amount_with_the_entrys_weights() {
        let banan = nutrition([("kcal", 95.0), ("protein", 1.1)]);
        let n = grocery_nutrition(&banan, &nutrition([("st", 120.0)]), 1.0, Some("st")).unwrap();
        assert_eq!(n["kcal"], 114.0);
        assert!((n["protein"] - 1.32).abs() < 1e-9);
        assert!(
            (grocery_nutrition(&banan, &Units::new(), 50.0, Some("g")).unwrap()["kcal"] - 47.5)
                .abs()
                < 1e-9
        );
        assert!(
            (grocery_nutrition(
                &nutrition([("kcal", 47.0)]),
                &nutrition([("dl", 103.0)]),
                2.0,
                Some("dl")
            )
            .unwrap()["kcal"]
                - 96.82)
                .abs()
                < 1e-9
        );
        assert_eq!(
            grocery_nutrition(&banan, &Units::new(), 1.0, Some("st")),
            None
        );
    }

    #[test]
    fn offers_grams_volumes_and_its_own_pieces() {
        assert_eq!(
            log_units(&nutrition([("dl", 103.0)])),
            vec!["g", "dl", "msk", "tsk"]
        );
        assert_eq!(
            log_units(&nutrition([("st", 120.0), ("klyfta", 5.0)])),
            vec!["g", "klyfta", "st"]
        );
        let d = |u: Units| default_amount(&u);
        assert_eq!(d(nutrition([("st", 120.0)])), (1.0, "st".into()));
        assert_eq!(
            d(nutrition([("burk", 400.0), ("dl", 100.0)])),
            (1.0, "burk".into())
        );
        assert_eq!(d(nutrition([("dl", 100.0)])), (100.0, "g".into()));
        assert_eq!(d(nutrition([("förp", 150.0)])), (1.0, "förp".into()));
        assert_eq!(
            d(nutrition([("förp", 1000.0), ("dl", 100.0)])),
            (2.0, "dl".into())
        );
        assert_eq!(d(nutrition([("förp", 500.0)])), (100.0, "g".into()));
    }

    #[test]
    fn sums_and_rescales() {
        let a = nutrition([("kcal", 300.0), ("protein", 10.0)]);
        let b = nutrition([("kcal", 150.0)]);
        assert_eq!(
            totals([&a, &b]),
            nutrition([("kcal", 450.0), ("protein", 10.0)])
        );
        assert_eq!(
            rescale(&nutrition([("kcal", 400.0), ("fat", 10.0)]), 1.0, 1.5),
            nutrition([("kcal", 600.0), ("fat", 15.0)])
        );
        assert_eq!(
            rescale(&nutrition([("kcal", 400.0)]), 0.0, 2.0),
            nutrition([("kcal", 400.0)])
        );
    }

    #[test]
    fn progress_and_dots() {
        assert_eq!(progress(1500.0, Some(2000.0)), Some((75.0, false)));
        assert_eq!(progress(2500.0, Some(2000.0)), Some((100.0, true)));
        assert_eq!(progress(100.0, None), None);
        assert_eq!(
            calendar_dot(Tracking::Kcal, 2100.0, 0.0, 0.0, Some(2000.0), 0.0),
            CalendarDot::Over
        );
        assert_eq!(
            calendar_dot(Tracking::Kcal, 2100.0, 0.0, 0.0, None, 0.0),
            CalendarDot::Logged
        );
        assert_eq!(
            calendar_dot(Tracking::Balance, 0.0, 0.0, 55.0, None, 0.0),
            CalendarDot::Mid
        );
        assert_eq!(
            calendar_dot(Tracking::Points, 0.0, 50.0, 0.0, None, 57.0),
            CalendarDot::Within
        );
    }

    #[test]
    fn tells_entries_apart() {
        assert_eq!(kind_of(Some("3"), None), EntryKind::Recipe);
        assert_eq!(kind_of(None, Some("7")), EntryKind::Grocery);
        assert_eq!(kind_of(None, None), EntryKind::Quick);
        assert!(!changed_lines(Some(&LogPicks::default())));
    }

    #[test]
    fn reads_picks_as_food_stored_them() {
        let p: LogPicks = serde_json::from_str(
            r#"{"kindAt":{"0":"12"},"lineAt":{"3":{"grocery_id":"5","grams":100}},"extra":[]}"#,
        )
        .unwrap();
        assert_eq!(p.kind_at[&0], "12");
        assert!(changed_lines(Some(&p)));
    }
}
