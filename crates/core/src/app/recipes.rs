//! Recipes: the list, a recipe's page scaled to the servings wanted, and editing
//! as text (Food's `server/recipes.ts` and the recipe page).

use std::collections::{HashMap, HashSet};

use rusqlite::OptionalExtension;
use serde_json::json;

use super::log::{nutrition_view, picks_of};
use super::photos::RECIPE;
use super::picks::read_picks;
use super::tips::color_key;
use super::view::*;
use super::{App, now, text};
use crate::food::alternatives::{AltRow, order_alternatives};
use crate::food::balance::{brings, points, recipe_facts};
use crate::food::editor::{
    IngredientRow, StepRow, ingredient_line, parse_ingredients, parse_steps, to_text,
};
use crate::food::format::{Lang, js_number, lang, quantity, say, servings_step, unit_label};
use crate::food::groceries::{Grocery, find_grocery, shown_name};
use crate::food::quality::is_treat;
use crate::food::recipe_nutrition::{LineResult, LineStatus, summary};
use crate::food::refs::{RefIngredient, Segment, follow_pick, in_sentence, ref_shown, split_refs};
use crate::food::shopping::name_key;
use crate::food::slug::{free_slug, slugify};
use crate::food::sv;
use crate::food::tools::{RecipeKind, kind_of_tags, tool_line};
use crate::food::yields::{parse_yield_amount, yield_label, yield_text};
use crate::store::{Error, Fields, Result, new_id};

/// A stored ingredient line with its id.
pub(super) struct Line {
    pub(super) id: String,
    pub(super) row: IngredientRow,
    alternative_of: Option<String>,
}

impl AltRow for IngredientRow {
    fn alternative_of(&self) -> Option<usize> {
        self.alternative_of
    }
    fn set_alternative_of(&mut self, at: Option<usize>) {
        self.alternative_of = at;
    }
    fn section(&self) -> Option<&str> {
        self.section.as_deref()
    }
    fn set_section(&mut self, section: Option<String>) {
        self.section = section;
    }
}

/// How the editor writes an alternative to the line above: "eller 12½ g jäst".
const OR: [&str; 2] = ["eller ", "or "];

pub(super) fn line_text(r: &IngredientRow) -> String {
    let l = ingredient_line(
        r.quantity_min,
        r.quantity_max,
        r.unit.as_deref(),
        &r.name,
        r.note.as_deref(),
    );
    if r.alternative_of.is_some() {
        format!("{}{l}", say(OR[0], OR[1]))
    } else {
        l
    }
}

/// "food" or "drink", which follows the categories.
pub(super) fn kind_for(tags: &[&String]) -> &'static str {
    if kind_of_tags(tags) == RecipeKind::Drink {
        "drink"
    } else {
        "food"
    }
}

/// Lines as a recipe's page shows them, `f` times as much; nothing picked or counted.
fn sections_of(lines: &[Line], f: f64) -> Vec<IngredientSection> {
    let mut out: Vec<IngredientSection> = vec![];
    for (i, l) in lines.iter().enumerate() {
        let g = &l.row;
        if out.last().is_none_or(|s| s.name != g.section) {
            out.push(IngredientSection {
                name: g.section.clone(),
                lines: vec![],
            });
        }
        let (min, max) = (g.quantity_min.map(|q| q * f), g.quantity_max.map(|q| q * f));
        let many = max.or(min).is_some_and(|q| q > 1.0);
        let amount = min.map_or(String::new(), |q| {
            let n = quantity(q, max, g.unit.as_deref(), lang());
            match &g.unit {
                Some(u) => format!("{n} {}", unit_label(u, lang(), many)),
                None => n,
            }
        });
        let alternative = g.alternative_of.is_some();
        let name = if g.sub_recipe.is_some() {
            g.name.clone()
        } else {
            shown_name(&g.name, g.plural.as_deref(), max.or(min), g.unit.as_deref())
        };
        out.last_mut().unwrap().lines.push(IngredientLine {
            id: l.id.clone(),
            name: if alternative {
                in_sentence(&name, false)
            } else {
                name
            },
            amount,
            note: g.note.clone(),
            alternative,
            recipe_id: g.sub_recipe.clone(),
            grocery_id: g.grocery_id.clone(),
            at: g.alternative_of.unwrap_or(i) as i64,
            choices: false,
            used: true,
            kind: None,
            kinds: false,
            kcal: None,
            pick: None,
            delta: String::new(),
            sub: vec![],
        });
    }
    out
}

