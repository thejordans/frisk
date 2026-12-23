//! What Balans counts against ("Balansmål") and the points budget: a suggestion for
//! each, and one's own instead where wanted. Only what differs from the suggestion is
//! stored, so the rest follows when a suggestion changes (another age or kcal goal).

use serde_json::{Map, Value, json};

use super::App;
use super::log::balance_for;
use super::view::*;
use crate::food::balance::{Targets, points_budget, read_targets, target_range};
use crate::food::nutrients::nutrient;
use crate::food::quality::micro_refs;
use crate::store::{Error, Result};

const MORE: [&str; 7] = [
    "greens",
    "colors",
    "plants",
    "wholegrain",
    "nuts",
    "fish",
    "legumes",
];
const LESS: [&str; 5] = ["sugarPct", "satfatPct", "salt", "alcohol", "redMeat"];
/// Counted in whole ones.
const WHOLE: [&str; 5] = ["colors", "plants", "fish", "legumes", "points"];

fn unit(key: &str) -> &'static str {
    match key {
        "colors" | "plants" | "fish" | "legumes" | "points" => "",
        "sugarPct" | "satfatPct" => "%",
        _ => match key.strip_prefix("n:").and_then(nutrient) {
            Some(n) => n.unit,
            None => "g",
        },
    }
}

/// Targets as stored: those that aren't the suggestions.
fn own_only(t: &Targets) -> Value {
    let (Value::Object(now), Value::Object(usual)) = (json!(t), json!(Targets::default())) else {
        return Value::Null;
    };
    let own: Map<String, Value> = now
        .into_iter()
        .filter(|(k, v)| usual.get(k) != Some(v))
        .collect();
    match own.is_empty() {
        true => Value::Null,
        false => Value::Object(own),
    }
}

impl App {
    fn save_targets(&mut self, t: &Targets) -> Result<()> {
        self.store.write_changed(&[(
            "profile",
            "profile".into(),
            vec![("deleted", json!(0)), ("targets", own_only(t))],
        )])
    }

    /// Every target with its suggestion for me on `day`.
    pub fn target_choices(&mut self, day: &str) -> Result<TargetChoices> {
        let profile = self.profile(day)?;
        let t = self.targets()?;
        let (now, usual) = (json!(t), json!(Targets::default()));
        let kcal = profile.kcal.filter(|k| *k > 0.0).unwrap_or(2000.0);
        let row = |key: &str, value: f64, suggested: f64| {
            let (min, max) = target_range(key);
            TargetRow {
                name: key
                    .strip_prefix("n:")
                    .and_then(nutrient)
                    .map_or(String::new(), |n| n.shown().into()),
                unit: unit(key).into(),
                value,
                suggested,
                own: (value - suggested).abs() > 1e-9,
                min,
                max,
                grams: match key {
                    "sugarPct" => Some((kcal * value / 100.0 / 4.0).round()),
                    "satfatPct" => Some((kcal * value / 100.0 / 9.0).round()),
                    _ => None,
                },
                key: key.into(),
            }
        };
        let named = |key: &str| {
            let of = |v: &Value| v[key].as_f64().unwrap_or(0.0);
            row(key, of(&now), of(&usual))
        };
        let mut nutrients = vec![TargetRow {
            name: nutrient("fiber").map_or("", |n| n.shown()).into(),
            ..named("fiber")
        }];
        nutrients.extend(
            micro_refs(balance_for(&profile, day).person)
                .into_iter()
                .map(|(k, v)| row(&format!("n:{k}"), t.micros.get(k).copied().unwrap_or(v), v)),
        );
        Ok(TargetChoices {
            groups: vec![
                TargetGroup {
                    key: "more".into(),
                    rows: MORE.into_iter().map(named).collect(),
                },
                TargetGroup {
                    key: "less".into(),
                    rows: LESS.into_iter().map(named).collect(),
                },
                TargetGroup {
                    key: "nutrients".into(),
                    rows: nutrients,
                },
            ],
            points: row(
                "points",
                points_budget(profile.kcal, Some(t.points)),
                points_budget(profile.kcal, None),
            ),
        })
    }

    /// One target of my own, or None for the suggestion.
    pub fn set_target(&mut self, key: &str, value: Option<f64>, day: &str) -> Result<()> {
        let all = self.target_choices(day)?;
        let row = all
            .groups
            .iter()
            .flat_map(|g| &g.rows)
            .chain([&all.points])
            .find(|r| r.key == key)
            .ok_or_else(|| Error::Bad("no such target".into()))?;
        let value = value.map(|v| if WHOLE.contains(&key) { v.round() } else { v });
        if value.is_some_and(|v| !(v >= row.min && v <= row.max)) {
            return Err(Error::Bad("target".into()));
        }
        // the suggestion itself isn't a choice of one's own
        let value = value.filter(|v| (v - row.suggested).abs() > 1e-9);
        let mut t = self.targets()?;
        if let Some(k) = key.strip_prefix("n:") {
            match value {
                Some(v) => t.micros.insert(k.into(), v),
                None => t.micros.remove(k),
            };
        } else {
            let mut o = json!(t);
            // points: 0 follows the kcal goal
            o[key] = json!(match key {
                "points" => value.unwrap_or(0.0),
                _ => value.unwrap_or(row.suggested),
            });
            t = read_targets(&o);
        }
        self.save_targets(&t)
    }

    /// All of Balans' targets as suggested; the points budget is chosen for itself.
    pub fn reset_targets(&mut self) -> Result<()> {
        let points = self.targets()?.points;
        self.save_targets(&Targets {
            points,
            ..Targets::default()
        })
    }
}
