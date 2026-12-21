//! Suggestions: which recipes (and plain foods) would do a person good next, from
//! what the last week had too little or too much of. One scoring for "Föreslå",
//! the log's "Förslag", the weekly menu and the shopping list. Ported from Food's
//! `src/lib/suggest.ts` (Food's ARCHITECTURE, "Suggestions").

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use super::balance::{BalanceEntry, COLORS, Color, Facts, Group, Targets, add_facts};
use super::week::days_between;
use crate::Id;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Candidate {
    pub id: Id,
    pub slug: String,
    pub title: String,
    /// Per serving.
    pub facts: Facts,
    pub kcal: Option<f64>,
    /// By its values.
    pub treat: bool,
    /// Nutrient density per serving, when known.
    pub density: Option<f64>,
}

/// What the week so far looks like, against the targets.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WeekContext {
    /// Facts eaten over the 7 days up to now (planned meals can be added in).
    pub week: Facts,
    /// Colours eaten today.
    pub colors_today: Vec<Color>,
    pub fish_days: usize,
    pub legume_days: usize,
    /// Days since each recipe was last eaten (or planned), when within the week.
    pub last_eaten: HashMap<Id, i64>,
    pub targets: Targets,
    /// kcal left of today's goal, when known.
    pub kcal_left: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    Fish,
    Legumes,
    NewPlants,
    Colors,
    Greens,
    Nourishing,
    Light,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Suggestion {
    pub candidate: Candidate,
    pub score: f64,
    /// What makes it a good pick, most important first.
    pub why: Vec<Why>,
    pub new_plants: usize,
    pub new_colors: Vec<Color>,
}

fn days_with(entries: &[(BalanceEntry, Option<Id>)], g: Group) -> usize {
    entries
        .iter()
        .filter(|(e, _)| e.facts.as_ref().is_some_and(|f| f.grams(g) >= 50.0))
        .map(|(e, _)| e.day.as_str())
        .collect::<HashSet<_>>()
        .len()
}

/// The context from the last 7 days of entries (`day` = today), each with the
/// recipe it was, if any.
pub fn week_context(
    entries: &[(BalanceEntry, Option<Id>)],
    day: &str,
    targets: Targets,
    kcal_left: Option<f64>,
) -> WeekContext {
    let mut week = Facts::default();
    let mut today = Facts::default();
    let mut last_eaten: HashMap<Id, i64> = HashMap::new();
    for (e, recipe) in entries {
        if let Some(f) = &e.facts {
            add_facts(&mut week, f, 1.0);
            if e.day == day {
                add_facts(&mut today, f, 1.0);
            }
        }
        if let Some(r) = recipe {
            let ago = days_between(&e.day, day);
            let v = last_eaten.entry(r.clone()).or_insert(i64::MAX);
            *v = (*v).min(ago);
        }
    }
    WeekContext {
        fish_days: days_with(entries, Group::Fish),
        legume_days: days_with(entries, Group::Legumes),
        week,
        colors_today: today.colors,
        last_eaten,
        targets,
        kcal_left,
    }
}

