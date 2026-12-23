//! What to eat next, from what the last week had too little or too much of: suggestions
//! in the log, things to try for one of Balans' bars with the advice behind it, what is
//! good to have at home (shopping lists), and one recipe to make (Food's
//! `server/suggest.ts` and `suggestionsFor` in `server/log.ts`).
//!
//! What is picked among the good ones follows the day, so a page read again shows the
//! same; `turn` gives others.

use super::App;
use super::library::category;
use super::log::{balance_entry, balance_for};
use super::view::*;
use crate::food::advice::{ADVICE, Advice, advice};
use crate::food::balance::{BarKind, COLORS, Color, Group, day_balance, recipe_facts};
use crate::food::groceries::Grocery;
use crate::food::nutrients::{Nutrition, nutrient};
use crate::food::quality::{density, is_treat};
use crate::food::recipe_nutrition::{Picks, recipe_nutrition};
use crate::food::shopping::name_key;
use crate::food::suggest::{Candidate, Suggestion, WeekContext, Why, rank, week_context};
use crate::food::tools::{RecipeKind, kind_of_tags};
use crate::food::week::{add_days, is_day};
use crate::store::{Error, Result};

/// Categories that make a recipe a lunch or dinner.
const MEAL_TAGS: &[&str] = &[
    "Lunch",
    "Middag",
    "Sallad",
    "Soppa",
    "Vegetariskt",
    "Dinner",
    "Salad",
    "Soup",
    "Vegetarian",
];
/// What is suggested should be a meal.
const NO_MEAL_TAGS: &[&str] = &["Efterrätt", "Snacks", "Bakning", "Dessert", "Baking"];
/// Never eaten for a nutrient, however rich in it.
const NOT_FOR_NUTRIENTS: &[&str] = &["spice", "sauce", "stock", "baking", "drink"];

/// A recipe as something to eat: what a serving brings.
pub(super) struct Dish {
    pub candidate: Candidate,
    pub tags: Vec<String>,
    /// Per serving.
    pub nutrition: Nutrition,
}

impl Dish {
    /// A lunch or dinner, and no treat.
    pub fn is_meal(&self) -> bool {
        self.has_tag(MEAL_TAGS) && !self.candidate.treat
    }

    fn has_tag(&self, tags: &[&str]) -> bool {
        self.tags.iter().any(|t| tags.contains(&t.as_str()))
    }
}

/// A number 0–1 that is the same for the same words.
fn luck(words: &str) -> f64 {
    let h = blake3::hash(words.as_bytes());
    let n = u64::from_le_bytes(h.as_bytes()[..8].try_into().unwrap());
    (n >> 11) as f64 / (1u64 << 53) as f64
}

/// `n` of them, by the luck of the day.
fn some<T>(mut v: Vec<T>, n: usize, seed: &str, id: impl Fn(&T) -> &str) -> Vec<T> {
    v.sort_by(|a, b| {
        luck(&format!("{seed}/{}", id(a))).total_cmp(&luck(&format!("{seed}/{}", id(b))))
    });
    v.truncate(n);
    v
}

fn color_key(c: Color) -> String {
    match c {
        Color::Red => "red",
        Color::Orange => "orange",
        Color::Green => "green",
        Color::Purple => "purple",
        Color::White => "white",
    }
    .into()
}

fn why_key(w: Why) -> &'static str {
    match w {
        Why::Fish => "fish",
        Why::Legumes => "legumes",
        Why::NewPlants => "new_plants",
        Why::Colors => "colors",
        Why::Greens => "greens",
        Why::Nourishing => "nourishing",
        Why::Light => "light",
    }
}

fn recipe_tip(s: Suggestion) -> RecipeTip {
    RecipeTip {
        id: s.candidate.id,
        title: s.candidate.title,
        kcal: s.candidate.kcal,
        // "light" is why it isn't left out, not why to eat it
        why: s
            .why
            .iter()
            .filter(|w| **w != Why::Light)
            .take(2)
            .map(|w| why_key(*w).into())
            .collect(),
        new_plants: s.new_plants as i64,
    }
}

fn food_tip(g: &Grocery, why: &str) -> FoodTip {
    FoodTip {
        id: g.id.clone(),
        name: g.name.clone(),
        color: g.color.clone(),
        why: why.into(),
    }
}

fn advice_view(a: &Advice) -> AdviceView {
    AdviceView {
        title: a.shown()[0].into(),
        text: a.shown()[1].into(),
        measure: a.shown()[2].into(),
        url: a.url(),
    }
}

