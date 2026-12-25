//! The local database: SQLite with Frisk's tables (`schema`), and every change
//! recorded as an operation that can be sent to other devices and merged there
//! (docs/ARCHITECTURE.md, "Store and sync").
//!
//! A change is one field of one row: (table, row id, column, JSON value), stamped
//! with a hybrid logical clock and the device that made it. Merging keeps, per
//! field, the change with the latest (clock, device): the last write wins. The
//! same set of changes gives the same database on every device, in whatever order
//! and however many times they arrive. Rows are never removed: `deleted = 1`.

pub mod hlc;
pub mod kitchen;
pub mod schema;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use rusqlite::types::Value as SqlValue;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use self::hlc::{Hlc, wall_ms};
use crate::Id;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("database: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("no such table or column: {0}")]
    Unknown(String),
    #[error("bad data: {0}")]
    Bad(String),
    #[error("file: {0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

/// One change: a field of a row, as made by a device at a time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Op {
    pub device: Id,
    /// The device's own counter, 1, 2, 3 …: what a peer has seen of it.
    pub seq: i64,
    pub hlc: String,
    pub tbl: String,
    pub row: Id,
    pub col: String,
    pub val: Value,
}

/// A row's fields to write (`Store::write_rows`).
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub tbl: String,
    pub id: Id,
    pub fields: Vec<(String, Value)>,
}