/// Scores candidates for the context: more for filling this week's gaps (fish,
/// legumes, new plants, colours not eaten today, greens), less for treats, for
/// red or processed meat when the week already had a lot, for what was just
/// eaten, and for far more kcal than are left today. `jitter` (0–1 per candidate)
/// keeps it from always picking the same; pass `|| 0.0` for a stable order.
pub fn rank(
    candidates: &[Candidate],
    ctx: &WeekContext,
    jitter: &mut dyn FnMut() -> f64,
) -> Vec<Suggestion> {
    let eaten: HashSet<&Id> = ctx.week.plants.iter().collect();
    let meat_week = ctx.week.grams(Group::RedMeat) + ctx.week.grams(Group::ProcessedMeat);
    let mut out: Vec<Suggestion> = candidates
        .iter()
        .map(|c| {
            let f = &c.facts;
            let mut why = vec![];
            let mut score = 0.0;
            if (ctx.fish_days as f64) < ctx.targets.fish && f.grams(Group::Fish) >= 50.0 {
                score += 3.0;
                why.push(Why::Fish);
            }
            if (ctx.legume_days as f64) < ctx.targets.legumes && f.grams(Group::Legumes) >= 40.0 {
                score += 3.0;
                why.push(Why::Legumes);
            }
            let new_plants = f.plants.iter().filter(|p| !eaten.contains(p)).count();
            if new_plants > 0 {
                score += (new_plants as f64 * 0.6).min(4.0);
                if new_plants >= 2 {
                    why.push(Why::NewPlants);
                }
            }
            let new_colors: Vec<Color> = COLORS
                .iter()
                .copied()
                .filter(|x| f.colors.contains(x) && !ctx.colors_today.contains(x))
                .collect();
            if !new_colors.is_empty() {
                score += new_colors.len() as f64 * 0.7;
                if new_colors.len() >= 2 {
                    why.push(Why::Colors);
                }
            }
            let greens = f.grams(Group::Veg) + f.grams(Group::Fruit);
            score += (greens / 150.0).min(2.0);
            if greens >= 150.0 {
                why.push(Why::Greens);
            }
            if c.treat {
                score -= 4.0;
            }
            // nourishing for its energy
            if let Some(d) = c.density {
                score += (d / 60.0).clamp(-2.0, 2.5);
                if d >= 150.0 {
                    why.push(Why::Nourishing);
                }
            }
            if meat_week > 500.0 && f.grams(Group::RedMeat) + f.grams(Group::ProcessedMeat) >= 80.0
            {
                score -= 2.0;
            }
            if let Some(ago) = ctx.last_eaten.get(&c.id) {
                score -= if *ago <= 2 {
                    4.0
                } else if *ago <= 4 {
                    2.0
                } else {
                    1.0
                };
            }
            if let (Some(left), Some(kcal)) = (ctx.kcal_left, c.kcal) {
                if kcal > left + 300.0 {
                    score -= 2.0;
                } else if left > 0.0 && kcal <= left {
                    score += 0.5;
                    why.push(Why::Light);
                }
            }
            Suggestion {
                candidate: c.clone(),
                score: score + jitter() * 1.5,
                why,
                new_plants,
                new_colors,
            }
        })
        .collect();
    out.sort_by(|a, b| b.score.total_cmp(&a.score));
    out
}