impl App {
    /// A slug no other recipe has.
    pub(super) fn new_slug(&self, title: &str) -> Result<String> {
        let mut st = self
            .store
            .conn()
            .prepare_cached("SELECT slug FROM recipe WHERE slug IS NOT NULL")?;
        let taken = st
            .query_map([], |r| r.get(0))?
            .collect::<std::result::Result<HashSet<String>, _>>()?;
        Ok(free_slug(&slugify(title), &taken))
    }

    pub(super) fn tags_by_recipe(&self) -> Result<HashMap<String, Vec<String>>> {
        let mut out: HashMap<String, Vec<String>> = HashMap::new();
        let mut st = self.store.conn().prepare_cached("SELECT recipe_id, tag FROM recipe_tag WHERE deleted = 0 AND recipe_id IS NOT NULL AND tag IS NOT NULL ORDER BY tag")?;
        for r in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
            let (id, tag) = r?;
            out.entry(id).or_default().push(tag);
        }
        Ok(out)
    }

    /// Every recipe as a card, by title, without kcal (`browse_cards` adds it).
    pub(super) fn recipe_cards(&self) -> Result<Vec<RecipeCard>> {
        let mut tags = self.tags_by_recipe()?;
        let mut st = self.store.conn().prepare_cached(
            "SELECT r.id, r.title, r.minutes, s.stars,
               p.blob, p.rotation, p.crop
             FROM recipe r LEFT JOIN rating s ON s.id = r.id AND s.deleted = 0
             LEFT JOIN recipe_image p ON p.id = (SELECT id FROM recipe_image i WHERE i.recipe_id = r.id AND i.deleted = 0 ORDER BY position, id LIMIT 1)
             WHERE r.deleted = 0",
        )?;
        let rows = st.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, Option<String>>(1)?,
                r.get::<_, Option<i64>>(2)?,
                r.get::<_, Option<i64>>(3)?,
                r.get::<_, Option<String>>(4)?,
                r.get::<_, Option<i64>>(5)?,
                r.get::<_, Option<String>>(6)?,
            ))
        })?;
        let mut out = vec![];
        for r in rows {
            let (id, title, minutes, stars, blob, rotation, crop) = r?;
            out.push(RecipeCard {
                tags: tags.remove(&id).unwrap_or_default(),
                id,
                title: title.unwrap_or_default(),
                minutes,
                kcal: None,
                stars,
                value: None,
                points: None,
                colors: vec![],
                treat: false,
                grade: String::new(),
                saved: false,
                photo: self.photo_view(blob, rotation, crop),
            });
        }
        out.sort_by(|a, b| sv::cmp(&a.title, &b.title));
        Ok(out)
    }

    /// The categories in use, most recipes first.
    pub fn recipe_tags(&self) -> Result<Vec<TagCount>> {
        let mut st = self.store.conn().prepare_cached(
            "SELECT t.tag, count(*) AS n FROM recipe_tag t JOIN recipe r ON r.id = t.recipe_id
             WHERE t.deleted = 0 AND r.deleted = 0 AND t.tag IS NOT NULL GROUP BY t.tag ORDER BY n DESC, t.tag",
        )?;
        let v = st
            .query_map([], |r| {
                Ok(TagCount {
                    tag: r.get(0)?,
                    count: r.get(1)?,
                })
            })?
            .collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    pub(super) fn lines(&self, recipe: &str) -> Result<Vec<Line>> {
        let mut st = self.store.conn().prepare_cached(
            "SELECT i.id, i.section, i.quantity_min, i.quantity_max, i.unit, i.name, i.note, i.original, i.shop_section, i.grocery_id, i.sub_recipe_id, i.alternative_of, g.name, g.plural
             FROM ingredient i LEFT JOIN grocery g ON g.id = i.grocery_id AND g.deleted = 0
             WHERE i.recipe_id = ?1 AND i.deleted = 0 ORDER BY i.position, i.id",
        )?;
        let rows = st.query_map([recipe], |r| {
            let own: Option<String> = r.get(5)?;
            Ok(Line {
                id: r.get(0)?,
                row: IngredientRow {
                    section: r.get(1)?,
                    quantity_min: r.get(2)?,
                    quantity_max: r.get(3)?,
                    unit: r.get(4)?,
                    // the library's name for it, when it is a library entry
                    name: r.get::<_, Option<String>>(12)?.or(own).unwrap_or_default(),
                    note: r.get(6)?,
                    original: r.get::<_, Option<String>>(7)?.unwrap_or_default(),
                    shop_section: r.get(8)?,
                    grocery_id: r.get(9)?,
                    new_grocery: None,
                    plural: r.get(13)?,
                    sub_recipe: r.get(10)?,
                    alternative_of: None,
                },
                alternative_of: r.get(11)?,
            })
        })?;
        let mut out = rows.collect::<std::result::Result<Vec<_>, _>>()?;
        let at: HashMap<String, usize> = out
            .iter()
            .enumerate()
            .map(|(i, l)| (l.id.clone(), i))
            .collect();
        for l in &mut out {
            l.row.alternative_of = l.alternative_of.as_ref().and_then(|a| at.get(a).copied());
        }
        Ok(out)
    }

    pub(super) fn steps(&self, recipe: &str) -> Result<Vec<(String, StepRow)>> {
        let mut st = self.store.conn().prepare_cached("SELECT id, section, text, numbered FROM step WHERE recipe_id = ?1 AND deleted = 0 ORDER BY position, id")?;
        let v = st
            .query_map([recipe], |r| {
                Ok((
                    r.get(0)?,
                    StepRow {
                        section: r.get(1)?,
                        text: r.get::<_, Option<String>>(2)?.unwrap_or_default(),
                        numbered: r.get::<_, i64>(3)? != 0,
                    },
                ))
            })?
            .collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    /// How it is made: the steps in their sections, their references `f` times as much,
    /// and pointing at what `used` says a line is made with.
    fn method(
        &self,
        id: &str,
        lines: &[Line],
        tools: &[DraftTool],
        f: f64,
        used: &dyn Fn(usize) -> usize,
    ) -> Result<Vec<MethodSection>> {
        let refs: Vec<RefIngredient> = lines
            .iter()
            .map(|l| RefIngredient {
                name: l.row.name.clone(),
                quantity_min: l.row.quantity_min,
                quantity_max: l.row.quantity_max,
                unit: l.row.unit.clone(),
                plural: l.row.plural.clone(),
                alternative_of: l.row.alternative_of,
            })
            .collect();
        let mut method: Vec<MethodSection> = vec![];
        for (_, s) in self.steps(id)? {
            if method.last().is_none_or(|m| m.name != s.section) {
                method.push(MethodSection {
                    name: s.section.clone(),
                    steps: vec![],
                });
            }
            let sec = method.last_mut().unwrap();
            let number = s
                .numbered
                .then(|| sec.steps.iter().filter(|x| x.number.is_some()).count() as i64 + 1);
            let plain = |text: String, reference: bool| MethodPart {
                text,
                reference,
                line: None,
                recipe_id: None,
                unknown: false,
            };
            let parts = split_refs(&s.text, &refs)
                .into_iter()
                .map(|p| match p {
                    Segment::Text(text) => plain(text, false),
                    Segment::Ref(r) => match r.i {
                        Some(i) => {
                            let to = follow_pick(&r, used);
                            MethodPart {
                                text: ref_shown(&refs, to.i.unwrap_or(i), &to, f, lang()),
                                reference: true,
                                line: Some(lines[i].id.clone()),
                                recipe_id: lines[i].row.sub_recipe.clone(),
                                unknown: false,
                            }
                        }
                        // not an ingredient: one of the tools, or just its words
                        None => {
                            let name = r
                                .raw
                                .split(['|', '#', '*'])
                                .next()
                                .unwrap_or("")
                                .trim()
                                .to_string();
                            let tool = tools.iter().any(|t| name_key(&t.name) == name_key(&name));
                            plain(r.label.unwrap_or_else(|| in_sentence(&name, r.start)), tool)
                        }
                    },
                })
                .collect();
            sec.steps.push(MethodStep { number, parts });
        }
        Ok(method)
    }

    /// A recipe's page, its amounts for `servings` (None = as written), counted with
    /// the alternatives and kinds in `picks`.
    pub fn recipe(
        &mut self,
        id: &str,
        servings: Option<f64>,
        picks: Option<&str>,
    ) -> Result<RecipeView> {
        self.must_exist("recipe", id)?;
        let track = self.track()?;
        let (title, description, base, max, unit, minutes) = self.store.conn().query_row("SELECT title, description, servings, servings_max, yield_unit, minutes FROM recipe WHERE id = ?1", [id], |r| {
            Ok((r.get::<_, Option<String>>(0)?, r.get::<_, Option<String>>(1)?, r.get::<_, Option<f64>>(2)?, r.get::<_, Option<f64>>(3)?, r.get::<_, Option<String>>(4)?, r.get::<_, Option<i64>>(5)?))
        })?;
        let base_n = base.filter(|b| *b > 0.0).unwrap_or(0.0);
        let shown = servings
            .filter(|s| *s > 0.0 && base_n > 0.0)
            .unwrap_or(base_n);
        let f = if base_n > 0.0 { shown / base_n } else { 1.0 };
        let lines = self.lines(id)?;
        let made = self.made("recipe", id)?;
        let p = read_picks(picks)?;
        let n = made.count(&p);
        let tools = self.recipe_tools(id)?;

        // the recipes used in it: their lines fold out under this one's, their method too
        let mut subs: HashMap<String, SubMethod> = HashMap::new();
        let mut order: Vec<String> = vec![];
        let mut sub_lines: HashMap<usize, Vec<IngredientLine>> = HashMap::new();
        for (i, l) in lines.iter().enumerate() {
            let Some(sub) = l.row.sub_recipe.clone().filter(|s| s != id) else {
                continue;
            };
            let row: Option<(Option<String>, Option<f64>)> = self
                .store
                .conn()
                .prepare_cached("SELECT title, servings FROM recipe WHERE id = ?1 AND deleted = 0")?
                .query_row([&sub], |r| Ok((r.get(0)?, r.get(1)?)))
                .optional()?;
            let Some((title, servings)) = row else {
                continue;
            };
            let used = l.row.quantity_min.map(|q| q * f);
            let of = servings.filter(|s| *s > 0.0);
            let sf = used.map_or(f, |u| of.map_or(u, |s| u / s));
            let theirs = self.lines(&sub)?;
            sub_lines.insert(
                i,
                sections_of(&theirs, sf)
                    .into_iter()
                    .flat_map(|s| s.lines)
                    .collect(),
            );
            if !subs.contains_key(&sub) {
                let sections = self.method(&sub, &theirs, &[], sf, &|i| i)?;
                if !sections.is_empty() {
                    order.push(sub.clone());
                    subs.insert(
                        sub.clone(),
                        SubMethod {
                            id: sub,
                            title: title.unwrap_or_default(),
                            servings: used,
                            sections,
                            in_steps: false,
                        },
                    );
                }
            }
        }

        // what a serving would change by with another pick
        let delta = |key: &str, at: i64| -> String {
            made.picked(&p, at, key)
                .map_or(String::new(), |q| made.delta((&n, &p), &q, track.points))
        };
        let mut ingredients = sections_of(&lines, f);
        let every = ingredients.iter_mut().flat_map(|s| &mut s.lines);
        for (i, x) in every.enumerate() {
            let g = &lines[i].row;
            let counted = n.lines.iter().find(|c| c.position == x.at);
            x.used = counted.is_none_or(|c| c.used == i as i64);
            x.kinds = !made.kinds(g.grocery_id.as_deref()).is_empty();
            x.choices = !x.alternative
                && (lines.iter().any(|y| y.row.alternative_of == Some(i)) || x.kinds);
            x.kind = counted
                .filter(|c| x.used && c.grocery_id != g.grocery_id)
                .and_then(|c| made.data.groceries.get(c.grocery_id.as_ref()?))
                .map(|k| k.name.clone());
            x.kcal = counted
                .filter(|c| x.used && matches!(c.status, LineStatus::Counted | LineStatus::Sub))
                .and_then(|c| c.kcal)
                .map(|k| k * f)
                .filter(|_| track.kcal);
            if !x.used {
                let key = format!("alt:{i}");
                x.delta = delta(&key, x.at);
                x.pick = Some(key);
            }
            x.sub = sub_lines.remove(&i).unwrap_or_default();
        }

        // the method follows what is picked: {grädde} is "1 burk kokosmjölk"
        let used = |i: usize| {
            if lines.get(i).is_none_or(|l| l.row.alternative_of.is_some()) {
                return i;
            }
            n.lines
                .iter()
                .find(|c| c.position == i as i64)
                .map_or(i, |c| c.used as usize)
        };
        let mut method = self.method(id, &lines, &tools, f, &used)?;
        for part in method
            .iter_mut()
            .flat_map(|s| &mut s.steps)
            .flat_map(|s| &mut s.parts)
        {
            match part.recipe_id.as_ref().and_then(|r| subs.get_mut(r)) {
                Some(m) => m.in_steps = true,
                None => part.recipe_id = None,
            }
        }
        let sub_methods = order.into_iter().filter_map(|r| subs.remove(&r)).collect();

        let name_of = |c: &LineResult| {
            c.grocery_id
                .as_ref()
                .and_then(|g| made.data.groceries.get(g))
                .map(|g| g.name.clone())
                .or_else(|| lines.get(c.used as usize).map(|l| l.row.name.clone()))
                .map_or(String::new(), |n| in_sentence(&n, false))
        };
        let missing = n
            .lines
            .iter()
            .filter(|c| matches!(c.status, LineStatus::NoValues | LineStatus::NoWeight))
            .map(|c| MissingLine {
                grocery_id: c.grocery_id.clone(),
                name: name_of(c),
                values: c.status == LineStatus::NoValues,
            })
            .collect();
        let swapped = n
            .lines
            .iter()
            .filter(|c| c.used != c.position)
            .filter_map(|c| {
                let name = |i: i64| Some(in_sentence(&lines.get(i as usize)?.row.name, false));
                let (now, was) = (name(c.used)?, name(c.position)?);
                Some(
                    say("%1 i stället för %2", "%1 instead of %2")
                        .replace("%1", &now)
                        .replace("%2", &was),
                )
            })
            .collect();
        let sum = summary(&n);
        let facts = (sum.is_some() && (track.points || track.balance))
            .then(|| recipe_facts(&made.data, id, 1.0, &picks_of(&made.usual, Some(&p))));
        let tags = self.tags_by_recipe()?.remove(id).unwrap_or_default();
        let drink = kind_for(&tags.iter().collect::<Vec<_>>()) == "drink";
        let photos = {
            let mut st = self.store.conn().prepare_cached("SELECT blob, rotation, crop FROM recipe_image WHERE recipe_id = ?1 AND deleted = 0 ORDER BY position, id")?;
            let v: Vec<(Option<String>, Option<i64>, Option<String>)> = st
                .query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                .collect::<std::result::Result<_, _>>()?;
            v.into_iter()
                .filter_map(|(blob, turn, crop)| self.photo_view(blob, turn, crop))
                .collect()
        };
        let mut used_in: Vec<LinkView> = {
            let mut st = self.store.conn().prepare_cached(
                "SELECT DISTINCT r.id, r.title FROM ingredient i JOIN recipe r ON r.id = i.recipe_id WHERE i.sub_recipe_id = ?1 AND i.deleted = 0 AND r.deleted = 0",
            )?;
            st.query_map([id], |r| {
                Ok(LinkView {
                    id: r.get(0)?,
                    title: r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                })
            })?
            .collect::<std::result::Result<_, _>>()?
        };
        used_in.sort_by(|a, b| sv::cmp(&a.title, &b.title));
        Ok(RecipeView {
            id: id.into(),
            title: title.unwrap_or_default(),
            description: description.unwrap_or_default(),
            tags,
            minutes,
            yield_text: yield_text(base, max, unit.as_deref(), lang()),
            servings: shown,
            step: servings_step(base_n),
            servings_label: yield_label(unit.as_deref(), lang(), shown != 1.0),
            stars: self
                .one(
                    "SELECT stars FROM rating WHERE id = ?1 AND deleted = 0",
                    [id],
                )?
                .unwrap_or(0),
            photos,
            ingredients,
            method,
            tools: tools
                .iter()
                .map(|t| LinkView {
                    id: t.id.clone(),
                    title: tool_line(&t.name, t.quantity),
                })
                .collect(),
            kcal: sum.as_ref().map(|s| s.kcal).filter(|_| track.kcal),
            nutrition: sum
                .as_ref()
                .and_then(|_| nutrition_view(&n.per_serving, false)),
            points: facts
                .as_ref()
                .filter(|_| track.points)
                .map(|x| points(&n.per_serving, &x.zero)),
            brings: facts.as_ref().filter(|_| track.balance).map(|x| {
                let b = brings(x, &n.per_serving);
                BringsView {
                    greens: b.greens,
                    colors: b.colors.into_iter().map(color_key).collect(),
                    plants: b.plants as i64,
                }
            }),
            treat: sum.is_some() && is_treat(&n.per_serving),
            alcohol: (drink && sum.is_some())
                .then(|| n.per_serving.get("alcohol").copied().unwrap_or(0.0)),
            total_kcal: n
                .total
                .get("kcal")
                .copied()
                .filter(|_| base_n > 0.0 && sum.is_some()),
            missing,
            swapped,
            sub_methods,
            counted: n.counted as i64,
            countable: n.of as i64,
            used_in,
            saved: self.is_saved(id)?,
        })
    }

    /// My stars for a recipe, 1–5; 0 takes them away.
    pub fn rate(&mut self, recipe: &str, stars: i64) -> Result<()> {
        self.must_exist("recipe", recipe)?;
        match stars {
            0 => self.store.delete("rating", recipe),
            1..=5 => self.store.write(
                "rating",
                recipe,
                &[("deleted", json!(0)), ("stars", json!(stars))],
            ),
            _ => Err(Error::Bad("stars".into())),
        }
    }

    // ------------------------------------------------------------ editing as text

    /// A recipe as the editor shows it; without an id, an empty one.
    pub fn recipe_draft(&self, id: Option<&str>) -> Result<RecipeDraft> {
        let Some(id) = id else {
            return Ok(RecipeDraft {
                id: None,
                title: String::new(),
                description: String::new(),
                servings: "4".into(),
                yield_unit: "portion".into(),
                minutes: None,
                tags: vec![],
                ingredients: String::new(),
                lines: Some(vec![]),
                method: String::new(),
                tools: vec![],
                photos: vec![],
            });
        };
        self.must_exist("recipe", id)?;
        let mut rows: Vec<IngredientRow> = self.lines(id)?.into_iter().map(|l| l.row).collect();
        for r in &mut rows {
            r.original = line_text(r);
        }
        let steps: Vec<StepRow> = self.steps(id)?.into_iter().map(|(_, s)| s).collect();
        let t = to_text(&rows, &steps);
        let num = |v: f64| match lang() {
            Lang::Sv => js_number(v).replace('.', ","),
            Lang::En => js_number(v),
        };
        Ok(self.store.conn().query_row("SELECT title, description, servings, servings_max, yield_unit, minutes FROM recipe WHERE id = ?1", [id], |r| {
            let (min, max): (Option<f64>, Option<f64>) = (r.get(2)?, r.get(3)?);
            Ok(RecipeDraft {
                id: Some(id.into()),
                title: r.get::<_, Option<String>>(0)?.unwrap_or_default(),
                description: r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                servings: match (min, max) {
                    (Some(a), Some(b)) => format!("{}-{}", num(a), num(b)),
                    (Some(a), None) => num(a),
                    _ => String::new(),
                },
                yield_unit: r.get::<_, Option<String>>(4)?.unwrap_or_else(|| "portion".into()),
                minutes: r.get(5)?,
                tags: vec![],
                ingredients: t.ingredients.clone(),
                lines: None,
                method: t.steps.clone(),
                tools: vec![],
                photos: vec![],
            })
        })?)
        .and_then(|mut d| {
            d.tags = self.tags_by_recipe()?.remove(id).unwrap_or_default();
            d.tools = self.recipe_tools(id)?;
            d.photos = self.draft_photos(RECIPE, id)?;
            d.lines = Some(
                self.lines(id)?
                    .into_iter()
                    .map(|l| self.draft_line(l.id, &l.row))
                    .collect::<Result<_>>()?,
            );
            Ok(d)
        })
    }

    /// Saves a recipe; returns its id. In ingredients as text, lines that are the same, or are
    /// about the same ingredient, keep their id and everything the text doesn't show
    /// (the library entry, a recipe used here, the store section); a new line is
    /// linked to the library entry with its name.
    pub fn save_recipe(&mut self, d: &RecipeDraft) -> Result<String> {
        let title = d.title.trim();
        if title.is_empty() {
            return Err(Error::Bad("title".into()));
        }
        let made = match d.servings.trim() {
            "" => None,
            s => Some(parse_yield_amount(s).ok_or_else(|| Error::Bad("servings".into()))?),
        };
        if let Some(id) = &d.id {
            self.must_exist("recipe", id)?;
        }
        let (old_lines, old_steps) = match &d.id {
            Some(id) => (self.lines(id)?, self.steps(id)?),
            None => (vec![], vec![]),
        };
        let id = d.id.clone().unwrap_or_else(new_id);
        let groceries = self.groceries()?;
        let mut out: Vec<Fields> = vec![];

        // ---- the recipe itself
        let tags: HashSet<String> = d
            .tags
            .iter()
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty())
            .collect();
        let kind = kind_for(&tags.iter().collect::<Vec<_>>());
        let mut fields = vec![
            ("deleted", json!(0)),
            ("title", json!(title)),
            ("description", text(&d.description)),
            ("servings", json!(made.map(|m| m.0))),
            ("servings_max", json!(made.and_then(|m| m.1))),
            ("yield_unit", text(&d.yield_unit)),
            ("minutes", json!(d.minutes.filter(|m| *m > 0))),
            ("kind", json!(kind)),
            ("updated_at", json!(now())),
        ];
        if d.id.is_none() {
            fields.push(("slug", json!(self.new_slug(title)?)));
            fields.push(("created_at", json!(now())));
        }
        out.push(("recipe", id.clone(), fields));
        let before: HashSet<String> = self
            .tags_by_recipe()?
            .remove(&id)
            .unwrap_or_default()
            .into_iter()
            .collect();
        for t in tags.difference(&before) {
            out.push((
                "recipe_tag",
                format!("{id}/{t}"),
                vec![
                    ("deleted", json!(0)),
                    ("recipe_id", json!(id)),
                    ("tag", json!(t)),
                ],
            ));
        }
        for t in before.difference(&tags) {
            out.push((
                "recipe_tag",
                format!("{id}/{t}"),
                vec![("deleted", json!(1))],
            ));
        }

        // ---- ingredients
        let ordered = match &d.lines {
            Some(lines) => self.rows_of(lines)?,
            None => rows_from_text(&d.ingredients, &old_lines, &groceries),
        };
        for (i, r) in ordered.iter().enumerate() {
            let alt = r.alternative_of.map(|a| ordered[a].original.clone());
            out.push((
                "ingredient",
                r.original.clone(),
                vec![
                    ("deleted", json!(0)),
                    ("recipe_id", json!(id)),
                    ("position", json!(i)),
                    ("section", json!(r.section)),
                    ("quantity_min", json!(r.quantity_min)),
                    ("quantity_max", json!(r.quantity_max)),
                    ("unit", json!(r.unit)),
                    ("name", json!(r.name)),
                    ("note", json!(r.note)),
                    (
                        "original",
                        json!(line_text(&IngredientRow {
                            alternative_of: None,
                            ..r.clone()
                        })),
                    ),
                    ("shop_section", json!(r.shop_section)),
                    ("grocery_id", json!(r.grocery_id)),
                    ("sub_recipe_id", json!(r.sub_recipe)),
                    ("alternative_of", json!(alt)),
                ],
            ));
        }
        let kept: HashSet<&String> = ordered.iter().map(|r| &r.original).collect();
        for l in old_lines.iter().filter(|l| !kept.contains(&l.id)) {
            out.push(("ingredient", l.id.clone(), vec![("deleted", json!(1))]));
        }

        // ---- steps: the same text keeps its row, else the row at the same place
        let steps = parse_steps(&d.method);
        let mut left: Vec<Option<&(String, StepRow)>> = old_steps.iter().map(Some).collect();
        let mut ids: Vec<Option<String>> = steps
            .iter()
            .map(|s| {
                left.iter_mut()
                    .find(|o| o.is_some_and(|o| o.1.text == s.text))
                    .and_then(Option::take)
                    .map(|o| o.0.clone())
            })
            .collect();
        for (i, slot) in ids.iter_mut().enumerate() {
            if slot.is_none() {
                *slot = left.get_mut(i).and_then(Option::take).map(|o| o.0.clone());
            }
        }
        for (i, (s, sid)) in steps.iter().zip(ids).enumerate() {
            out.push((
                "step",
                sid.unwrap_or_else(new_id),
                vec![
                    ("deleted", json!(0)),
                    ("recipe_id", json!(id)),
                    ("position", json!(i)),
                    ("section", json!(s.section)),
                    ("text", json!(s.text)),
                    ("numbered", json!(i64::from(s.numbered))),
                ],
            ));
        }
        for o in left.into_iter().flatten() {
            out.push(("step", o.0.clone(), vec![("deleted", json!(1))]));
        }

        out.extend(self.tool_changes(&id, &d.tools)?);
        let photos_before = self.draft_photos(RECIPE, &id)?;
        out.extend(self.photo_changes(RECIPE, &id, &d.photos)?);
        self.store.write_changed(&out)?;
        self.drop_unused_photos(&photos_before)?;
        self.kitchen_changed();
        Ok(id)
    }

    pub fn delete_recipe(&mut self, id: &str) -> Result<()> {
        self.must_exist("recipe", id)?;
        self.store.delete("recipe", id)?;
        self.kitchen_changed();
        Ok(())
    }
}

