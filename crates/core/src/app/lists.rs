//! Shopping lists: items by store section, adding by hand ("2 dl mjölk") or from a
//! recipe, and picking between a line's alternatives (Food's `server/lists.ts`).

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::json;

use super::collections::check_day;
use super::picks::read_picks;
use super::view::*;
use super::{App, Usual, json as parse};
use crate::food::format::{lang, quantity, unit_label};
use crate::food::groceries::{Grocery, find_grocery, is_kind_of};
use crate::food::log::LogPicks;
use crate::food::parse::parse_ingredient;
use crate::food::shopping::{
    Dish, DishIngredient, ListItem, ListRow, RecipeLine, expand_recipe, is_section, merge_dishes,
    merge_into, name_key, section_name, section_of, section_order,
};
use crate::food::sv;
use crate::food::week::{add_days, week_of};
use crate::store::hlc::Hlc;
use crate::store::{Error, Fields, Result, new_id};

/// One way to go for a line with alternatives (stored as JSON, Food's shape).
#[derive(Serialize, Deserialize)]
struct Opt {
    line: OptLine,
    items: Vec<ListItem>,
}
#[derive(Serialize, Deserialize)]
struct OptLine {
    name: String,
    quantity: Option<f64>,
    unit: Option<String>,
}

fn amount(q: Option<f64>, unit: Option<&str>) -> String {
    match (q, unit) {
        (Some(q), Some(u)) => format!(
            "{} {}",
            quantity(q, None, Some(u), lang()),
            unit_label(u, lang(), q > 1.0)
        ),
        (Some(q), None) => quantity(q, None, None, lang()),
        _ => String::new(),
    }
}

/// The same things to choose between, whatever the amounts.
fn alike(a: &[String], b: &[String]) -> bool {
    let names = |v: &[String]| -> Vec<String> {
        v.iter()
            .map(|o| name_key(&parse_ingredient(o).name))
            .collect()
    };
    names(a) == names(b)
}

impl App {
    pub fn lists(&self) -> Result<Vec<ListSummary>> {
        let mut st = self.store.conn().prepare_cached(
            "SELECT l.id, l.name,
               (SELECT count(*) FROM list_item i WHERE i.list_id = l.id AND i.deleted = 0 AND i.checked = 0),
               (SELECT count(*) FROM list_item i WHERE i.list_id = l.id AND i.deleted = 0)
             FROM list l WHERE l.deleted = 0 ORDER BY l.id DESC",
        )?;
        let mut v: Vec<ListSummary> = st
            .query_map([], |r| {
                Ok(ListSummary {
                    shared: vec![],
                    id: r.get(0)?,
                    name: r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                    left: r.get(2)?,
                    total: r.get(3)?,
                    edited: None,
                })
            })?
            .collect::<std::result::Result<_, _>>()?;
        for l in &mut v {
            l.edited = self.edited(&l.id)?;
            l.shared = self
                .shared_with("list", &l.id)?
                .into_iter()
                .map(|f| f.title)
                .collect();
        }
        Ok(v)
    }