fn in_group(g: &Grocery, group: &str) -> bool {
    g.food_group.as_deref() == Some(group)
}

/// Livsmedelsverket's advice for adults, all of it.
pub fn all_advice() -> Vec<AdviceView> {
    ADVICE.iter().map(advice_view).collect()
}

impl App {
    /// The recipes one eats (not drinks), counted with my usual kinds.
    pub(super) fn dishes(&mut self) -> Result<Vec<Dish>> {
        let picks = Picks {
            usual: self.usual()?,
            ..Default::default()
        };
        let data = self.data()?;
        Ok(self
            .recipe_cards()?
            .into_iter()
            .filter(|c| kind_of_tags(&c.tags) == RecipeKind::Food)
            .map(|c| {
                let n = recipe_nutrition(&data, &c.id, &picks).per_serving;
                Dish {
                    candidate: Candidate {
                        facts: recipe_facts(&data, &c.id, 1.0, &picks),
                        kcal: n.get("kcal").copied(),
                        treat: is_treat(&n),
                        density: density(&n),
                        slug: String::new(),
                        title: c.title,
                        id: c.id,
                    },
                    tags: c.tags,
                    nutrition: n,
                }
            })
            .collect())
    }

    /// The 7 days up to `day` against my targets, with what is left of the day's goal.
    /// Also whether anything was logged in them.
    fn week_so_far(&mut self, day: &str) -> Result<(WeekContext, bool)> {
        if !is_day(day) {
            return Err(Error::Bad(format!("day {day}")));
        }
        let entries = self.entries(&add_days(day, -6), day)?;
        let eaten: f64 = entries
            .iter()
            .filter(|e| e.day == day)
            .filter_map(|e| e.nutrition.get("kcal"))
            .sum();
        let left = self.profile(day)?.kcal.map(|goal| goal - eaten);
        let list: Vec<_> = entries
            .iter()
            .map(|e| (balance_entry(e), e.recipe_id.clone()))
            .collect();
        Ok((
            week_context(&list, day, self.targets()?, left),
            !entries.is_empty(),
        ))
    }

    /// Vegetables and fruit in a colour, no products.
    fn greens_in(all: &[Grocery], color: Color) -> Vec<&Grocery> {
        all.iter()
            .filter(|g| {
                (in_group(g, "veg") || in_group(g, "fruit"))
                    && g.brand.is_none()
                    && g.color.as_deref().and_then(Color::parse) == Some(color)
            })
            .collect()
    }

    /// "Förslag för dig": recipes that would do me good on `day`, and vegetables and
    /// fruit in the colours I haven't eaten that day.
    pub fn log_tips(&mut self, day: &str) -> Result<LogTips> {
        let (ctx, _) = self.week_so_far(day)?;
        let dishes: Vec<Candidate> = self
            .dishes()?
            .into_iter()
            .filter(|d| !d.candidate.treat && d.candidate.kcal.is_some())
            .map(|d| d.candidate)
            .collect();
        let mut n = 0;
        let ranked = rank(&dishes, &ctx, &mut || {
            n += 1;
            luck(&format!("{day}/{n}"))
        });
        let all = self.groceries()?;
        let foods = COLORS
            .iter()
            .filter(|c| !ctx.colors_today.contains(c))
            .filter_map(|c| {
                let (new, old): (Vec<_>, Vec<_>) = Self::greens_in(&all, *c)
                    .into_iter()
                    .partition(|g| !ctx.week.plants.contains(&g.id));
                some(if new.is_empty() { old } else { new }, 1, day, |g| &g.id).pop()
            })
            .take(4)
            .map(|g| food_tip(g, "color"))
            .collect();
        Ok(LogTips {
            recipes: ranked
                .into_iter()
                .map(recipe_tip)
                .filter(|r| !r.why.is_empty())
                .take(4)
                .collect(),
            foods,
        })
    }

    /// One lunch or dinner to make today: among the five best, the best most often.
    pub fn suggest_recipe(&mut self, today: &str) -> Result<Option<RecipeTip>> {
        let (ctx, _) = self.week_so_far(today)?;
        let meals: Vec<Candidate> = self
            .dishes()?
            .into_iter()
            .filter(Dish::is_meal)
            .map(|d| d.candidate)
            .collect();
        let mut chance = super::collections::chance;
        let mut top = rank(&meals, &ctx, &mut chance);
        top.truncate(5);
        let mut left = chance() * (0..top.len()).map(|i| (5 - i) as f64).sum::<f64>();
        let at = (0..top.len())
            .find(|i| {
                left -= (5 - i) as f64;
                left < 0.0
            })
            .unwrap_or(0);
        Ok((!top.is_empty()).then(|| recipe_tip(top.swap_remove(at))))
    }

