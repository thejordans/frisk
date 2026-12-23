//! Redskap: what we cook with, by type, and which of it a recipe needs (Food's
//! `server/tools.ts`). A recipe's steps point at a tool by its name, like at an
//! ingredient: "{Grillplanka|plankorna}".

use std::collections::HashSet;

use serde_json::json;

use super::view::*;
use super::{App, text};
use crate::food::groceries::capitalise;
use crate::food::refs::rename_refs;
use crate::food::shopping::name_key;
use crate::food::sv;
use crate::food::tools::{TOOL_TYPES, is_tool_type, tool_type_name, tool_type_of};
use crate::store::{Error, Fields, Result, new_id};

impl App {
    /// The tools by type, those whose name has what is typed in it.
    pub fn tools(&self, q: &str) -> Result<Vec<ToolGroup>> {
        let q = name_key(q);
        let mut st = self.store.conn().prepare_cached(
            "SELECT t.id, t.name, t.tool_type, (SELECT count(DISTINCT r.id) FROM recipe_tool x JOIN recipe r ON r.id = x.recipe_id WHERE x.tool_id = t.id AND x.deleted = 0 AND r.deleted = 0)
             FROM tool t WHERE t.deleted = 0 AND t.name IS NOT NULL",
        )?;
        let mut all: Vec<(&str, ToolRow)> = st
            .query_map([], |r| {
                let kind: Option<String> = r.get(2)?;
                Ok((
                    tool_type_of(kind.as_deref()).0,
                    ToolRow {
                        id: r.get(0)?,
                        name: r.get(1)?,
                        uses: r.get(3)?,
                    },
                ))
            })?
            .collect::<std::result::Result<_, _>>()?;
        all.retain(|(_, t)| name_key(&t.name).contains(&q));
        all.sort_by(|a, b| sv::cmp(&a.1.name, &b.1.name));
        let mut out: Vec<ToolGroup> = TOOL_TYPES
            .iter()
            .map(|(key, _)| ToolGroup {
                key: key.to_string(),
                name: tool_type_name(key).into(),
                tools: vec![],
            })
            .collect();
        for (key, t) in all {
            if let Some(g) = out.iter_mut().find(|g| g.key == key) {
                g.tools.push(t);
            }
        }
        out.retain(|g| !g.tools.is_empty());
        Ok(out)
    }

    pub fn tool(&self, id: &str) -> Result<ToolView> {
        self.must_exist("tool", id)?;
        let mut st = self.store.conn().prepare_cached(
            "SELECT DISTINCT r.id, r.title FROM recipe_tool x JOIN recipe r ON r.id = x.recipe_id WHERE x.tool_id = ?1 AND x.deleted = 0 AND r.deleted = 0",
        )?;
        let mut recipes: Vec<LinkView> = st
            .query_map([id], |r| {
                Ok(LinkView {
                    id: r.get(0)?,
                    title: r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                })
            })?
            .collect::<std::result::Result<_, _>>()?;
        recipes.sort_by(|a, b| sv::cmp(&a.title, &b.title));
        Ok(self.store.conn().query_row(
            "SELECT name, tool_type, note FROM tool WHERE id = ?1",
            [id],
            |r| {
                let kind: Option<String> = r.get(1)?;
                let key = tool_type_of(kind.as_deref()).0;
                Ok(ToolView {
                    id: Some(id.into()),
                    name: r.get::<_, Option<String>>(0)?.unwrap_or_default(),
                    tool_type: key.into(),
                    type_name: tool_type_name(key).into(),
                    note: r.get::<_, Option<String>>(2)?.unwrap_or_default(),
                    recipes,
                })
            },
        )?)
    }

