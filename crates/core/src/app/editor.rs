//! What the recipe editor needs while a recipe is written: its ingredients as rows,
//! each one an entry of the library, another recipe or just words, and the method's
//! references to them (Food's `RecipeForm.svelte` and `ItemSheet.svelte`).

use serde_json::json;

use super::view::*;
use super::{App, Result};
use crate::food::alternatives::order_alternatives;
use crate::food::categories::category_for_section;
use crate::food::editor::{DraftSection, IngredientRow, draft_steps, parse_steps};
use crate::food::format::{js_number, lang, quantity, unit_label};
use crate::food::groceries::{
    RecipeOption, Suggestion, build_tree, capitalise, find_grocery, grocery_path, shown_name,
    suggest,
};
use crate::food::parse::{parse_number, unit_keys};
use crate::food::refs::{
    RefIngredient, Segment, auto_link, in_sentence, ref_for, ref_shown, split_refs,
};
use crate::food::shopping::{convert_amount, section_of, step_for};
use crate::food::yields::yield_label;
use crate::store::{Error, new_id};

/// "2", "2,5", "½" or "2-3"; empty is no amount.
pub(super) fn read_amount(text: &str) -> Result<Option<(f64, Option<f64>)>> {
    let bad = || Error::Bad("amount".into());
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let nums = text
        .split(['-', '–'])
        .map(|p| parse_number(p.trim()).filter(|n| *n > 0.0).ok_or_else(bad))
        .collect::<Result<Vec<f64>>>()?;
    match nums[..] {
        [a] => Ok(Some((a, None))),
        [a, b] => Ok(Some((a, Some(b).filter(|b| *b > a)))),
        _ => Err(bad()),
    }
}

/// As typed: "2,5", "2-3".
pub(super) fn write_amount(min: Option<f64>, max: Option<f64>) -> String {
    let num = |v: f64| {
        let s = js_number((v * 1000.0).round() / 1000.0);
        match lang() {
            crate::food::format::Lang::Sv => s.replace('.', ","),
            crate::food::format::Lang::En => s,
        }
    };
    match (min, max) {
        (Some(a), Some(b)) => format!("{}-{}", num(a), num(b)),
        (Some(a), None) => num(a),
        _ => String::new(),
    }
}

/// The next amount up or down for its unit: 1 st, 25 g … A range keeps its width.
pub fn step_amount(text: &str, unit: Option<&str>, dir: i64) -> String {
    let now = read_amount(text).ok().flatten();
    let q = now.map_or(0.0, |n| n.0);
    let s = step_for(unit, Some(if dir < 0 { q - 0.001 } else { q }));
    let next = ((((q + dir as f64 * s) / s).round() * s) * 1000.0).round() / 1000.0;
    let next = next.max(s);
    let width = now.and_then(|(a, b)| Some(b? - a));
    write_amount(Some(next), width.map(|w| next + w))
}

/// The same amount in another unit, when it can be said: "7" dl is "0,7" l.
pub fn change_unit(text: &str, from: Option<&str>, to: Option<&str>) -> String {
    match read_amount(text) {
        Ok(Some((a, b))) => write_amount(
            convert_amount(Some(a), from, to),
            convert_amount(b, from, to),
        ),
        _ => text.into(),
    }
}

/// What an amount can be in.
pub fn unit_choices() -> Vec<LinkView> {
    unit_keys()
        .map(|u| LinkView {
            id: u.into(),
            title: unit_label(u, lang(), false),
        })
        .collect()
}

fn refs(lines: &[DraftLine], tools: &[DraftTool]) -> Vec<RefIngredient> {
    let mut main = None;
    let mut out: Vec<RefIngredient> = lines
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let alt = l.alternative && main.is_some();
            if !alt {
                main = Some(i);
            }
            let a = read_amount(&l.amount).ok().flatten();
            RefIngredient {
                name: l.name.clone(),
                quantity_min: a.map(|a| a.0),
                quantity_max: a.and_then(|a| a.1),
                unit: l.unit.clone(),
                plural: Some(l.plural.clone()).filter(|p| !p.is_empty()),
                alternative_of: main.filter(|_| alt),
            }
        })
        .collect();
    out.extend(tools.iter().map(|t| RefIngredient {
        name: t.name.clone(),
        quantity_min: None,
        quantity_max: None,
        unit: None,
        plural: None,
        alternative_of: None,
    }));
    out
}