    /// One of Balans' bars on `day`: what is in it, the advice it follows, and a few
    /// recipes and foods that would fill it.
    pub fn bar_tips(&mut self, day: &str, key: &str, turn: i64) -> Result<BarTips> {
        if !is_day(day) {
            return Err(Error::Bad(format!("day {day}")));
        }
        let week = self.entries(&add_days(day, -6), day)?;
        let all: Vec<_> = week.iter().map(balance_entry).collect();
        let today: Vec<_> = all.iter().filter(|e| e.day == day).cloned().collect();
        let who = balance_for(&self.profile(day)?, day);
        let b = day_balance(&today, &all, day, &who, &self.targets()?);
        let bar = b
            .sections
            .into_iter()
            .flat_map(|s| s.bars)
            .find(|b| b.key == key)
            .ok_or_else(|| Error::Bad("no such bar".into()))?;
        let eaten = bar.colors.clone().unwrap_or_default();
        let missing: Vec<Color> = match &bar.colors {
            Some(_) => COLORS.into_iter().filter(|c| !eaten.contains(c)).collect(),
            None => vec![],
        };
        let (recipes, foods) = if bar.kind == BarKind::More {
            self.things_to_try(key, &missing, &format!("{day}/{key}/{turn}"))?
        } else {
            (vec![], vec![])
        };
        Ok(BarTips {
            colors: if bar.colors.is_some() {
                COLORS
                    .iter()
                    .map(|c| ColorView {
                        key: color_key(*c),
                        eaten: eaten.contains(c),
                    })
                    .collect()
            } else {
                vec![]
            },
            plants: bar.plants.map(|n| n as i64),
            plants_of: bar.plants_of.map(|n| n as i64),
            days: bar
                .days
                .map(|d| {
                    b.days
                        .iter()
                        .zip(d)
                        .map(|(day, had)| BarDay {
                            day: day.clone(),
                            had,
                        })
                        .collect()
                })
                .unwrap_or_default(),
            processed: bar.processed.filter(|g| *g > 0.0),
            unit: match key.strip_prefix("n:").and_then(nutrient) {
                Some(n) => n.unit.into(),
                None if matches!(key, "fish" | "legumes") => "days".into(),
                None => "g".into(),
            },
            recipes,
            foods,
            advice: advice(&bar.advice).map(advice_view),
        })
    }