/// "eller 12½ g jäst" -> "12½ g jäst"
fn strip_or(line: &str) -> Option<&str> {
    OR.iter().find_map(|or| {
        let (head, rest) = line.split_at_checked(or.len())?;
        (head.to_lowercase() == *or && !rest.trim().is_empty()).then(|| rest.trim())
    })
}

/// Ingredients written as text: "eller …" is an alternative to the last line that isn't
/// one. The rows' ids are in `original`.
fn rows_from_text(typed: &str, old_lines: &[Line], groceries: &[Grocery]) -> Vec<IngredientRow> {
    let plain: String = typed
        .lines()
        .map(|l| l.trim_start())
        .map(|l| strip_or(l).unwrap_or(l).to_string() + "\n")
        .collect();
    let is_alt: Vec<bool> = typed
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !(l.starts_with("##") && !l[2..].trim().is_empty()))
        .map(|l| strip_or(l).is_some())
        .collect();
    let mut rows = parse_ingredients(&plain);
    let mut main = None;
    for (i, r) in rows.iter_mut().enumerate() {
        if is_alt.get(i).copied().unwrap_or(false) && main.is_some() {
            r.alternative_of = main;
        } else {
            main = Some(i);
        }
    }
    let mut free: Vec<Option<&Line>> = old_lines.iter().map(Some).collect();
    let mut take = |same: &dyn Fn(&Line) -> bool| {
        free.iter_mut()
            .find(|l| l.is_some_and(same))
            .and_then(Option::take)
    };
    // exactly the same lines first, then the same ingredient with another amount
    let mut old: Vec<Option<&Line>> = rows
        .iter()
        .map(|r| {
            take(&|l| {
                line_text(&IngredientRow {
                    alternative_of: None,
                    ..l.row.clone()
                }) == line_text(&IngredientRow {
                    alternative_of: None,
                    ..r.clone()
                })
            })
        })
        .collect();
    for (r, o) in rows.iter().zip(old.iter_mut()) {
        if o.is_none() {
            *o = take(&|l| name_key(&l.row.name) == name_key(&r.name));
        }
    }
    let mut with_ids: Vec<IngredientRow> = vec![];
    for (r, o) in rows.into_iter().zip(&old) {
        let mut r = r;
        // the id rides along in `original` through the ordering
        r.original = o.map_or_else(new_id, |l| l.id.clone());
        match o {
            Some(l) => {
                r.grocery_id = l.row.grocery_id.clone();
                r.sub_recipe = l.row.sub_recipe.clone();
                r.shop_section = l.row.shop_section.clone();
            }
            None => r.grocery_id = find_grocery(&r.name, groceries).map(|g| g.id.clone()),
        }
        with_ids.push(r);
    }
    order_alternatives(&with_ids)
}
