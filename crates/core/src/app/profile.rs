//! My body, aims and daily goals: typed, or worked out from the rest and (when
//! there is enough of it) from the log and the weighings.

use serde_json::{Value, json};

use super::view::*;
use super::{App, json as parse, opt};
use crate::food::balance::{Targets, read_targets};
use crate::food::goals::{
    Activity, Body, DEFAULT_PLAN, MEASURE_DAYS, PACES, Plan, Sex, Weighing, age_on, bmr,
    formula_tdee, goals_for, measured_tdee,
};
use crate::food::week::{add_days, days_between, is_day};
use crate::store::{Error, Result};

pub(super) fn named<T: serde::de::DeserializeOwned>(s: &str) -> Option<T> {
    serde_json::from_value(Value::from(s)).ok()
}

/// How the person counts, for what is shown beside a recipe.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Track {
    pub kcal: bool,
    pub points: bool,
    pub balance: bool,
}

impl App {
    pub(super) fn track(&self) -> Result<Track> {
        let how: Option<String> = self.one(
            "SELECT tracking FROM profile WHERE id = 'profile' AND deleted = 0",
            [],
        )?;
        let show: Option<i64> = self.one(
            "SELECT show_kcal FROM profile WHERE id = 'profile' AND deleted = 0",
            [],
        )?;
        let how = how.as_deref().unwrap_or("kcal");
        Ok(Track {
            kcal: how == "kcal" || show != Some(0),
            points: how == "points",
            balance: how == "balance",
        })
    }

    pub(super) fn targets(&self) -> Result<Targets> {
        let v: Option<Value> = parse(self.one(
            "SELECT targets FROM profile WHERE id = 'profile' AND deleted = 0",
            [],
        )?);
        Ok(read_targets(&v.unwrap_or(Value::Null)))
    }

    /// My profile and the goals in use on `day`.
    pub fn profile(&mut self, day: &str) -> Result<ProfileView> {
        if !is_day(day) {
            return Err(Error::Bad(format!("day {day}")));
        }
        let mut p = ProfileView {
            sex: None,
            height: None,
            birth_date: None,
            age: None,
            activity: "light".into(),
            pace: DEFAULT_PLAN.pace,
            protein_per_kg: DEFAULT_PLAN.protein_per_kg,
            fat_pct: DEFAULT_PLAN.fat_pct,
            auto: false,
            adaptive: true,
            tracking: "kcal".into(),
            show_kcal: true,
            kcal: None,
            protein: None,
            carbs: None,
            fat: None,
            goal_weight: None,
            goal_body_fat: None,
            goal_waist: None,
            weight: self.weight_on(day)?,
            weight_change: None,
            missing: vec![],
            burn: None,
            measured_burn: None,
            resting: None,
            measures: vec![],
            floored: false,
        };
        {
            let mut st = self.store.conn().prepare_cached(
                "SELECT sex, height, birth_date, activity, pace, protein_per_kg, fat_pct, auto, adaptive, tracking, show_kcal FROM profile WHERE id = 'profile' AND deleted = 0",
            )?;
            let mut rows = st.query([])?;
            if let Some(r) = rows.next()? {
                p.sex = r.get(0)?;
                p.height = r.get(1)?;
                p.birth_date = r.get(2)?;
                p.activity = r.get::<_, Option<String>>(3)?.unwrap_or(p.activity);
                p.pace = r.get::<_, Option<f64>>(4)?.unwrap_or(p.pace);
                p.protein_per_kg = r.get::<_, Option<f64>>(5)?.unwrap_or(p.protein_per_kg);
                p.fat_pct = r.get::<_, Option<f64>>(6)?.unwrap_or(p.fat_pct);
                p.auto = r.get::<_, Option<i64>>(7)?.unwrap_or(0) != 0;
                p.adaptive = r.get::<_, Option<i64>>(8)?.unwrap_or(1) != 0;
                p.tracking = r.get::<_, Option<String>>(9)?.unwrap_or(p.tracking);
                p.show_kcal = r.get::<_, Option<i64>>(10)?.unwrap_or(1) != 0;
            }
            let mut st = self.store.conn().prepare_cached("SELECT kcal, protein, carbs, fat, weight, body_fat, waist FROM goal WHERE id = 'goal' AND deleted = 0")?;
            let mut rows = st.query([])?;
            if let Some(r) = rows.next()? {
                (p.kcal, p.protein, p.carbs, p.fat, p.goal_weight) =
                    (r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?);
                (p.goal_body_fat, p.goal_waist) = (r.get(5)?, r.get(6)?);
            }
        }
        p.measures = self.followed()?;
        // ---- worked out from the rest
        if let Some(w) = &p.weight {
            let first = self.weighings(&add_days(&w.day, -30), &w.day)?;
            p.weight_change = first
                .first()
                .filter(|f| f.day != w.day)
                .map(|f| WeightChange {
                    kg: w.kg - f.kg,
                    days: days_between(&f.day, &w.day),
                });
        }
        let sex: Option<Sex> = p.sex.as_deref().and_then(named);
        let birth = p.birth_date.clone().filter(|b| is_day(b));
        p.age = birth.as_deref().map(|b| age_on(b, day)).filter(|a| *a >= 0);
        for (gone, k) in [
            (sex.is_none(), "sex"),
            (p.height.is_none(), "height"),
            (birth.is_none(), "birth_date"),
            (p.weight.is_none(), "weight"),
        ] {
            if gone {
                p.missing.push(k.into());
            }
        }
        if let (Some(sex), Some(height), Some(birth), Some(w)) = (sex, p.height, birth, &p.weight) {
            let body = Body {
                sex,
                height,
                weight: w.kg,
                age: f64::from(age_on(&birth, day)),
            };
            let activity: Activity = named(&p.activity).unwrap_or(DEFAULT_PLAN.activity);
            let formula = formula_tdee(&body, activity);
            // the week before those six weeks too: `measured_tdee` asks for seven days
            let from = add_days(day, -MEASURE_DAYS - 7);
            let eaten = self.day_kcal(&from, &add_days(day, -1))?;
            let weighings = self.weighings(&from, day)?;
            let measured = measured_tdee(day, &eaten, &weighings, formula, bmr(&body));
            p.burn = Some(formula.round());
            p.resting = Some(bmr(&body));
            // less than a tenth of the way says nothing worth telling
            p.measured_burn = measured.filter(|m| m.share >= 0.1).map(|m| m.tdee.round());
            if p.auto {
                let plan = Plan {
                    activity,
                    pace: p.pace,
                    protein_per_kg: p.protein_per_kg,
                    fat_pct: p.fat_pct,
                };
                let g = goals_for(&body, &plan, measured.as_ref().filter(|_| p.adaptive));
                (p.kcal, p.protein, p.carbs, p.fat, p.floored) = (
                    Some(g.kcal),
                    Some(g.protein),
                    Some(g.carbs),
                    Some(g.fat),
                    g.floored,
                );
            }
        }
        Ok(p)
    }