/// The amounts written out in the method, made to follow the ingredients; and how many.
pub fn link_amounts(method: &str, lines: &[DraftLine], tools: &[DraftTool]) -> (String, i64) {
    let (text, n) = auto_link(method, &refs(lines, tools));
    (text, n as i64)
}

/// What to put in the method for what is ticked: one ingredient goes in the sentence;
/// more, or a heading, are lines of their own.
pub fn insert_text(
    lines: &[DraftLine],
    tools: &[DraftTool],
    picked: &[i64],
    heads: &[String],
) -> InsertText {
    let list = refs(lines, tools);
    let mut names: Vec<Option<String>> = vec![];
    for l in lines {
        if !names.contains(&l.section) {
            names.push(l.section.clone());
        }
    }
    let mut n = 0;
    let mut sections: Vec<DraftSection> = names
        .into_iter()
        .map(|name| {
            let refs: Vec<String> = lines
                .iter()
                .enumerate()
                .filter(|(i, l)| l.section == name && picked.contains(&(*i as i64)))
                .map(|(i, _)| ref_for(&list, i))
                .collect();
            n += refs.len();
            DraftSection {
                name: name.filter(|x| heads.contains(x)),
                refs,
            }
        })
        .collect();
    let own: Vec<String> = (lines.len()..list.len())
        .filter(|i| picked.contains(&(*i as i64)))
        .map(|i| ref_for(&list, i))
        .collect();
    n += own.len();
    sections.push(DraftSection {
        name: None,
        refs: own,
    });
    let one = n == 1 && sections.iter().all(|s| s.name.is_none());
    InsertText {
        text: draft_steps(&sections),
        own_lines: !one,
    }
}

/// The method as the recipe's page will show it. A reference to nothing is marked.
pub fn preview_method(
    method: &str,
    lines: &[DraftLine],
    tools: &[DraftTool],
) -> Vec<MethodSection> {
    let list = refs(lines, tools);
    let mut out: Vec<MethodSection> = vec![];
    for s in parse_steps(method) {
        if out.last().is_none_or(|m| m.name != s.section) {
            out.push(MethodSection {
                name: s.section.clone(),
                steps: vec![],
            });
        }
        let sec = out.last_mut().unwrap();
        let number = s
            .numbered
            .then(|| sec.steps.iter().filter(|x| x.number.is_some()).count() as i64 + 1);
        let part = |text: String, reference: bool, unknown: bool| MethodPart {
            text,
            reference,
            unknown,
            line: None,
            recipe_id: None,
        };
        let parts = split_refs(&s.text, &list)
            .into_iter()
            .map(|p| match p {
                Segment::Text(t) => part(t, false, false),
                Segment::Ref(r) => match r.i {
                    Some(i) if i < lines.len() => {
                        part(ref_shown(&list, i, &r, 1.0, lang()), true, false)
                    }
                    Some(i) => part(
                        r.label
                            .clone()
                            .unwrap_or_else(|| in_sentence(&list[i].name, r.start)),
                        true,
                        false,
                    ),
                    None => part(format!("{{{}}}", r.raw), true, true),
                },
            })
            .collect();
        sec.steps.push(MethodStep { number, parts });
    }
    out
}

impl App {
    /// A row as it is stored, for the editor.
    pub(super) fn draft_line(&self, id: String, r: &IngredientRow) -> Result<DraftLine> {
        let mut l = DraftLine {
            id: Some(id),
            section: r.section.clone(),
            amount: write_amount(r.quantity_min, r.quantity_max),
            unit: r.unit.clone(),
            name: r.name.clone(),
            plural: r.plural.clone().unwrap_or_default(),
            note: r.note.clone().unwrap_or_default(),
            grocery_id: r.grocery_id.clone(),
            recipe_id: r.sub_recipe.clone(),
            fresh: None,
            alternative: r.alternative_of.is_some(),
            shop_section: r.shop_section.clone(),
            shown_amount: String::new(),
            shown_name: String::new(),
            path: String::new(),
        };
        self.show_line(&mut l)?;
        Ok(l)
    }