/// The same with borrowed names, as commands write them: table, id, fields.
pub type Fields<'a> = (&'a str, Id, Vec<(&'a str, Value)>);

/// A row as someone else has it: table, id, [(column, clock, value)].
pub type RowFields = (String, String, Vec<(String, String, Value)>);

/// How much of each device's changes a store has: device -> highest seq.
pub type Version = BTreeMap<Id, i64>;

/// A new id: a UUIDv7, which sorts by creation time.
pub fn new_id() -> Id {
    uuid::Uuid::now_v7().to_string()
}

fn to_sql(v: &Value) -> SqlValue {
    match v {
        Value::Null => SqlValue::Null,
        Value::Bool(b) => SqlValue::Integer(i64::from(*b)),
        Value::Number(n) => n.as_i64().map_or_else(
            || SqlValue::Real(n.as_f64().unwrap_or(0.0)),
            SqlValue::Integer,
        ),
        Value::String(s) => SqlValue::Text(s.clone()),
        other => SqlValue::Text(other.to_string()),
    }
}

fn to_json(v: &SqlValue) -> Value {
    match v {
        SqlValue::Null | SqlValue::Blob(_) => Value::Null,
        SqlValue::Integer(n) => Value::from(*n),
        SqlValue::Real(n) => Value::from(*n),
        SqlValue::Text(s) => Value::from(s.as_str()),
    }
}

/// The same stored value, whether a number came as 4 or 4.0.
fn same(a: &SqlValue, b: &SqlValue) -> bool {
    match (a, b) {
        (SqlValue::Real(x), SqlValue::Integer(y)) | (SqlValue::Integer(y), SqlValue::Real(x)) => {
            *x == *y as f64
        }
        _ => a == b,
    }
}

/// Tables that hold sync bookkeeping, not data.
/// Devices and people known, and what is shared with them.
const PEOPLE: [&str; 4] = ["own_device", "friend", "shared_list", "shared_collection"];

const BOOKKEEPING: [&str; 4] = ["meta", "crdt_op", "crdt_clock", "device"];

pub struct Store {
    db: Connection,
    device: Id,
    clock: Hlc,
    /// The columns of every data table, so changes from elsewhere can only touch them.
    columns: HashMap<String, HashSet<String>>,
    /// The wall clock (milliseconds); tests set their own.
    now: Box<dyn Fn() -> u64 + Send>,
    /// What changes replace, while that is written down (`record`).
    record: Option<Vec<Replaced>>,
}

/// A field as it was before a change, and what the change made it.
#[derive(Clone, Debug)]
pub struct Replaced {
    tbl: String,
    id: Id,
    col: String,
    /// None: there was no such row.
    was: Option<SqlValue>,
    now: SqlValue,
}

impl Store {
    pub fn open(path: impl AsRef<Path>) -> Result<Store> {
        Store::init(Connection::open(path)?)
    }

    pub fn open_in_memory() -> Result<Store> {
        Store::init(Connection::open_in_memory()?)
    }

    fn init(db: Connection) -> Result<Store> {
        db.pragma_update(None, "journal_mode", "WAL")?;
        db.set_prepared_statement_cache_capacity(256);
        migrate(&db)?;
        let device = match db
            .query_row("SELECT value FROM meta WHERE key = 'device'", [], |r| {
                r.get::<_, String>(0)
            })
            .optional()?
        {
            Some(d) => d,
            None => {
                let d = new_id();
                db.execute("INSERT INTO meta (key, value) VALUES ('device', ?1)", [&d])?;
                db.execute("INSERT INTO device (id, is_self) VALUES (?1, 1)", [&d])?;
                d
            }
        };
        let clock = db
            .query_row("SELECT value FROM meta WHERE key = 'clock'", [], |r| {
                r.get::<_, String>(0)
            })
            .optional()?
            .and_then(|s| Hlc::parse(&s))
            .unwrap_or_default();
        let mut columns: HashMap<String, HashSet<String>> = HashMap::new();
        let tables: Vec<String> = db
            .prepare("SELECT name FROM sqlite_master WHERE type = 'table'")?
            .query_map([], |r| r.get(0))?
            .collect::<std::result::Result<_, _>>()?;
        for t in tables
            .into_iter()
            .filter(|t| !BOOKKEEPING.contains(&t.as_str()))
        {
            let cols = db
                .prepare(&format!("PRAGMA table_info(\"{t}\")"))?
                .query_map([], |r| r.get::<_, String>(1))?
                .collect::<std::result::Result<_, _>>()?;
            columns.insert(t, cols);
        }
        Ok(Store {
            db,
            device,
            clock,
            columns,
            now: Box::new(wall_ms),
            record: None,
        })
    }

    /// This install's device id.
    pub fn device(&self) -> &str {
        &self.device
    }

    /// For reading: queries go straight to SQLite. Writes go through `write`.
    pub fn conn(&self) -> &Connection {
        &self.db
    }

    /// Replaces the wall clock (tests).
    pub fn set_time_source(&mut self, now: impl Fn() -> u64 + Send + 'static) {
        self.now = Box::new(now);
    }

    fn check(&self, tbl: &str, col: &str) -> Result<()> {
        match self.columns.get(tbl) {
            Some(cols) if cols.contains(col) && col != "id" => Ok(()),
            _ => Err(Error::Unknown(format!("{tbl}.{col}"))),
        }
    }

    /// A field as it is stored; None when there is no such row.
    fn stored(&self, tbl: &str, id: &str, col: &str) -> Result<Option<SqlValue>> {
        Ok(self
            .db
            .prepare_cached(&format!("SELECT \"{col}\" FROM \"{tbl}\" WHERE id = ?1"))?
            .query_row([id], |r| r.get(0))
            .optional()?)
    }

    /// From here on what changes replace is written down, until `recorded`.
    pub fn record(&mut self) {
        self.record = Some(vec![]);
    }

    pub fn recorded(&mut self) -> Vec<Replaced> {
        self.record.take().unwrap_or_default()
    }

    /// Makes things as they were before what was recorded, as changes that sync. What
    /// has been changed again since is left as it is.
    pub fn take_back(&mut self, what: &[Replaced]) -> Result<()> {
        let mut rows: Vec<Row> = vec![];
        for r in what.iter().rev() {
            if !self
                .stored(&r.tbl, &r.id, &r.col)?
                .is_some_and(|n| same(&n, &r.now))
            {
                continue;
            }
            let (col, val) = match &r.was {
                Some(v) => (r.col.clone(), to_json(v)),
                None => ("deleted".into(), Value::from(1)),
            };
            match rows.iter_mut().find(|x| x.tbl == r.tbl && x.id == r.id) {
                Some(row) => {
                    row.fields.retain(|(c, _)| *c != col);
                    row.fields.push((col, val));
                }
                None => rows.push(Row {
                    tbl: r.tbl.clone(),
                    id: r.id.clone(),
                    fields: vec![(col, val)],
                }),
            }
        }
        if rows.is_empty() {
            return Ok(());
        }
        self.write_rows(&rows)
    }

    /// Sets fields of a row (made if it doesn't exist), as changes that sync.
    pub fn write(&mut self, tbl: &str, row: &str, fields: &[(&str, Value)]) -> Result<()> {
        self.write_rows(&[Row {
            tbl: tbl.into(),
            id: row.into(),
            fields: fields
                .iter()
                .map(|(c, v)| (c.to_string(), v.clone()))
                .collect(),
        }])
    }

    /// Writes many rows in one transaction (imports): all of them, or none.
    pub fn write_rows(&mut self, rows: &[Row]) -> Result<()> {
        for r in rows {
            for (col, _) in &r.fields {
                self.check(&r.tbl, col)?;
            }
        }
        if self.record.is_some() {
            let mut seen = vec![];
            for r in rows {
                for (col, val) in &r.fields {
                    seen.push(Replaced {
                        was: self.stored(&r.tbl, &r.id, col)?,
                        tbl: r.tbl.clone(),
                        id: r.id.clone(),
                        col: col.clone(),
                        now: to_sql(val),
                    });
                }
            }
            self.record.get_or_insert_default().extend(seen);
        }
        let tx = self.db.transaction()?;
        let mut seq: i64 = tx.query_row(
            "SELECT coalesce(max(seq), 0) FROM crdt_op WHERE device = ?1",
            [&self.device],
            |r| r.get(0),
        )?;
        for r in rows {
            for (col, val) in &r.fields {
                self.clock = self.clock.tick((self.now)());
                seq += 1;
                let op = Op {
                    device: self.device.clone(),
                    seq,
                    hlc: self.clock.to_string(),
                    tbl: r.tbl.clone(),
                    row: r.id.clone(),
                    col: col.clone(),
                    val: val.clone(),
                };
                apply_one(&tx, &op)?;
            }
        }
        tx.execute(
            "INSERT OR REPLACE INTO meta (key, value) VALUES ('clock', ?1)",
            [self.clock.to_string()],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Writes rows, but only the fields that differ from what is there: saving a
    /// form doesn't make changes of what wasn't touched, so it can't undo an edit
    /// made to another field on another device.
    pub fn write_changed(&mut self, rows: &[Fields]) -> Result<()> {
        let mut out = vec![];
        for (tbl, id, fields) in rows {
            let mut changed = vec![];
            for (col, val) in fields {
                self.check(tbl, col)?;
                let now = self.stored(tbl, id, col)?;
                if !now.is_some_and(|n| same(&n, &to_sql(val))) {
                    changed.push((col.to_string(), val.clone()));
                }
            }
            if !changed.is_empty() {
                out.push(Row {
                    tbl: tbl.to_string(),
                    id: id.clone(),
                    fields: changed,
                });
            }
        }
        if out.is_empty() {
            Ok(())
        } else {
            self.write_rows(&out)
        }
    }

    /// A new row with these fields; returns its id.
    pub fn insert(&mut self, tbl: &str, fields: &[(&str, Value)]) -> Result<Id> {
        let id = new_id();
        let mut all: Vec<(&str, Value)> = vec![("deleted", Value::from(0))];
        all.extend(fields.iter().cloned());
        self.write(tbl, &id, &all)?;
        Ok(id)
    }

    /// Marks a row deleted (it stays, so the deletion syncs and can't be undone by older changes).
    pub fn delete(&mut self, tbl: &str, row: &str) -> Result<()> {
        self.write(tbl, row, &[("deleted", Value::from(1))])
    }

    /// Something this device remembers for itself: not data, and never synced.
    pub fn note(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .db
            .query_row(
                "SELECT value FROM meta WHERE key = ?1",
                [format!("note.{key}")],
                |r| r.get(0),
            )
            .optional()?)
    }

    pub fn set_note(&mut self, key: &str, value: Option<&str>) -> Result<()> {
        let key = format!("note.{key}");
        match value {
            Some(v) => self.db.execute(
                "INSERT OR REPLACE INTO meta (key, value) VALUES (?1, ?2)",
                [&key, v],
            )?,
            None => self.db.execute("DELETE FROM meta WHERE key = ?1", [&key])?,
        };
        Ok(())
    }

    /// Every row of a table with its fields, by id.
    fn all_rows(&self, tbl: &str) -> Result<HashMap<Id, HashMap<String, SqlValue>>> {
        let mut st = self.db.prepare(&format!("SELECT * FROM \"{tbl}\""))?;
        let cols: Vec<String> = st.column_names().into_iter().map(Into::into).collect();
        let mut out = HashMap::new();
        let mut rows = st.query([])?;
        while let Some(r) = rows.next()? {
            let mut fields = HashMap::new();
            for (i, c) in cols.iter().enumerate() {
                fields.insert(c.clone(), r.get::<_, SqlValue>(i)?);
            }
            if let Some(SqlValue::Text(id)) = fields.remove("id") {
                out.insert(id, fields);
            }
        }
        Ok(out)
    }

    /// Makes all data as it is in `other`, as new changes made here and now: what
    /// differs is set, what isn't there is marked deleted.
    pub fn become_like(&mut self, other: &Store) -> Result<()> {
        let mut out: Vec<Row> = vec![];
        let mut tables: Vec<&String> = self.columns.keys().collect();
        tables.sort();
        // whom one talks to is not undone by going back in time
        tables.retain(|t| !PEOPLE.contains(&t.as_str()));
        for tbl in tables {
            let mut mine = self.all_rows(tbl)?;
            for (id, theirs) in other.all_rows(tbl)? {
                let had = mine.remove(&id).unwrap_or_default();
                let fields: Vec<(String, Value)> = theirs
                    .into_iter()
                    .filter(|(c, v)| !had.get(c).is_some_and(|h| same(h, v)))
                    .filter_map(|(c, v)| {
                        Some((
                            c,
                            match v {
                                SqlValue::Null => Value::Null,
                                SqlValue::Integer(n) => n.into(),
                                SqlValue::Real(n) => n.into(),
                                SqlValue::Text(t) => t.into(),
                                SqlValue::Blob(_) => return None, // there are none
                            },
                        ))
                    })
                    .collect();
                if !fields.is_empty() {
                    out.push(Row {
                        tbl: tbl.clone(),
                        id,
                        fields,
                    });
                }
            }
            for (id, row) in mine {
                if row.get("deleted") != Some(&SqlValue::Integer(1)) {
                    out.push(Row {
                        tbl: tbl.clone(),
                        id,
                        fields: vec![("deleted".into(), 1.into())],
                    });
                }
            }
        }
        if out.is_empty() {
            return Ok(());
        }
        self.write_rows(&out)
    }

    /// Merges changes from elsewhere; returns how many were new. Changes to
    /// unknown tables or columns are refused (all of them, before any is applied).
    pub fn apply(&mut self, ops: &[Op]) -> Result<usize> {
        for op in ops {
            self.check(&op.tbl, &op.col)?;
            Hlc::parse(&op.hlc).ok_or_else(|| Error::Bad(format!("clock {}", op.hlc)))?;
        }
        let tx = self.db.transaction()?;
        let mut new = 0;
        for op in ops {
            let seen: bool = tx.query_row(
                "SELECT count(*) FROM crdt_op WHERE device = ?1 AND seq = ?2",
                params![op.device, op.seq],
                |r| r.get::<_, i64>(0),
            )? > 0;
            if seen {
                continue;
            }
            self.clock = self.clock.recv(Hlc::parse(&op.hlc).unwrap(), (self.now)());
            tx.execute(
                "INSERT OR IGNORE INTO device (id) VALUES (?1)",
                [&op.device],
            )?;
            apply_one(&tx, op)?;
            new += 1;
        }
        tx.execute(
            "INSERT OR REPLACE INTO meta (key, value) VALUES ('clock', ?1)",
            [self.clock.to_string()],
        )?;
        tx.commit()?;
        Ok(new)
    }

    /// The highest change seen from each device.
    pub fn version(&self) -> Result<Version> {
        let mut st = self
            .db
            .prepare("SELECT device, max(seq) FROM crdt_op GROUP BY device")?;
        let v = st
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    /// A device's changes numbered `from` to `to`.
    pub fn ops_of(&self, device: &str, from: i64, to: i64) -> Result<Vec<Op>> {
        let mut st = self.db.prepare_cached(
            "SELECT device, seq, hlc, tbl, row, col, val FROM crdt_op WHERE device = ?1 AND seq BETWEEN ?2 AND ?3 ORDER BY seq",
        )?;
        let v = st
            .query_map(params![device, from, to], read_op)?
            .collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    /// A row's fields as they are, each with its clock; those never set are left out.
    pub fn fields(
        &self,
        tbl: &str,
        row: &str,
        cols: &[&str],
    ) -> Result<Vec<(String, String, Value)>> {
        let mut out = vec![];
        for col in cols {
            self.check(tbl, col)?;
            let v: Option<(String, SqlValue)> = self
                .db
                .prepare_cached(&format!(
                    "SELECT c.hlc, t.\"{col}\" FROM crdt_clock c JOIN \"{tbl}\" t ON t.id = c.row WHERE c.tbl = ?1 AND c.row = ?2 AND c.col = ?3"
                ))?
                .query_row(params![tbl, row, col], |r| Ok((r.get(0)?, r.get(1)?)))
                .optional()?;
            if let Some((hlc, v)) = v {
                let v = match v {
                    SqlValue::Integer(n) => n.into(),
                    SqlValue::Real(n) => n.into(),
                    SqlValue::Text(t) => t.into(),
                    _ => Value::Null,
                };
                out.push((col.to_string(), hlc, v));
            }
        }
        Ok(out)
    }

    /// Takes the fields that are newer than here (`table, row, [(column, clock, value)]`),
    /// from someone whose changes we don't have. They become changes of this device's with
    /// the clock they had: the same on both sides, and nothing to send back. Returns how
    /// many. A clock far ahead of ours is not believed: it would win for ever.
    pub fn take_fields(&mut self, rows: &[RowFields]) -> Result<usize> {
        let latest = Hlc::default()
            .tick((self.now)() + 24 * 3600 * 1000)
            .to_string();
        let mut ops = vec![];
        let mut seq = self.version()?.get(&self.device).copied().unwrap_or(0);
        for (tbl, row, fields) in rows {
            for (col, hlc, val) in fields {
                self.check(tbl, col)?;
                // written our way, so that it sorts
                if !Hlc::parse(hlc).is_some_and(|h| h.to_string() == *hlc) || *hlc > latest {
                    continue;
                }
                let had: Option<String> = self
                    .db
                    .prepare_cached(
                        "SELECT hlc FROM crdt_clock WHERE tbl = ?1 AND row = ?2 AND col = ?3",
                    )?
                    .query_row(params![tbl, row, col], |r| r.get(0))
                    .optional()?;
                if had.is_some_and(|h| h >= *hlc) {
                    continue;
                }
                seq += 1;
                ops.push(Op {
                    device: self.device.clone(),
                    seq,
                    hlc: hlc.clone(),
                    tbl: tbl.clone(),
                    row: row.clone(),
                    col: col.clone(),
                    val: val.clone(),
                });
            }
        }
        if ops.is_empty() {
            Ok(0)
        } else {
            self.apply(&ops)
        }
    }

    /// From here on another device: this one's changes from `seq` on are the new one's
    /// 1, 2, 3 …, since the old numbers were used for something else.
    pub fn become_new_device(&mut self, seq: i64) -> Result<()> {
        let (old, new) = (self.device.clone(), new_id());
        let moved = self.ops_of(&old, seq, i64::MAX)?;
        let tx = self.db.transaction()?;
        tx.execute(
            "UPDATE crdt_op SET device = ?1, seq = seq - ?3 WHERE device = ?2 AND seq > ?3",
            params![new, old, seq - 1],
        )?;
        for o in &moved {
            tx.execute(
                "UPDATE crdt_clock SET device = ?1 WHERE tbl = ?2 AND row = ?3 AND col = ?4 AND hlc = ?5 AND device = ?6",
                params![new, o.tbl, o.row, o.col, o.hlc, old],
            )?;
        }
        tx.execute("UPDATE device SET is_self = 0 WHERE id = ?1", [&old])?;
        tx.execute("INSERT INTO device (id, is_self) VALUES (?1, 1)", [&new])?;
        tx.execute("UPDATE meta SET value = ?1 WHERE key = 'device'", [&new])?;
        tx.commit()?;
        self.device = new;
        Ok(())
    }

    /// Every change a peer with `have` hasn't seen, oldest first per device.
    pub fn ops_since(&self, have: &Version) -> Result<Vec<Op>> {
        let mut st = self.db.prepare(
            "SELECT device, seq, hlc, tbl, row, col, val FROM crdt_op ORDER BY device, seq",
        )?;
        let rows = st.query_map([], read_op)?;
        let mut out = vec![];
        for op in rows {
            let op = op?;
            if op.seq > have.get(&op.device).copied().unwrap_or(0) {
                out.push(op);
            }
        }
        Ok(out)
    }
}

/// device, seq, hlc, tbl, row, col, val
fn read_op(r: &rusqlite::Row) -> rusqlite::Result<Op> {
    Ok(Op {
        device: r.get(0)?,
        seq: r.get(1)?,
        hlc: r.get(2)?,
        tbl: r.get(3)?,
        row: r.get(4)?,
        col: r.get(5)?,
        val: serde_json::from_str(&r.get::<_, String>(6)?).unwrap_or(Value::Null),
    })
}

/// Records a change and, if it is the latest for its field, sets the field.
fn apply_one(tx: &Connection, op: &Op) -> Result<()> {
    tx.prepare_cached("INSERT INTO crdt_op (device, seq, hlc, tbl, row, col, val) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)")?.execute(
        params![op.device, op.seq, op.hlc, op.tbl, op.row, op.col, op.val.to_string()],
    )?;
    let current: Option<(String, String)> = tx
        .query_row(
            "SELECT hlc, device FROM crdt_clock WHERE tbl = ?1 AND row = ?2 AND col = ?3",
            params![op.tbl, op.row, op.col],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    if current
        .is_some_and(|(h, d)| (h.as_str(), d.as_str()) >= (op.hlc.as_str(), op.device.as_str()))
    {
        return Ok(()); // an equal or later change already set this field
    }
    tx.prepare_cached("INSERT OR REPLACE INTO crdt_clock (tbl, row, col, hlc, device) VALUES (?1, ?2, ?3, ?4, ?5)")?.execute(
        params![op.tbl, op.row, op.col, op.hlc, op.device],
    )?;
    // tbl and col were checked against the schema
    tx.prepare_cached(&format!(
        "INSERT OR IGNORE INTO \"{}\" (id) VALUES (?1)",
        op.tbl
    ))?
    .execute([&op.row])?;
    tx.prepare_cached(&format!(
        "UPDATE \"{}\" SET \"{}\" = ?1 WHERE id = ?2",
        op.tbl, op.col
    ))?
    .execute(params![to_sql(&op.val), op.row])?;
    Ok(())
}

fn migrate(db: &Connection) -> Result<()> {
    let at: usize = db.pragma_query_value(None, "user_version", |r| r.get(0))?;
    for (i, m) in schema::MIGRATIONS.iter().enumerate().skip(at) {
        db.execute_batch(&format!(
            "BEGIN; {m}; PRAGMA user_version = {}; COMMIT;",
            i + 1
        ))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
