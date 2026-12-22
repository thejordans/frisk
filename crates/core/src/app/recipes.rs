//! Recipes: the list, a recipe's page scaled to the servings wanted, and editing
//! as text (Food's `server/recipes.ts` and the recipe page).

use std::collections::{HashMap, HashSet};

use serde_json::json;

use super::log::nutrient_rows;
use super::picks::read_picks;
use super::view::*;
use super::{App, now, text};
use crate::food::alternatives::{AltRow, order_alternatives};
use crate::food::editor::{
    IngredientRow, StepRow, ingredient_line, parse_ingredients, parse_steps, to_text,
};
use crate::food::format::{Lang, quantity, servings_step, unit_label};
use crate::food::groceries::{find_grocery, shown_name};
use crate::food::quality::{highlights, short_name};
use crate::food::recipe_nutrition::{Picks, recipe_nutrition, summary};
use crate::food::refs::{RefIngredient, Segment, in_sentence, ref_shown, split_refs};
use crate::food::shopping::name_key;
use crate::food::slug::{free_slug, slugify};
use crate::food::sv;
use crate::food::tools::{RecipeKind, kind_of_tags, tool_line};
use crate::food::yields::{parse_yield_amount, yield_label, yield_text};
use crate::store::{Error, Fields, Result, new_id};

/// A stored ingredient line with its id.
struct Line {
    id: String,
    row: IngredientRow,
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
const OR: &str = "eller ";

fn line_text(r: &IngredientRow) -> String {
    let l = ingredient_line(
        r.quantity_min,
        r.quantity_max,
        r.unit.as_deref(),
        &r.name,
        r.note.as_deref(),
    );
    if r.alternative_of.is_some() {
        format!("{OR}{l}")
    } else {
        l
    }
}

impl App {
    fn tags_by_recipe(&self) -> Result<HashMap<String, Vec<String>>> {
        let mut out: HashMap<String, Vec<String>> = HashMap::new();
        let mut st = self.store.conn().prepare_cached("SELECT recipe_id, tag FROM recipe_tag WHERE deleted = 0 AND recipe_id IS NOT NULL AND tag IS NOT NULL ORDER BY tag")?;
        for r in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
            let (id, tag) = r?;
            out.entry(id).or_default().push(tag);
        }
        Ok(out)
    }