    fn show_line(&self, l: &mut DraftLine) -> Result<()> {
        let a = read_amount(&l.amount)?;
        let many = a.is_some_and(|(a, b)| b.unwrap_or(a) > 1.0);
        let unit = match (&l.unit, &l.recipe_id) {
            (_, Some(r)) => {
                let y: Option<String> =
                    self.one("SELECT yield_unit FROM recipe WHERE id = ?1", [r])?;
                yield_label(y.as_deref(), lang(), many)
            }
            (Some(u), None) => unit_label(u, lang(), many).to_string(),
            _ => String::new(),
        };
        l.shown_amount = a.map_or(String::new(), |(q, max)| {
            format!("{} {unit}", quantity(q, max, l.unit.as_deref(), lang()))
                .trim()
                .to_string()
        });
        l.shown_name = if l.recipe_id.is_some() {
            l.name.clone()
        } else {
            shown_name(
                &l.name,
                Some(&*l.plural).filter(|p| !p.is_empty()),
                a.map(|(a, b)| b.unwrap_or(a)),
                l.unit.as_deref(),
            )
        };
        Ok(())
    }

    /// A row as changed in the editor, checked, with what to show of it.
    pub fn check_line(&mut self, mut l: DraftLine) -> Result<DraftLine> {
        l.name = l.name.trim().into();
        l.note = l.note.trim().into();
        l.section = l
            .section
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        if let Some(f) = &mut l.fresh {
            f.name = capitalise(f.name.trim());
            f.plural = capitalise(f.plural.trim());
            l.name = f.name.clone();
            l.plural = f.plural.clone();
        }
        if l.name.is_empty() {
            return Err(Error::Bad("name".into()));
        }
        if read_amount(&l.amount)?.is_none() || l.recipe_id.is_some() {
            l.unit = None;
        }
        l.path = match &l.grocery_id {
            Some(id) => {
                let all = self.groceries()?;
                all.iter()
                    .find(|g| g.id == *id)
                    .map_or(String::new(), |g| grocery_path(&all, g))
            }
            None => String::new(),
        };
        self.show_line(&mut l)?;
        Ok(l)
    }

    /// The recipes that can be used in one, and whether they already use it.
    fn recipe_options(&mut self, of: Option<&str>) -> Result<Vec<RecipeOption>> {
        let data = self.data()?;
        fn uses(
            data: &crate::food::recipe_nutrition::NData,
            r: &str,
            of: &str,
            depth: usize,
        ) -> bool {
            r == of
                || depth < 20
                    && data.recipes.get(r).is_some_and(|x| {
                        x.lines
                            .iter()
                            .filter_map(|l| l.sub_recipe_id.as_deref())
                            .any(|s| uses(data, s, of, depth + 1))
                    })
        }
        Ok(self
            .recipe_cards()?
            .into_iter()
            .filter(|c| Some(c.id.as_str()) != of)
            .map(|c| RecipeOption {
                servings: data.recipes.get(&c.id).and_then(|r| r.servings),
                contains_this: of.is_some_and(|of| uses(&data, &c.id, of, 0)),
                slug: c.id.clone(),
                yield_unit: None,
                id: c.id,
                title: c.title,
            })
            .collect())
    }

    /// What a line could be, for what is typed: entries of the library, recipes (`of`:
    /// the one being edited), a new entry, or just the words.
    pub fn line_hints(&mut self, q: &str, of: Option<&str>) -> Result<Vec<LineHint>> {
        let q = q.trim();
        if q.is_empty() {
            return Ok(vec![]);
        }
        let all = self.groceries()?;
        let recipes = self.recipe_options(of)?;
        let hint = |kind: &str, id: String, name: String, detail: String| LineHint {
            kind: kind.into(),
            id,
            name,
            detail,
            blocked: false,
        };
        let mut out: Vec<LineHint> = suggest(q, &all, &recipes, 8)
            .into_iter()
            .map(|s| match s {
                Suggestion::Grocery { grocery, path } => hint(
                    "grocery",
                    grocery.id,
                    grocery.name,
                    [grocery.brand.unwrap_or_default(), path]
                        .into_iter()
                        .filter(|x| !x.is_empty())
                        .collect::<Vec<_>>()
                        .join(" · "),
                ),
                Suggestion::Recipe { recipe } => LineHint {
                    blocked: recipe.contains_this,
                    ..hint("recipe", recipe.id, recipe.title, String::new())
                },
            })
            .collect();
        if find_grocery(q, &all).is_none() {
            out.push(hint("new", String::new(), capitalise(q), String::new()));
        }
        out.push(hint("text", String::new(), q.into(), String::new()));
        Ok(out)
    }

