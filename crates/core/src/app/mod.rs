//! What the screens show and do: queries that return ready-made view models
//! (`view`) and commands that write through the store, so every change syncs.
//! The Flutter app calls these through the bridge and has no rules of its own.
//!
//! "Today" and the hour come from the app: the device knows its time zone, and
//! tests can say what day it is.

mod backup;
mod body;
pub mod browse;
mod collections;
mod copies;
mod eatable;
pub mod editor;
mod giveaway;
pub mod library;
mod lists;
mod log;
mod out;
pub mod peers;
pub mod photos;
mod picks;
mod profile;
mod recipes;
pub mod sessions;
pub mod share;
pub mod sync;
mod targets;
pub mod tending;
#[cfg(test)]
mod tests;
pub mod tips;
pub mod toolbox;
mod train;
pub mod training;
mod training_share;
#[cfg(test)]
mod training_tests;
mod training_trends;
mod trends;
mod undo;
pub mod view;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use rusqlite::{OptionalExtension, Params};
use serde_json::Value;

use crate::Id;
use crate::food::groceries::Grocery;
use crate::food::recipe_nutrition::NData;
use crate::store::{Error, Result, Store, kitchen};

pub struct App {
    store: Store,
    /// The folder with photos, each named by its hash.
    blobs: PathBuf,
    /// The recipes and the library, read once and kept until something in them changes.
    data: Option<Arc<NData>>,
    library: Option<Arc<Vec<Grocery>>>,
    /// Dishes built from ingredients, counted.
    built: Option<Arc<out::BuiltDishes>>,
    /// Shown to someone to pair with, for a while.
    invitations: Vec<peers::Invitation>,
    undo: undo::Undo,
}

impl App {
    /// Opens (or makes) the database `frisk.db` and the photo folder `blobs/` in `dir`.
    pub fn open(dir: impl AsRef<Path>) -> Result<App> {
        let dir = dir.as_ref();
        let blobs = dir.join("blobs");
        std::fs::create_dir_all(&blobs)?;
        let app = App::with(Store::open(dir.join("frisk.db"))?, blobs);
        app.clear_drafts();
        Ok(app)
    }

    fn with(store: Store, blobs: PathBuf) -> App {
        App {
            store,
            blobs,
            data: None,
            library: None,
            built: None,
            invitations: vec![],
            undo: undo::Undo::default(),
        }
    }

    fn data(&mut self) -> Result<Arc<NData>> {
        if self.data.is_none() {
            self.data = Some(Arc::new(kitchen::ndata(&self.store)?));
        }
        Ok(self.data.clone().unwrap())
    }

    fn groceries(&mut self) -> Result<Arc<Vec<Grocery>>> {
        if self.library.is_none() {
            self.library = Some(Arc::new(kitchen::groceries(&self.store)?));
        }
        Ok(self.library.clone().unwrap())
    }

    /// Forgets what was read of the recipes and the library (after changing them).
    fn kitchen_changed(&mut self) {
        self.data = None;
        self.library = None;
        self.built = None;
    }

    /// The path of a photo, if it is on this device.
    fn photo(&self, blob: Option<String>) -> Option<String> {
        let p = self
            .blobs
            .join(blob.filter(|b| !b.is_empty() && b.chars().all(|c| c.is_ascii_alphanumeric()))?);
        p.exists().then(|| p.to_string_lossy().into_owned())
    }

    /// One value, or `None` when there is no such row (or it is null).
    fn one<T: rusqlite::types::FromSql>(&self, sql: &str, p: impl Params) -> Result<Option<T>> {
        Ok(self
            .store
            .conn()
            .prepare_cached(sql)?
            .query_row(p, |r| r.get::<_, Option<T>>(0))
            .optional()?
            .flatten())
    }

    /// The next position after the last of the rows matching `cond`.
    fn next_position(&self, tbl: &str, cond: &str, p: impl Params) -> Result<f64> {
        let max: Option<f64> = self.one(
            &format!("SELECT max(position) FROM {tbl} WHERE deleted = 0 AND {cond}"),
            p,
        )?;
        Ok(max.map_or(0.0, |m| m.floor() + 1.0))
    }

    /// Refuses a change to a row that isn't there (or is deleted).
    fn must_exist(&self, tbl: &str, id: &str) -> Result<()> {
        let n: Option<i64> = self.one(
            &format!("SELECT 1 FROM {tbl} WHERE id = ?1 AND deleted = 0"),
            [id],
        )?;
        n.map(|_| ())
            .ok_or_else(|| Error::Bad(format!("no such {tbl}")))
    }
}

fn json<T: serde::de::DeserializeOwned>(text: Option<String>) -> Option<T> {
    text.and_then(|t| serde_json::from_str(&t).ok())
}

fn opt(v: Option<f64>) -> Value {
    v.map_or(Value::Null, Value::from)
}

/// Text to store: trimmed, null when empty.
fn text(v: &str) -> Value {
    match v.trim() {
        "" => Value::Null,
        t => Value::from(t),
    }
}

/// The time as text, UTC.
fn now() -> String {
    jiff::Timestamp::now()
        .strftime("%Y-%m-%d %H:%M:%S")
        .to_string()
}

type Usual = std::collections::HashMap<Id, Id>;