    /// Adds or changes a tool; returns its id. Renamed, the steps that point at it follow.
    pub fn save_tool(&mut self, t: &ToolView) -> Result<String> {
        let name = capitalise(&t.name.split_whitespace().collect::<Vec<_>>().join(" "));
        if name.is_empty() {
            return Err(Error::Bad("name".into()));
        }
        // these would end a reference to it in the middle of its name
        if name.contains(['{', '}', '|', '#', '*']) {
            return Err(Error::Bad("tool_name".into()));
        }
        if !is_tool_type(&t.tool_type) {
            return Err(Error::Bad("type".into()));
        }
        if let Some(id) = &t.id {
            self.must_exist("tool", id)?;
        }
        let taken = self
            .tools("")?
            .iter()
            .flat_map(|g| &g.tools)
            .any(|x| Some(&x.id) != t.id.as_ref() && name_key(&x.name) == name_key(&name));
        if taken {
            return Err(Error::Bad("name_taken".into()));
        }
        let id = t.id.clone().unwrap_or_else(new_id);
        let mut rows: Vec<Fields> = vec![(
            "tool",
            id.clone(),
            vec![
                ("deleted", json!(0)),
                ("name", json!(name)),
                ("tool_type", json!(t.tool_type)),
                ("note", text(&t.note)),
            ],
        )];
        if t.id.is_some() {
            for r in self.tool(&id)?.recipes {
                // an ingredient with the same name comes first, as on the page
                let mut was: Vec<String> =
                    self.lines(&r.id)?.into_iter().map(|l| l.row.name).collect();
                let mut is = was.clone();
                for x in self.recipe_tools(&r.id)? {
                    is.push(if x.id == id {
                        name.clone()
                    } else {
                        x.name.clone()
                    });
                    was.push(x.name);
                }
                for (step, s) in self.steps(&r.id)? {
                    rows.push((
                        "step",
                        step,
                        vec![("text", json!(rename_refs(&s.text, &was, &is)))],
                    ));
                }
            }
        }
        self.store.write_changed(&rows)?;
        Ok(id)
    }

    /// Recipes no longer show it. They still know it, so it can be restored.
    pub fn delete_tool(&mut self, id: &str) -> Result<()> {
        self.must_exist("tool", id)?;
        self.store.delete("tool", id)
    }

    pub fn restore_tool(&mut self, id: &str) -> Result<()> {
        self.store.write("tool", id, &[("deleted", json!(0))])
    }

    // ------------------------------------------------------------ on a recipe

    pub(super) fn recipe_tools(&self, recipe: &str) -> Result<Vec<DraftTool>> {
        let mut st = self.store.conn().prepare_cached(
            "SELECT t.id, t.name, x.quantity FROM recipe_tool x JOIN tool t ON t.id = x.tool_id WHERE x.recipe_id = ?1 AND x.deleted = 0 AND t.deleted = 0 ORDER BY x.position, t.name",
        )?;
        let v = st
            .query_map([recipe], |r| {
                Ok(DraftTool {
                    id: r.get(0)?,
                    name: r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                    quantity: r.get(2)?,
                })
            })?
            .collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    /// What saving a recipe with these tools changes.
    pub(super) fn tool_changes(
        &self,
        recipe: &str,
        tools: &[DraftTool],
    ) -> Result<Vec<Fields<'static>>> {
        let mut out: Vec<Fields> = vec![];
        let mut kept = HashSet::new();
        for t in tools {
            if t.quantity.is_some_and(|q| !(q > 0.0 && q < 1000.0)) {
                return Err(Error::Bad("amount".into()));
            }
            // one removed from Redskap meanwhile isn't on the recipe any more
            if self.must_exist("tool", &t.id).is_err() || !kept.insert(&t.id) {
                continue;
            }
            out.push((
                "recipe_tool",
                format!("{recipe}/{}", t.id),
                vec![
                    ("deleted", json!(0)),
                    ("recipe_id", json!(recipe)),
                    ("tool_id", json!(t.id)),
                    ("position", json!(kept.len() - 1)),
                    ("quantity", json!(t.quantity.filter(|q| *q != 1.0))),
                ],
            ));
        }
        for t in self.recipe_tools(recipe)? {
            if !kept.contains(&t.id) {
                out.push((
                    "recipe_tool",
                    format!("{recipe}/{}", t.id),
                    vec![("deleted", json!(1))],
                ));
            }
        }
        Ok(out)
    }
}