    /// A line made into what was chosen (`LineHint`); its amount and note stay.
    pub fn choose_line(&mut self, l: DraftLine, h: LineHint) -> Result<DraftLine> {
        let mut l = DraftLine {
            grocery_id: None,
            recipe_id: None,
            fresh: None,
            plural: String::new(),
            shop_section: None,
            name: h.name.clone(),
            ..l
        };
        match &*h.kind {
            "grocery" => {
                let all = self.groceries()?;
                let g = all
                    .iter()
                    .find(|g| g.id == h.id)
                    .ok_or_else(|| Error::Bad("no such grocery".into()))?;
                l.plural = g.plural.clone().unwrap_or_default();
                l.grocery_id = Some(h.id);
            }
            "recipe" => {
                self.must_exist("recipe", &h.id)?;
                if l.amount.is_empty() {
                    let n: Option<f64> =
                        self.one("SELECT servings FROM recipe WHERE id = ?1", [&h.id])?;
                    l.amount = write_amount(n, None);
                }
                l.unit = None;
                l.recipe_id = Some(h.id);
            }
            "new" => {
                l.fresh = Some(FreshGrocery {
                    category: category_for_section(section_of(&h.name)).into(),
                    name: h.name,
                    plural: String::new(),
                    parent: None,
                    color: None,
                });
            }
            _ => {}
        }
        self.check_line(l)
    }

    /// Where in a kind of food a new entry can go, as a tree.
    pub fn parents_in(&mut self, category: &str) -> Result<Vec<IngredientChoice>> {
        let all = self.groceries()?;
        let here: Vec<_> = all
            .iter()
            .filter(|g| super::library::category(g) == category)
            .cloned()
            .collect();
        let mut out = vec![];
        super::browse::flatten(build_tree(&here), 0, &|_| 0, &mut out);
        Ok(out)
    }

    /// The editor's rows, to store. New library entries are made on the way.
    pub(super) fn rows_of(&mut self, lines: &[DraftLine]) -> Result<Vec<IngredientRow>> {
        let mut out: Vec<IngredientRow> = vec![];
        let mut main = None;
        for (i, l) in lines.iter().enumerate() {
            let l = self.check_line(l.clone())?;
            let a = read_amount(&l.amount)?;
            let mut grocery_id = l.grocery_id.clone();
            if let Some(f) = &l.fresh {
                let same = {
                    let all = self.groceries()?;
                    find_grocery(&f.name, &all).map(|g| g.id.clone())
                };
                grocery_id = Some(match same {
                    // written twice in the same recipe
                    Some(id) => id,
                    None => {
                        let mut d = self.grocery_draft(None)?;
                        d.name = f.name.clone();
                        d.plural = f.plural.clone();
                        d.category = f.category.clone();
                        d.color = f.color.clone();
                        d.parent = f.parent.clone();
                        self.save_grocery(&d)?
                    }
                });
            }
            let alt = l.alternative && main.is_some();
            if !alt {
                main = Some(i);
            }
            if let Some(r) = &l.recipe_id {
                self.must_exist("recipe", r)?;
            }
            out.push(IngredientRow {
                section: l.section,
                quantity_min: a.map(|a| a.0),
                quantity_max: a.and_then(|a| a.1),
                unit: l.unit,
                name: l.name,
                note: Some(l.note).filter(|n| !n.is_empty()),
                // the id rides along in `original` through the ordering
                original: l.id.unwrap_or_else(new_id),
                shop_section: l.shop_section,
                grocery_id,
                new_grocery: None,
                plural: None,
                sub_recipe: l.recipe_id,
                alternative_of: main.filter(|_| alt),
            });
        }
        Ok(order_alternatives(&out))
    }