    pub(super) fn weighings(&self, from: &str, to: &str) -> Result<Vec<Weighing>> {
        let mut st = self.store.conn().prepare_cached("SELECT id, kg FROM weight WHERE deleted = 0 AND kg IS NOT NULL AND id BETWEEN ?1 AND ?2 ORDER BY id")?;
        let v = st
            .query_map([from, to], |r| {
                Ok(Weighing {
                    day: r.get(0)?,
                    kg: r.get(1)?,
                })
            })?
            .collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    /// Saves the profile. Goals are only stored when typed (not `auto`).
    pub fn save_profile(&mut self, p: &ProfileView) -> Result<()> {
        let bad = |what: &str| Err(Error::Bad(what.into()));
        if p.sex.as_deref().is_some_and(|s| named::<Sex>(s).is_none()) {
            return bad("sex");
        }
        if p.height.is_some_and(|h| !(h > 50.0 && h < 260.0)) {
            return bad("height");
        }
        if p.birth_date.as_deref().is_some_and(|b| !is_day(b)) {
            return bad("birth_date");
        }
        if named::<Activity>(&p.activity).is_none()
            || !PACES.contains(&p.pace)
            || !["kcal", "points", "balance"].contains(&p.tracking.as_str())
        {
            return bad("profile");
        }
        if !(0.5..=4.0).contains(&p.protein_per_kg) || !(10.0..=70.0).contains(&p.fat_pct) {
            return bad("plan");
        }
        if [p.kcal, p.protein, p.carbs, p.fat, p.goal_weight]
            .into_iter()
            .flatten()
            .any(|v| !(v > 0.0 && v < 20_000.0))
        {
            return bad("goal");
        }
        if p.goal_body_fat.is_some_and(|v| !(2.0..=70.0).contains(&v))
            || p.goal_waist.is_some_and(|v| !(30.0..=250.0).contains(&v))
        {
            return bad("goal");
        }
        let mut goal = vec![
            ("deleted", json!(0)),
            ("weight", opt(p.goal_weight)),
            ("body_fat", opt(p.goal_body_fat)),
            ("waist", opt(p.goal_waist)),
        ];
        if !p.auto {
            goal.extend([
                ("kcal", opt(p.kcal)),
                ("protein", opt(p.protein)),
                ("carbs", opt(p.carbs)),
                ("fat", opt(p.fat)),
            ]);
        }
        let profile = vec![
            ("deleted", json!(0)),
            ("sex", json!(p.sex)),
            ("height", opt(p.height)),
            ("birth_date", json!(p.birth_date)),
            ("activity", json!(p.activity)),
            ("pace", json!(p.pace)),
            ("protein_per_kg", json!(p.protein_per_kg)),
            ("fat_pct", json!(p.fat_pct)),
            ("auto", json!(i64::from(p.auto))),
            ("adaptive", json!(i64::from(p.adaptive))),
            ("tracking", json!(p.tracking)),
            ("show_kcal", json!(i64::from(p.show_kcal))),
        ];
        self.store.write_changed(&[
            ("profile", "profile".to_string(), profile),
            ("goal", "goal".to_string(), goal),
        ])
    }
}