    /// Every recipe as a card, by title, without kcal (`recipes` adds it).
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
                photo: self.photo_view(blob, rotation, crop),
            });
        }
        out.sort_by(|a, b| sv::cmp(&a.title, &b.title));
        Ok(out)
    }

    /// The recipes matching every word typed (title, category or ingredient) and
    /// the category picked, by title.
    pub fn recipes(&mut self, q: &str, tag: Option<&str>) -> Result<Vec<RecipeCard>> {
        let words: Vec<String> = name_key(q)
            .split(' ')
            .filter(|w| !w.is_empty())
            .map(str::to_string)
            .collect();
        let picks = Picks {
            usual: self.usual()?,
            ..Default::default()
        };
        let data = self.data()?;
        let mut out = self.recipe_cards()?;
        out.retain(|c| tag.is_none_or(|t| c.tags.iter().any(|x| x == t)));
        if !words.is_empty() {
            out.retain(|c| {
                let lines = data
                    .recipes
                    .get(&c.id)
                    .map(|r| {
                        r.lines
                            .iter()
                            .map(|l| l.name.as_str())
                            .collect::<Vec<_>>()
                            .join(" ")
                    })
                    .unwrap_or_default();
                let all = format!("{} {} {lines}", c.title, c.tags.join(" ")).to_lowercase();
                words.iter().all(|w| all.contains(w))
            });
        }
        for c in &mut out {
            c.kcal = summary(&recipe_nutrition(&data, &c.id, &picks)).map(|s| s.kcal);
        }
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

    fn lines(&self, recipe: &str) -> Result<Vec<Line>> {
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

    fn steps(&self, recipe: &str) -> Result<Vec<(String, StepRow)>> {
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

    /// A recipe's page, its amounts for `servings` (None = as written), counted with
    /// the alternatives and kinds in `picks`.
    pub fn recipe(
        &mut self,
        id: &str,
        servings: Option<f64>,
        picks: Option<&str>,
    ) -> Result<RecipeView> {
        self.must_exist("recipe", id)?;
        let (title, description, base, max, unit, minutes) = self.store.conn().query_row("SELECT title, description, servings, servings_max, yield_unit, minutes FROM recipe WHERE id = ?1", [id], |r| {
            Ok((r.get::<_, Option<String>>(0)?, r.get::<_, Option<String>>(1)?, r.get::<_, Option<f64>>(2)?, r.get::<_, Option<f64>>(3)?, r.get::<_, Option<String>>(4)?, r.get::<_, Option<i64>>(5)?))
        })?;
        let base_n = base.filter(|b| *b > 0.0).unwrap_or(0.0);
        let shown = servings
            .filter(|s| *s > 0.0 && base_n > 0.0)
            .unwrap_or(base_n);
        let f = if base_n > 0.0 { shown / base_n } else { 1.0 };
        let lines = self.lines(id)?;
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

        let made = self.made("recipe", id)?;
        let n = made.count(&read_picks(picks)?);

        let mut ingredients: Vec<IngredientSection> = vec![];
        for (i, l) in lines.iter().enumerate() {
            let g = &l.row;
            if ingredients.last().is_none_or(|s| s.name != g.section) {
                ingredients.push(IngredientSection {
                    name: g.section.clone(),
                    lines: vec![],
                });
            }
            let (min, max) = (g.quantity_min.map(|q| q * f), g.quantity_max.map(|q| q * f));
            let many = max.or(min).is_some_and(|q| q > 1.0);
            let amount = min.map_or(String::new(), |q| {
                let n = quantity(q, max, g.unit.as_deref(), Lang::Sv);
                match &g.unit {
                    Some(u) => format!("{n} {}", unit_label(u, Lang::Sv, many)),
                    None => n,
                }
            });
            let alternative = g.alternative_of.is_some();
            let at = g.alternative_of.unwrap_or(i) as i64;
            let counted = n.lines.iter().find(|c| c.position == at);
            let used = counted.is_none_or(|c| c.used == i as i64);
            let name = if g.sub_recipe.is_some() {
                g.name.clone()
            } else {
                shown_name(&g.name, g.plural.as_deref(), max.or(min), g.unit.as_deref())
            };
            ingredients.last_mut().unwrap().lines.push(IngredientLine {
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
                at,
                choices: !alternative
                    && (lines.iter().any(|x| x.row.alternative_of == Some(i))
                        || !made.kinds(g.grocery_id.as_deref()).is_empty()),
                used,
                kind: counted
                    .filter(|c| used && c.grocery_id != g.grocery_id)
                    .and_then(|c| made.data.groceries.get(c.grocery_id.as_ref()?))
                    .map(|k| k.name.clone()),
            });
        }

        let tools: Vec<(String, Option<f64>)> = {
            let mut st = self.store.conn().prepare_cached(
                "SELECT t.name, x.quantity FROM recipe_tool x JOIN tool t ON t.id = x.tool_id WHERE x.recipe_id = ?1 AND x.deleted = 0 AND t.deleted = 0 ORDER BY x.position, t.name",
            )?;
            st.query_map([id], |r| {
                Ok((
                    r.get::<_, Option<String>>(0)?.unwrap_or_default(),
                    r.get(1)?,
                ))
            })?
            .collect::<std::result::Result<_, _>>()?
        };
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
            let parts = split_refs(&s.text, &refs)
                .into_iter()
                .map(|p| match p {
                    Segment::Text(text) => MethodPart {
                        text,
                        reference: false,
                    },
                    Segment::Ref(r) => match r.i {
                        Some(i) => MethodPart {
                            text: ref_shown(&refs, i, &r, f, Lang::Sv),
                            reference: true,
                        },
                        // not an ingredient: one of the tools, or just its words
                        None => {
                            let name = r
                                .raw
                                .split(['|', '#', '*'])
                                .next()
                                .unwrap_or("")
                                .trim()
                                .to_string();
                            let tool = tools.iter().any(|(t, _)| name_key(t) == name_key(&name));
                            MethodPart {
                                text: r.label.unwrap_or_else(|| in_sentence(&name, r.start)),
                                reference: tool,
                            }
                        }
                    },
                })
                .collect();
            sec.steps.push(MethodStep { number, parts });
        }

        let high = highlights(&n.per_serving, 4);
        let words = |v: &[crate::food::quality::Share]| {
            v.iter().map(|s| short_name(&s.key).to_string()).collect()
        };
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
            tags: self.tags_by_recipe()?.remove(id).unwrap_or_default(),
            minutes,
            yield_text: yield_text(base, max, unit.as_deref(), Lang::Sv),
            servings: shown,
            step: servings_step(base_n),
            servings_label: yield_label(unit.as_deref(), Lang::Sv, shown != 1.0),
            stars: self
                .one(
                    "SELECT stars FROM rating WHERE id = ?1 AND deleted = 0",
                    [id],
                )?
                .unwrap_or(0),
            photos,
            ingredients,
            method,
            tools: tools.iter().map(|(t, q)| tool_line(t, *q)).collect(),
            kcal: summary(&n).map(|s| s.kcal),
            nutrition: nutrient_rows(&n.per_serving),
            rich_in: words(&high.rich),
            much: words(&high.much),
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
                method: String::new(),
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
        let num = |v: f64| crate::food::format::js_number(v).replace('.', ",");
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
                method: t.steps.clone(),
                photos: vec![],
            })
        })?)
        .and_then(|mut d| {
            d.tags = self.tags_by_recipe()?.remove(id).unwrap_or_default();
            d.photos = self.draft_photos(id)?;
            Ok(d)
        })
    }

    /// Saves a recipe from its text; returns its id. Lines that are the same, or are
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
        let kind = if kind_of_tags(&tags.iter().collect::<Vec<_>>()) == RecipeKind::Drink {
            "drink"
        } else {
            "food"
        };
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
            let taken = {
                let mut st = self
                    .store
                    .conn()
                    .prepare_cached("SELECT slug FROM recipe WHERE slug IS NOT NULL")?;
                st.query_map([], |r| r.get(0))?
                    .collect::<std::result::Result<HashSet<String>, _>>()?
            };
            fields.push(("slug", json!(free_slug(&slugify(title), &taken))));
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

        // ---- ingredients: "eller …" is an alternative to the last line that isn't one
        let plain: String = d
            .ingredients
            .lines()
            .map(|l| l.trim_start())
            .map(|l| strip_or(l).unwrap_or(l).to_string() + "\n")
            .collect();
        let is_alt: Vec<bool> = d
            .ingredients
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
                None => r.grocery_id = find_grocery(&r.name, &groceries).map(|g| g.id.clone()),
            }
            with_ids.push(r);
        }
        let ordered = order_alternatives(&with_ids);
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

        let photos_before = self.draft_photos(&id)?;
        out.extend(self.photo_changes(&id, &d.photos)?);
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
    let (head, rest) = line.split_at_checked(OR.len())?;
    (head.to_lowercase() == OR && !rest.trim().is_empty()).then(|| rest.trim())
}