    // ------------------------------------------------------------ one thing on a shopping list

    /// Something on a list, to change.
    pub fn list_item(&mut self, id: &str) -> Result<ListItemDraft> {
        self.must_exist("list_item", id)?;
        let (name, q, unit, section, grocery) = self.store.conn().query_row(
            "SELECT name, quantity, unit, section, grocery_id FROM list_item WHERE id = ?1",
            [id],
            |r| {
                Ok((
                    r.get::<_, Option<String>>(0)?.unwrap_or_default(),
                    r.get::<_, Option<f64>>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, Option<String>>(3)?,
                    r.get::<_, Option<String>>(4)?,
                ))
            },
        )?;
        let all = self.groceries()?;
        // older ones by their name
        let grocery = grocery
            .filter(|g| all.iter().any(|x| x.id == *g))
            .or_else(|| find_grocery(&name, &all).map(|g| g.id.clone()));
        self.item_draft(ListItemDraft {
            id: id.into(),
            section: section.unwrap_or_else(|| section_of(&name).into()),
            name,
            amount: write_amount(q, None),
            unit,
            grocery_id: grocery,
            path: String::new(),
            family: vec![],
        })
    }

    /// The same with another entry of the library (None: only its name), and what that
    /// brings: its place in the shop, and the kinds beside it.
    pub fn item_draft(&mut self, mut d: ListItemDraft) -> Result<ListItemDraft> {
        let all = self.groceries()?;
        d.family = vec![];
        d.path = String::new();
        if let Some(id) = &d.grocery_id {
            let g = all
                .iter()
                .find(|g| g.id == *id)
                .ok_or_else(|| Error::Bad("no such grocery".into()))?;
            d.name = g.name.clone();
            d.section = g.shop_section.clone();
            d.path = grocery_path(&all, g);
            d.family = crate::food::groceries::kind_family(&all, id)
                .into_iter()
                .map(|k| LinkView {
                    id: k.id.clone(),
                    title: k.name.clone(),
                })
                .collect();
        }
        Ok(d)
    }

    /// Saves it. A place in the shop picked by hand is for everything called that, now
    /// and later.
    pub fn save_list_item(&mut self, d: &ListItemDraft) -> Result<()> {
        self.must_exist("list_item", &d.id)?;
        let name = d.name.trim();
        if name.is_empty() {
            return Err(Error::Bad("name".into()));
        }
        let a = read_amount(&d.amount)?;
        if a.is_some_and(|a| a.1.is_some()) {
            return Err(Error::Bad("amount".into()));
        }
        let key = crate::food::shopping::name_key(name);
        let mut rows = vec![(
            "list_item",
            d.id.clone(),
            vec![
                ("name", json!(name)),
                ("quantity", json!(a.map(|a| a.0))),
                ("unit", json!(d.unit.as_ref().filter(|_| a.is_some()))),
                ("section", json!(d.section)),
                ("grocery_id", json!(d.grocery_id)),
            ],
        )];
        if d.grocery_id.is_none() && d.section != section_of(name) {
            rows.push((
                "section_choice",
                key,
                vec![("deleted", json!(0)), ("section", json!(d.section))],
            ));
        }
        self.store.write_changed(&rows)
    }

    /// The library's names for what is being typed on a list: "2 dl grä" gives
    /// "2 dl Grädde".
    pub fn item_hints(&mut self, typed: &str) -> Result<Vec<LineHint>> {
        let name = crate::food::parse::parse_ingredient(typed).name;
        if name.chars().count() < 2 {
            return Ok(vec![]);
        }
        let before = typed
            .to_lowercase()
            .rfind(&name.to_lowercase())
            .and_then(|at| typed.get(..at))
            .unwrap_or("");
        let all = self.groceries()?;
        Ok(suggest(&name, &all, &[], 6)
            .into_iter()
            .filter_map(|s| match s {
                Suggestion::Grocery { grocery, path } => Some(LineHint {
                    kind: "grocery".into(),
                    name: format!("{before}{}", grocery.name),
                    id: grocery.id,
                    detail: path,
                    blocked: false,
                }),
                Suggestion::Recipe { .. } => None,
            })
            .collect())
    }
}
