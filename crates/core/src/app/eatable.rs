//! Mat: one search over recipes, ingredients and what is eaten out, and which of them
//! one uses oneself.

use std::collections::HashMap;

use crate::food::categories::category_of;
use crate::food::dishes::search_out;
use crate::food::groceries::{Suggestion, suggest};
use crate::food::nutrients::resolve;
use crate::food::shopping::name_key;
use crate::store::Result;

use super::App;
use super::library::category;
use super::view::{FoodList, FoodRow, FoodSearch};

/// More than this no one scrolls through: the search says how many there are.
const MOST: usize = 60;

fn list(rows: Vec<FoodRow>, limit: usize) -> FoodList {
    FoodList {
        count: rows.len() as i64,
        rows: rows.into_iter().take(limit).collect(),
    }
}

impl App {
    /// Everything called what is typed. A recipe is found by its category and its
    /// ingredients too, after those called it.
    pub fn food_search(&mut self, q: &str) -> Result<FoodSearch> {
        let k = name_key(q);
        let mut cards = if k.is_empty() {
            vec![]
        } else {
            self.recipes(q)?
        };
        cards.sort_by_key(|c| !name_key(&c.title).contains(&k));
        let recipes = cards
            .into_iter()
            .map(|c| FoodRow {
                kind: "recipe".into(),
                detail: match c.minutes {
                    Some(m) => format!("{m} min"),
                    None => String::new(),
                },
                id: c.id,
                title: c.title,
                kcal: c.kcal,
                photo: c.photo,
            })
            .collect();
        let all = self.groceries()?;
        let ids: Vec<String> = suggest(q, &all, &[], all.len())
            .into_iter()
            .filter_map(|s| match s {
                Suggestion::Grocery { grocery, .. } => Some(grocery.id),
                Suggestion::Recipe { .. } => None,
            })
            .collect();
        let groceries = self.grocery_rows(&ids)?;
        let found = search_out(&self.places()?, q, usize::MAX);
        let mut out: Vec<FoodRow> = found
            .places
            .iter()
            .map(|p| FoodRow {
                kind: "place".into(),
                id: p.id.clone(),
                title: p.name.clone(),
                detail: String::new(),
                kcal: None,
                photo: None,
            })
            .collect();
        out.extend(found.dishes.iter().map(|h| FoodRow {
            kind: "dish".into(),
            id: h.dish.id.clone(),
            title: h.dish.name.clone(),
            detail: h.place_name.clone(),
            kcal: h.dish.nutrition.get("kcal").copied(),
            photo: None,
        }));
        Ok(FoodSearch {
            recipes: list(recipes, MOST),
            groceries: list(groceries, MOST),
            out: list(out, MOST),
        })
    }

    fn grocery_rows(&mut self, ids: &[String]) -> Result<Vec<FoodRow>> {
        let all = self.groceries()?;
        let data = self.data()?;
        let by_id: HashMap<&str, _> = all.iter().map(|g| (g.id.as_str(), g)).collect();
        Ok(ids
            .iter()
            .filter_map(|id| by_id.get(id.as_str()))
            .map(|g| FoodRow {
                kind: "grocery".into(),
                id: g.id.clone(),
                title: g.name.clone(),
                detail: g
                    .brand
                    .clone()
                    .unwrap_or_else(|| category_of(Some(category(g))).shown().into()),
                kcal: resolve(&g.id, |i| data.entry(i))
                    .nutrition
                    .and_then(|n| n.get("kcal").copied()),
                photo: None,
            })
            .collect())
    }

    /// The ingredients one uses: those logged most, then those in most recipes.
    pub fn my_groceries(&mut self, limit: i64) -> Result<FoodList> {
        let ids: Vec<String> = {
            let mut st = self.store.conn().prepare_cached(
                "SELECT g.id,
                   (SELECT count(*) FROM log_entry l WHERE l.grocery_id = g.id AND l.deleted = 0) AS logged,
                   (SELECT count(DISTINCT r.id) FROM ingredient i JOIN recipe r ON r.id = i.recipe_id
                    WHERE i.grocery_id = g.id AND i.deleted = 0 AND r.deleted = 0) AS used
                 FROM grocery g WHERE g.deleted = 0 AND (logged > 0 OR used > 0)
                 ORDER BY logged DESC, used DESC, g.name, g.id",
            )?;
            st.query_map([], |r| r.get(0))?
                .collect::<std::result::Result<_, _>>()?
        };
        Ok(list(self.grocery_rows(&ids)?, limit.max(0) as usize))
    }

    /// The dishes one has had, the latest first.
    pub fn my_dishes(&mut self, limit: i64) -> Result<FoodList> {
        let ids: Vec<String> = {
            let mut st = self.store.conn().prepare_cached(
                "SELECT dish_id FROM log_entry WHERE deleted = 0 AND dish_id IS NOT NULL
                 GROUP BY dish_id ORDER BY max(day) DESC, count(*) DESC, dish_id",
            )?;
            st.query_map([], |r| r.get(0))?
                .collect::<std::result::Result<_, _>>()?
        };
        let places = self.places()?;
        let rows = ids
            .iter()
            .filter_map(|id| {
                places
                    .iter()
                    .find_map(|p| Some((p, p.dishes.iter().find(|d| d.id == *id)?)))
            })
            .map(|(p, d)| FoodRow {
                kind: "dish".into(),
                id: d.id.clone(),
                title: d.name.clone(),
                detail: p.name.clone(),
                kcal: d.nutrition.get("kcal").copied(),
                photo: None,
            })
            .collect();
        Ok(list(rows, limit.max(0) as usize))
    }
}