    /// A few recipes and foods for a bar, by luck among the good ones.
    fn things_to_try(
        &mut self,
        key: &str,
        missing: &[Color],
        seed: &str,
    ) -> Result<(Vec<LinkView>, Vec<LinkView>)> {
        let data = self.data()?;
        let all = self.groceries()?;
        let mut dishes: Vec<Dish> = self
            .dishes()?
            .into_iter()
            .filter(|d| !d.has_tag(NO_MEAL_TAGS) && !d.candidate.treat)
            .collect();
        // foods with values of their own that aren't sweet
        let mut foods: Vec<(&Grocery, &Nutrition)> = all
            .iter()
            .filter_map(|g| Some((g, data.entry(&g.id)?.nutrition.as_ref()?)))
            .filter(|(g, n)| {
                let v = |k: &str| n.get(k).copied().unwrap_or(0.0);
                g.brand.is_none() && v("addedsugar") * 4.0 <= v("kcal") * 0.17
            })
            .collect();
        let v = |n: &Nutrition, k: &str| n.get(k).copied().unwrap_or(0.0);
        let mut recipes = 3;
        if let Some(k) = key.strip_prefix("n:") {
            // the richest for their energy
            let rich = |n: &Nutrition| v(n, k) / v(n, "kcal");
            recipes = 2;
            dishes.retain(|d| v(&d.nutrition, "kcal") >= 100.0 && v(&d.nutrition, k) > 0.0);
            dishes.sort_by(|a, b| rich(&b.nutrition).total_cmp(&rich(&a.nutrition)));
            dishes.truncate(12);
            foods.retain(|(g, n)| {
                v(n, "kcal") >= 15.0 && v(n, k) > 0.0 && !NOT_FOR_NUTRIENTS.contains(&category(g))
            });
            foods.sort_by(|a, b| rich(b.1).total_cmp(&rich(a.1)));
            foods.truncate(10);
        } else {
            let grams = |d: &Dish, g: Group| d.candidate.facts.grams(g);
            match key {
                "greens" => {
                    dishes.retain(|d| grams(d, Group::Veg) + grams(d, Group::Fruit) >= 150.0);
                    let want = if missing.is_empty() {
                        &COLORS[..]
                    } else {
                        missing
                    };
                    foods.retain(|(g, _)| {
                        (in_group(g, "veg") || in_group(g, "fruit"))
                            && g.color
                                .as_deref()
                                .and_then(Color::parse)
                                .is_some_and(|c| want.contains(&c))
                    });
                }
                "wholegrain" => {
                    dishes.retain(|d| v(&d.nutrition, "wholegrain") >= 15.0);
                    foods.retain(|(_, n)| v(n, "wholegrain") >= 50.0);
                }
                "nuts" => {
                    dishes.retain(|d| grams(d, Group::Nuts) > 0.0);
                    foods.retain(|(g, n)| in_group(g, "nuts") && v(n, "salt") < 1.0);
                }
                "fish" => {
                    dishes.retain(|d| grams(d, Group::Fish) >= 50.0);
                    foods.retain(|(g, n)| in_group(g, "fish") && v(n, "salt") < 1.5);
                }
                "legumes" => {
                    dishes.retain(|d| grams(d, Group::Legumes) >= 30.0);
                    foods.retain(|(g, _)| in_group(g, "legumes"));
                }
                _ => return Ok((vec![], vec![])),
            }
        }
        Ok((
            some(dishes, recipes, seed, |d| &d.candidate.id)
                .into_iter()
                .map(|d| LinkView {
                    id: d.candidate.id,
                    title: d.candidate.title,
                })
                .collect(),
            some(foods, 3, seed, |(g, _)| &g.id)
                .into_iter()
                .map(|(g, _)| LinkView {
                    id: g.id.clone(),
                    title: g.name.clone(),
                })
                .collect(),
        ))
    }

    /// "Bra att ha hemma" on a shopping list: fish and legumes when the week has too few
    /// days of them, vegetables and fruit in colours it hasn't had, then others not
    /// eaten in it. Nothing already on the list, and nothing without a week to go by.
    pub fn list_tips(&mut self, list: &str, today: &str) -> Result<Vec<FoodTip>> {
        const MAX: usize = 5;
        let view = self.list(list)?;
        let (ctx, logged) = self.week_so_far(today)?;
        if !logged {
            return Ok(vec![]);
        }
        let on: std::collections::HashSet<String> = view
            .sections
            .iter()
            .flat_map(|s| &s.items)
            .chain(&view.done)
            .map(|i| name_key(&i.name))
            .collect();
        let all = self.groceries()?;
        let free: Vec<&Grocery> = all
            .iter()
            .filter(|g| {
                g.brand.is_none()
                    && ["veg", "fruit", "legumes", "fish"]
                        .iter()
                        .any(|x| in_group(g, x))
                    && !on.contains(&name_key(&g.name))
            })
            .collect();
        // the whole list in the day's order: what is taken makes room for the next
        let free = some(free, usize::MAX, today, |g| &g.id);
        let new = |g: &&&Grocery| !ctx.week.plants.contains(&g.id);
        let mut out: Vec<FoodTip> = vec![];
        let mut add = |g: Option<&&Grocery>, why: &str| {
            if let Some(g) = g
                && out.len() < MAX
                && !out.iter().any(|x| x.id == g.id)
            {
                out.push(food_tip(g, why));
            }
        };
        if (ctx.fish_days as f64) < ctx.targets.fish {
            add(free.iter().find(|g| in_group(g, "fish")), "fish");
        }
        if (ctx.legume_days as f64) < ctx.targets.legumes {
            add(free.iter().find(|g| in_group(g, "legumes")), "legumes");
        }
        let greens = |g: &&&Grocery| in_group(g, "veg") || in_group(g, "fruit");
        for c in COLORS.iter().filter(|c| !ctx.week.colors.contains(c)) {
            add(
                free.iter()
                    .filter(greens)
                    .filter(new)
                    .find(|g| g.color.as_deref().and_then(Color::parse) == Some(*c)),
                "color",
            );
        }
        for g in free.iter().filter(greens).filter(new).take(MAX) {
            add(Some(g), "plants");
        }
        Ok(out)
    }
}