    /// When a list or anything on it was changed last.
    fn edited(&self, list: &str) -> Result<Option<i64>> {
        let last: Option<String> = self.one(
            "SELECT max(hlc) FROM (SELECT hlc FROM crdt_clock WHERE tbl = 'list' AND row = ?1
               UNION ALL SELECT c.hlc FROM list_item i JOIN crdt_clock c ON c.tbl = 'list_item' AND c.row = i.id WHERE i.list_id = ?1)",
            [list],
        )?;
        Ok(last
            .and_then(|h| Hlc::parse(&h))
            .map(|h| (h.ms / 1000) as i64))
    }

    /// For the menu: my name, the lists with something left to buy, and the menus for
    /// this week and the next.
    pub fn nav(&self, today: &str) -> Result<NavView> {
        const LISTS: usize = 3;
        check_day(today)?;
        let mut lists: Vec<NavItem> = vec![];
        let open = |l: &ListSummary| l.left > 0 || l.total == 0;
        for l in self.lists()?.into_iter().filter(open).take(LISTS) {
            lists.push(NavItem {
                id: l.id,
                name: l.name,
                by_day: false,
                left: l.left,
            });
        }
        let mut st = self.store.conn().prepare_cached(
            "SELECT id, name, by_day FROM collection WHERE deleted = 0 AND by_day = 1 AND week IN (?1, ?2) ORDER BY week, id",
        )?;
        let collections = st
            .query_map([week_of(today), week_of(&add_days(today, 7))], |r| {
                Ok(NavItem {
                    id: r.get(0)?,
                    name: r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                    by_day: r.get::<_, i64>(2)? != 0,
                    left: 0,
                })
            })?
            .collect::<std::result::Result<_, _>>()?;
        let name: Option<String> = self.one("SELECT name FROM profile WHERE id = 'profile'", [])?;
        Ok(NavView {
            name: name.unwrap_or_default(),
            lists,
            collections,
        })
    }

    /// Makes a list, or renames one.
    pub fn save_list(&mut self, id: Option<&str>, name: &str) -> Result<String> {
        let name = name.trim();
        if name.is_empty() {
            return Err(Error::Bad("name".into()));
        }
        match id {
            Some(id) => {
                self.must_exist("list", id)?;
                self.store.write("list", id, &[("name", json!(name))])?;
                Ok(id.into())
            }
            None => self.store.insert("list", &[("name", json!(name))]),
        }
    }

    pub fn delete_list(&mut self, id: &str) -> Result<()> {
        self.remove_shareable("list", id)
    }

    fn rows(&self, list: &str) -> Result<Vec<(ListRow, String)>> {
        let mut st = self.store.conn().prepare_cached("SELECT id, name, quantity, unit, checked, section FROM list_item WHERE list_id = ?1 AND deleted = 0 ORDER BY position, id")?;
        let v = st
            .query_map([list], |r| {
                let name = r.get::<_, Option<String>>(1)?.unwrap_or_default();
                let section = r
                    .get::<_, Option<String>>(5)?
                    .filter(|s| is_section(Some(s)))
                    .unwrap_or_else(|| section_of(&name).into());
                Ok((
                    ListRow {
                        id: r.get(0)?,
                        name,
                        quantity: r.get(2)?,
                        unit: r.get(3)?,
                        checked: r.get::<_, i64>(4)? != 0,
                    },
                    section,
                ))
            })?
            .collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    pub fn list(&self, id: &str) -> Result<ShoppingList> {
        self.must_exist("list", id)?;
        let name: Option<String> = self.one("SELECT name FROM list WHERE id = ?1", [id])?;
        let mut sections: Vec<ListSection> = vec![];
        let (mut left, mut ticked) = (0, 0);
        for (r, section) in self.rows(id)? {
            let item = ListItemView {
                amount: amount(r.quantity, r.unit.as_deref()),
                id: r.id,
                name: r.name,
                checked: r.checked,
            };
            if item.checked {
                ticked += 1;
            } else {
                left += 1;
            }
            match sections.iter_mut().find(|s| s.name == section) {
                Some(s) => s.items.push(item),
                None => sections.push(ListSection {
                    name: section,
                    items: vec![item],
                }),
            }
        }
        sections.sort_by_key(|s| section_order(Some(&s.name)));
        for s in &mut sections {
            s.items.sort_by(|a, b| sv::cmp(&a.name, &b.name));
            s.name = section_name(&s.name).into();
        }
        let mut st = self.store.conn().prepare_cached("SELECT id, recipe, options FROM list_choice WHERE list_id = ?1 AND deleted = 0 ORDER BY id")?;
        let mut choices: Vec<ListChoiceView> = st
            .query_map([id], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, Option<String>>(1)?,
                    r.get::<_, Option<String>>(2)?,
                ))
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?
            .into_iter()
            .map(|(id, recipe, options)| ListChoiceView {
                id,
                recipe: recipe.unwrap_or_default(),
                options: parse::<Vec<Opt>>(options)
                    .unwrap_or_default()
                    .into_iter()
                    .map(|o| {
                        format!(
                            "{} {}",
                            amount(o.line.quantity, o.line.unit.as_deref()),
                            o.line.name
                        )
                        .trim()
                        .to_string()
                    })
                    .collect(),
                same: vec![],
            })
            .collect();
        for i in 0..choices.len() {
            choices[i].same = choices
                .iter()
                .filter(|c| c.id != choices[i].id && alike(&c.options, &choices[i].options))
                .map(|c| c.recipe.clone())
                .collect();
        }
        Ok(ShoppingList {
            shared: self.shared_with("list", id)?,
            id: id.into(),
            name: name.unwrap_or_default(),
            sections,
            left,
            ticked,
            edited: self.edited(id)?,
            choices,
        })
    }

    /// Store sections picked by hand, by item name.
    fn chosen_sections(&self) -> Result<HashMap<String, String>> {
        let mut st = self.store.conn().prepare_cached(
            "SELECT id, section FROM section_choice WHERE deleted = 0 AND section IS NOT NULL",
        )?;
        let v = st
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    /// Puts items on a list, and says which lines they are on: added on top of the same thing still to buy, else a new line.
    fn put(&mut self, list: &str, wanted: &[ListItem]) -> Result<Vec<String>> {
        let existing: Vec<ListRow> = self.rows(list)?.into_iter().map(|(r, _)| r).collect();
        let merged = merge_into(&existing, wanted);
        let groceries = self.groceries()?;
        let from = self.next_position("list_item", "list_id = ?1", [list])?;
        let mut rows: Vec<Fields> = merged
            .update
            .iter()
            .map(|u| {
                (
                    "list_item",
                    u.id.clone(),
                    vec![("quantity", json!(u.quantity)), ("unit", json!(u.unit))],
                )
            })
            .collect();
        for (i, a) in merged.add.iter().enumerate() {
            rows.push((
                "list_item",
                new_id(),
                vec![
                    ("deleted", json!(0)),
                    ("list_id", json!(list)),
                    ("name", json!(a.name)),
                    ("quantity", json!(a.quantity)),
                    ("unit", json!(a.unit)),
                    ("section", json!(a.section)),
                    ("checked", json!(0)),
                    (
                        "grocery_id",
                        json!(find_grocery(&a.name, &groceries).map(|g| &g.id)),
                    ),
                    ("position", json!(from + i as f64)),
                ],
            ));
        }
        self.store.write_changed(&rows)?;
        Ok(rows.into_iter().map(|r| r.1).collect())
    }

    /// Adds what is typed: "mjölk", "2 dl grädde", "Kyckling 600 g".
    /// Returns its id, to change it straight away.
    pub fn add_list_item(&mut self, list: &str, typed: &str) -> Result<String> {
        self.must_exist("list", list)?;
        let p = parse_ingredient(typed);
        if p.name.is_empty() {
            return Err(Error::Bad("name".into()));
        }
        let groceries = self.groceries()?;
        let section = self
            .chosen_sections()?
            .remove(&name_key(&p.name))
            .or_else(|| find_grocery(&p.name, &groceries).map(|g| g.shop_section.clone()))
            .filter(|s| is_section(Some(s)))
            .unwrap_or_else(|| section_of(&p.name).into());
        let name = match &p.note {
            Some(n) => format!("{} ({n})", p.name),
            None => p.name,
        };
        let ids = self.put(
            list,
            &[ListItem {
                name,
                quantity: p.quantity.map(|q| q.max.unwrap_or(q.min)),
                unit: p.unit,
                section,
            }],
        )?;
        Ok(ids.into_iter().next().unwrap_or_default())
    }

    pub fn check_list_item(&mut self, id: &str, checked: bool) -> Result<()> {
        self.must_exist("list_item", id)?;
        self.store
            .write("list_item", id, &[("checked", json!(i64::from(checked)))])
    }

    pub fn remove_list_item(&mut self, id: &str) -> Result<()> {
        self.must_exist("list_item", id)?;
        self.store.delete("list_item", id)
    }

    /// Empties a list.
    pub fn clear_list(&mut self, list: &str) -> Result<()> {
        self.must_exist("list", list)?;
        let mut rows: Vec<Fields> = self
            .rows(list)?
            .into_iter()
            .map(|(r, _)| ("list_item", r.id, vec![("deleted", json!(1))]))
            .collect();
        for c in self.list(list)?.choices {
            rows.push(("list_choice", c.id, vec![("deleted", json!(1))]));
        }
        self.store.write_changed(&rows)
    }

    /// Takes away what is ticked.
    pub fn clear_done(&mut self, list: &str) -> Result<()> {
        let rows: Vec<_> = self
            .rows(list)?
            .into_iter()
            .filter(|(r, _)| r.checked)
            .map(|(r, _)| ("list_item", r.id, vec![("deleted", json!(1))]))
            .collect();
        self.store.write_changed(&rows)
    }

    /// Adds a recipe's ingredients for `servings` (0 = as written), with my usual
    /// kinds; a line with alternatives waits on the list for one to be picked.
    /// `picks`: alternatives and kinds already picked on its page.
    pub fn add_recipe_to_list(
        &mut self,
        list: &str,
        recipe: &str,
        servings: f64,
        picks: Option<&str>,
    ) -> Result<()> {
        self.must_exist("recipe", recipe)?;
        let picks = read_picks(picks)?;
        self.add_dishes_to_list(list, &[(recipe.into(), servings, picks)])
    }

    /// Several recipes at once, each for its servings (0 = as written) with its picks.
    pub(super) fn add_dishes_to_list(
        &mut self,
        list: &str,
        dishes: &[(String, f64, LogPicks)],
    ) -> Result<()> {
        self.must_exist("list", list)?;
        let usual = self.usual()?;
        let groceries = self.groceries()?;
        let data = self.data()?;
        let shop: HashMap<(String, i64), Option<String>> = self.shop_sections()?;
        let by_id: HashMap<&str, &Grocery> = groceries.iter().map(|g| (g.id.as_str(), g)).collect();
        let lines: HashMap<String, Vec<RecipeLine>> = data
            .recipes
            .iter()
            .map(|(id, r)| {
                let l = r
                    .lines
                    .iter()
                    .map(|l| {
                        let g = l.grocery_id.as_deref().and_then(|g| by_id.get(g));
                        RecipeLine {
                            ingredient: DishIngredient {
                                name: g.map_or_else(|| l.name.clone(), |g| g.name.clone()),
                                quantity_min: l.quantity_min,
                                quantity_max: l.quantity_max,
                                unit: l.unit.clone(),
                                shop_section: shop
                                    .get(&(id.clone(), l.position))
                                    .cloned()
                                    .flatten(),
                                library_section: g.map(|g| g.shop_section.clone()),
                                grocery_id: l.grocery_id.clone(),
                            },
                            position: l.position,
                            alternative_of: l.alternative_of,
                            sub_servings: l
                                .sub_recipe_id
                                .as_ref()
                                .and_then(|s| data.recipes.get(s))
                                .and_then(|s| s.servings),
                            sub_recipe_id: l.sub_recipe_id.clone(),
                        }
                    })
                    .collect();
                (id.clone(), l)
            })
            .collect();
        let chosen = self.chosen_sections()?;
        let dish = |recipe: &str, servings: f64, ingredients: Vec<DishIngredient>| Dish {
            recipe_servings: data.recipes.get(recipe).and_then(|r| r.servings),
            servings: Some(servings).filter(|s| *s > 0.0),
            ingredients: ingredients
                .into_iter()
                .map(|i| as_usual(i, &usual, &groceries, &by_id))
                .collect(),
        };
        let mut all = vec![];
        let mut rows: Vec<Fields> = vec![];
        for (recipe, servings, picks) in dishes {
            let expanded = if picks.alt_at.is_empty() && picks.kind_at.is_empty() {
                expand_recipe(&lines, recipe)
            } else {
                let mut lines = lines.clone();
                if let Some(l) = lines.get_mut(recipe) {
                    apply_picks(l, picks, &by_id);
                }
                expand_recipe(&lines, recipe)
            };
            all.push(dish(recipe, *servings, expanded.items));
            if expanded.choices.is_empty() {
                continue;
            }
            let title: Option<String> =
                self.one("SELECT title FROM recipe WHERE id = ?1", [recipe])?;
            for c in expanded.choices {
                let options: Vec<Opt> = c
                    .options
                    .into_iter()
                    .map(|o| {
                        let one =
                            merge_dishes(&[dish(recipe, *servings, vec![o.line.clone()])], &chosen)
                                .into_iter()
                                .next();
                        Opt {
                            line: OptLine {
                                quantity: one.as_ref().and_then(|x| x.quantity),
                                unit: one.as_ref().and_then(|x| x.unit.clone()).or(o.line.unit),
                                name: one.map_or(o.line.name, |x| x.name),
                            },
                            items: merge_dishes(&[dish(recipe, *servings, o.items)], &chosen),
                        }
                    })
                    .collect();
                rows.push((
                    "list_choice",
                    new_id(),
                    vec![
                        ("deleted", json!(0)),
                        ("list_id", json!(list)),
                        ("recipe", json!(title)),
                        ("options", json!(options)),
                    ],
                ));
            }
        }
        self.put(list, &merge_dishes(&all, &chosen))?;
        self.store.write_changed(&rows)
    }

    /// The store section picked for a recipe line, by recipe and place in it.
    fn shop_sections(&self) -> Result<HashMap<(String, i64), Option<String>>> {
        let mut st = self.store.conn().prepare_cached("SELECT recipe_id, shop_section FROM ingredient WHERE deleted = 0 AND recipe_id IS NOT NULL ORDER BY recipe_id, position, id")?;
        let mut at: HashMap<String, i64> = HashMap::new();
        let mut out = HashMap::new();
        for r in st.query_map([], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?))
        })? {
            let (recipe, section) = r?;
            let n = at.entry(recipe.clone()).or_insert(0);
            out.insert((recipe, *n), section);
            *n += 1;
        }
        Ok(out)
    }

    /// Picks an option of a waiting choice (its items go on the list), or none.
    /// `all`: also for the other recipes on the list waiting for the same choice.
    pub fn pick_choice(&mut self, choice: &str, option: Option<i64>, all: bool) -> Result<()> {
        if all {
            let list: Option<String> =
                self.one("SELECT list_id FROM list_choice WHERE id = ?1", [choice])?;
            let choices = self.list(&list.unwrap_or_default())?.choices;
            if let Some(own) = choices.iter().find(|c| c.id == choice) {
                for c in &choices {
                    if c.id != choice && alike(&c.options, &own.options) {
                        self.pick_choice(&c.id, option, false)?;
                    }
                }
            }
        }
        self.must_exist("list_choice", choice)?;
        if let Some(n) = option {
            let list: String = self
                .one("SELECT list_id FROM list_choice WHERE id = ?1", [choice])?
                .unwrap_or_default();
            let options: Vec<Opt> =
                parse(self.one("SELECT options FROM list_choice WHERE id = ?1", [choice])?)
                    .unwrap_or_default();
            let o = usize::try_from(n)
                .ok()
                .and_then(|n| options.into_iter().nth(n))
                .ok_or_else(|| Error::Bad("option".into()))?;
            self.put(&list, &o.items)?;
        }
        self.store.delete("list_choice", choice)
    }
}