/// Picks `n` for days in a row (a weekly menu): each pick counts as eaten before
/// the next is chosen, so the week gets fish, legumes and variety spread out.
pub fn plan_days(
    candidates: &[Candidate],
    ctx: &WeekContext,
    n: usize,
    jitter: &mut dyn FnMut() -> f64,
) -> Vec<Suggestion> {
    let mut out = vec![];
    let mut c = ctx.clone();
    let mut left: Vec<Candidate> = candidates.to_vec();
    for _ in 0..n {
        if left.is_empty() {
            break;
        }
        let day_ctx = WeekContext {
            colors_today: vec![],
            ..c.clone()
        };
        let best = rank(&left, &day_ctx, jitter).remove(0);
        add_facts(&mut c.week, &best.candidate.facts, 1.0);
        if best.candidate.facts.grams(Group::Fish) >= 50.0 {
            c.fish_days += 1;
        }
        if best.candidate.facts.grams(Group::Legumes) >= 40.0 {
            c.legume_days += 1;
        }
        for ago in c.last_eaten.values_mut() {
            *ago += 1;
        }
        c.last_eaten.insert(best.candidate.id.clone(), 0);
        left.retain(|x| x.id != best.candidate.id);
        out.push(best);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::nutrients::Nutrition;
    use super::*;

    fn facts(g: &[(Group, f64)], plants: &[&str], colors: &[Color]) -> Facts {
        Facts {
            g: g.iter().copied().collect(),
            plants: plants.iter().map(|s| s.to_string()).collect(),
            colors: colors.to_vec(),
            zero: Nutrition::new(),
        }
    }
    fn c(id: &str, f: Facts, treat: bool) -> Candidate {
        Candidate {
            id: id.into(),
            slug: format!("r{id}"),
            title: format!("R{id}"),
            facts: f,
            kcal: Some(500.0),
            treat,
            density: None,
        }
    }
    fn salmon() -> Candidate {
        c(
            "1",
            facts(
                &[(Group::Fish, 150.0), (Group::Veg, 100.0)],
                &["10", "11"],
                &[Color::Green, Color::Orange],
            ),
            false,
        )
    }
    fn beans() -> Candidate {
        c(
            "2",
            facts(
                &[(Group::Legumes, 120.0), (Group::Veg, 200.0)],
                &["12", "13", "14"],
                &[Color::Red, Color::Purple],
            ),
            false,
        )
    }
    fn brownie() -> Candidate {
        c("3", facts(&[(Group::Sweets, 60.0)], &[], &[]), true)
    }
    fn steak() -> Candidate {
        c(
            "4",
            facts(&[(Group::RedMeat, 200.0), (Group::Potato, 200.0)], &[], &[]),
            false,
        )
    }
    fn ids(v: &[Suggestion]) -> Vec<&str> {
        v.iter().map(|s| s.candidate.id.as_str()).collect()
    }

    #[test]
    fn puts_fish_and_legumes_first_when_the_week_lacks_them_treats_last() {
        let ctx = week_context(&[], "2026-11-20", Targets::default(), None);
        let r = rank(&[brownie(), steak(), salmon(), beans()], &ctx, &mut || 0.0);
        let mut first = ids(&r)[..2].to_vec();
        first.sort();
        assert_eq!(first, vec!["1", "2"]);
        assert_eq!(ids(&r).last(), Some(&"3"));
        assert!(
            r.iter()
                .find(|x| x.candidate.id == "1")
                .unwrap()
                .why
                .contains(&Why::Fish)
        );
        let b = &r.iter().find(|x| x.candidate.id == "2").unwrap().why;
        for w in [Why::Legumes, Why::NewPlants, Why::Colors, Why::Greens] {
            assert!(b.contains(&w), "{w:?}");
        }
    }

    #[test]
    fn stops_pushing_fish_once_the_week_has_enough_and_avoids_what_was_just_eaten() {
        let e = |day: &str| BalanceEntry {
            day: day.into(),
            nutrition: Nutrition::new(),
            facts: Some(facts(&[(Group::Fish, 150.0)], &[], &[])),
            tag: None,
        };
        let ctx = week_context(
            &[
                (e("2026-11-18"), Some("1".into())),
                (e("2026-11-19"), Some("1".into())),
            ],
            "2026-11-20",
            Targets::default(),
            None,
        );
        assert_eq!(ctx.fish_days, 2);
        assert_eq!(ctx.last_eaten["1"], 1);
        let r = rank(&[salmon(), steak()], &ctx, &mut || 0.0);
        assert_eq!(r[0].candidate.id, "4");
        assert!(!r[1].why.contains(&Why::Fish));
    }

    #[test]
    fn spreads_a_week_no_repeats_fish_and_legumes_both_in() {
        let ctx = week_context(&[], "2026-11-20", Targets::default(), None);
        let chicken = c(
            "5",
            facts(
                &[(Group::Poultry, 150.0), (Group::Veg, 150.0)],
                &["15"],
                &[Color::Green],
            ),
            false,
        );
        let plan = plan_days(
            &[salmon(), beans(), steak(), brownie(), chicken],
            &ctx,
            4,
            &mut || 0.0,
        );
        let got = ids(&plan);
        assert_eq!(got.iter().collect::<HashSet<_>>().len(), 4);
        assert!(got.contains(&"1") && got.contains(&"2"));
        assert!(!got.contains(&"3"));
    }
}