/// A recipe's lines with the alternatives and kinds picked in place: nothing is left
/// to ask about where one was picked.
fn apply_picks(lines: &mut Vec<RecipeLine>, p: &LogPicks, by_id: &HashMap<&str, &Grocery>) {
    for (main, used) in &p.alt_at {
        if !lines
            .iter()
            .any(|l| l.position == *used && (used == main || l.alternative_of == Some(*main)))
        {
            continue;
        }
        lines.retain(|l| {
            l.position == *used || (l.position != *main && l.alternative_of != Some(*main))
        });
        for l in lines.iter_mut().filter(|l| l.position == *used) {
            l.alternative_of = None;
        }
    }
    for (main, kind) in &p.kind_at {
        let used = p.alt_at.get(main).unwrap_or(main);
        if let (Some(l), Some(k)) = (
            lines.iter_mut().find(|l| l.position == *used),
            by_id.get(kind.as_str()),
        ) {
            l.ingredient.name = k.name.clone();
            l.ingredient.library_section = Some(k.shop_section.clone());
            l.ingredient.grocery_id = Some(k.id.clone());
        }
    }
}

/// A line's library entry changed to my usual kind of it ("Mjölk" -> "Lättmjölk").
fn as_usual(
    i: DishIngredient,
    usual: &Usual,
    all: &[Grocery],
    by_id: &HashMap<&str, &Grocery>,
) -> DishIngredient {
    let kind = i
        .grocery_id
        .as_ref()
        .and_then(|g| usual.get(g).filter(|u| is_kind_of(all, u, g)))
        .and_then(|u| by_id.get(u.as_str()));
    match kind {
        Some(k) => DishIngredient {
            name: k.name.clone(),
            library_section: Some(k.shop_section.clone()),
            grocery_id: Some(k.id.clone()),
            ..i
        },
        None => i,
    }
}
