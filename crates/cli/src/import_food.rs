//! Food's backup (`thejordans/food-data`: kitchen.db + images/) into a Frisk
//! database. Food's numeric ids become stable UUIDs (v5 of "food:<kind>:<id>"),
//! so importing again into the same or another database gives the same ids and
//! merges instead of duplicating. Photos are copied as blobs named by their
//! BLAKE3 hash. Personal data (log, weight, profile, goal, ratings, usual kinds,
//! collections and lists) only for the person asked for: Frisk has no accounts.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use anyhow::{Context, Result};
use frisk_core::store::{Row, Store};
use rusqlite::Connection;
use rusqlite::types::Value as Sql;
use serde_json::{Map, Value, json};

/// The namespace of every id made from a Food id.
const NS: uuid::Uuid = uuid::uuid!("6f0c9a6e-3b8e-4c1d-9a7e-f00d0000f00d");

fn uid(kind: &str, id: impl std::fmt::Display) -> String {
    uuid::Uuid::new_v5(&NS, format!("food:{kind}:{id}").as_bytes()).to_string()
}

fn val(v: Sql) -> Value {
    match v {
        Sql::Null => Value::Null,
        Sql::Integer(i) => json!(i),
        Sql::Real(f) => json!(f),
        Sql::Text(t) => Value::String(t),
        Sql::Blob(_) => Value::Null,
    }
}

/// The rows of a query as column name -> JSON value.
fn rows(db: &Connection, sql: &str) -> Result<Vec<Map<String, Value>>> {
    let mut st = db.prepare(sql).with_context(|| sql.to_string())?;
    let names: Vec<String> = st.column_names().into_iter().map(String::from).collect();
    let out = st
        .query_map([], |r| {
            let mut m = Map::new();
            for (i, n) in names.iter().enumerate() {
                m.insert(n.clone(), val(r.get(i)?));
            }
            Ok(m)
        })?
        .collect::<Result<_, _>>()?;
    Ok(out)
}

fn s(r: &Map<String, Value>, k: &str) -> String {
    match &r[k] {
        Value::String(x) => x.clone(),
        other => other.to_string(),
    }
}

/// A foreign id: the UUID of a Food id, or null.
fn fk(r: &Map<String, Value>, k: &str, kind: &str) -> Value {
    match &r[k] {
        Value::Null => Value::Null,
        v => Value::String(uid(kind, v)),
    }
}

/// A JSON text column as JSON (null when empty or broken).
fn js(r: &Map<String, Value>, k: &str) -> Value {
    r[k].as_str()
        .and_then(|t| serde_json::from_str(t).ok())
        .unwrap_or(Value::Null)
}

/// Facts with Food's grocery ids as UUIDs.
fn facts(v: Value) -> Value {
    let mut v = v;
    if let Some(p) = v.get_mut("plants").and_then(Value::as_array_mut) {
        for x in p.iter_mut() {
            *x = Value::String(uid("grocery", x.clone()));
        }
    }
    v
}

/// A log entry's picks with grocery ids as UUIDs (positions stay: lines keep Food's positions).
fn picks(v: Value) -> Value {
    let mut v = v;
    let fix = |o: &mut Value| {
        if let Some(g) = o.get_mut("grocery_id").filter(|g| !g.is_null()) {
            *g = Value::String(uid("grocery", g.clone()));
        }
    };
    if let Some(m) = v.get_mut("kindAt").and_then(Value::as_object_mut) {
        for x in m.values_mut() {
            *x = Value::String(uid("grocery", x.clone()));
        }
    }
    if let Some(m) = v.get_mut("lineAt").and_then(Value::as_object_mut) {
        m.values_mut().for_each(fix);
    }
    if let Some(a) = v.get_mut("extra").and_then(Value::as_array_mut) {
        a.iter_mut().for_each(fix);
    }
    v
}

struct Out {
    rows: Vec<Row>,
    counts: BTreeMap<&'static str, usize>,
}

impl Out {
    fn add(&mut self, tbl: &'static str, id: String, fields: Vec<(&str, Value)>) {
        let mut f: Vec<(String, Value)> = vec![("deleted".into(), json!(0))];
        f.extend(fields.into_iter().map(|(k, v)| (k.to_string(), v)));
        self.rows.push(Row {
            tbl: tbl.into(),
            id,
            fields: f,
        });
        *self.counts.entry(tbl).or_insert(0) += 1;
    }
}

pub fn run(from: &Path, to: &Path, person: Option<i64>) -> Result<String> {
    let db = Connection::open_with_flags(
        from.join("kitchen.db"),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .context("opening kitchen.db")?;
    let mut o = Out {
        rows: vec![],
        counts: BTreeMap::new(),
    };
    let mut notes = String::new();

    // ---- the library
    for r in rows(&db, "SELECT * FROM grocery")? {
        let id = uid("grocery", &r["id"]);
        o.add(
            "grocery",
            id,
            vec![
                ("name", r["name_sv"].clone()),
                ("plural", r["plural_sv"].clone()),
                ("parent_id", fk(&r, "parent_id", "grocery")),
                ("is_kind", r["is_kind"].clone()),
                ("food_group", r["food_group"].clone()),
                ("color", r["color"].clone()),
                ("category", r["category"].clone()),
                ("shop_section", r["shop_section"].clone()),
                ("nutrition", js(&r, "nutrition")),
                ("nutrition_source", r["nutrition_source"].clone()),
                ("nutrition_note", r["nutrition_note"].clone()),
                ("nutrition_edited", js(&r, "nutrition_edited")),
                ("lmv_id", r["lmv_id"].clone()),
                ("lmv_name", r["lmv_name"].clone()),
                ("brand", r["brand"].clone()),
                ("off_code", r["off_code"].clone()),
                ("parts_weight", r["parts_weight"].clone()),
                ("created_at", r["created_at"].clone()),
                ("updated_at", r["updated_at"].clone()),
            ],
        );
    }
    for r in rows(&db, "SELECT * FROM grocery_unit")? {
        let g = uid("grocery", &r["grocery_id"]);
        o.add(
            "grocery_unit",
            format!("{g}/{}", s(&r, "unit")),
            vec![
                ("grocery_id", json!(g)),
                ("unit", r["unit"].clone()),
                ("grams", r["grams"].clone()),
            ],
        );
    }
    for r in rows(&db, "SELECT * FROM grocery_barcode")? {
        o.add(
            "grocery_barcode",
            s(&r, "code"),
            vec![("grocery_id", fk(&r, "grocery_id", "grocery"))],
        );
    }
    for r in rows(&db, "SELECT * FROM grocery_part")? {
        let id = uid(
            "grocery_part",
            format!("{}/{}", r["grocery_id"], r["position"]),
        );
        o.add(
            "grocery_part",
            id,
            vec![
                ("grocery_id", fk(&r, "grocery_id", "grocery")),
                ("position", r["position"].clone()),
                ("part_id", fk(&r, "part_id", "grocery")),
                ("quantity", r["quantity"].clone()),
                ("unit", r["unit"].clone()),
            ],
        );
    }
    for r in rows(&db, "SELECT * FROM tool")? {
        o.add(
            "tool",
            uid("tool", &r["id"]),
            vec![
                ("name", r["name"].clone()),
                ("tool_type", r["type"].clone()),
                ("note", r["note"].clone()),
            ],
        );
    }

    // ---- recipes
    for r in rows(&db, "SELECT * FROM recipe")? {
        o.add(
            "recipe",
            uid("recipe", &r["id"]),
            vec![
                ("slug", r["slug"].clone()),
                ("title", r["title_sv"].clone()),
                ("description", r["description_sv"].clone()),
                ("servings", r["servings"].clone()),
                ("servings_max", r["servings_max"].clone()),
                ("yield_unit", r["yield_unit"].clone()),
                ("minutes", r["minutes"].clone()),
                ("kind", r["kind"].clone()),
                ("nutrition", js(&r, "nutrition")),
                ("created_at", r["created_at"].clone()),
                ("updated_at", r["updated_at"].clone()),
            ],
        );
    }
    for r in rows(&db, "SELECT * FROM recipe_tag")? {
        let rid = uid("recipe", &r["recipe_id"]);
        o.add(
            "recipe_tag",
            format!("{rid}/{}", s(&r, "tag")),
            vec![("recipe_id", json!(rid)), ("tag", r["tag"].clone())],
        );
    }
    for r in rows(&db, "SELECT * FROM recipe_tool")? {
        let (rid, tid) = (uid("recipe", &r["recipe_id"]), uid("tool", &r["tool_id"]));
        o.add(
            "recipe_tool",
            format!("{rid}/{tid}"),
            vec![
                ("recipe_id", json!(rid)),
                ("tool_id", json!(tid)),
                ("position", r["position"].clone()),
                ("quantity", r["quantity"].clone()),
            ],
        );
    }
    for r in rows(&db, "SELECT * FROM ingredient")? {
        let at = |p: &Value| uid("ingredient", format!("{}/{p}", r["recipe_id"]));
        o.add(
            "ingredient",
            at(&r["position"]),
            vec![
                ("recipe_id", fk(&r, "recipe_id", "recipe")),
                ("position", r["position"].clone()),
                ("section", r["section_sv"].clone()),
                ("quantity_min", r["quantity_min"].clone()),
                ("quantity_max", r["quantity_max"].clone()),
                ("unit", r["unit"].clone()),
                ("name", r["name_sv"].clone()),
                ("note", r["note_sv"].clone()),
                ("original", r["original"].clone()),
                ("shop_section", r["shop_section"].clone()),
                ("grocery_id", fk(&r, "grocery_id", "grocery")),
                ("sub_recipe_id", fk(&r, "sub_recipe_id", "recipe")),
                (
                    "alternative_of",
                    if r["alternative_of"].is_null() {
                        Value::Null
                    } else {
                        json!(at(&r["alternative_of"]))
                    },
                ),
            ],
        );
    }
    for r in rows(&db, "SELECT * FROM step")? {
        o.add(
            "step",
            uid("step", format!("{}/{}", r["recipe_id"], r["position"])),
            vec![
                ("recipe_id", fk(&r, "recipe_id", "recipe")),
                ("position", r["position"].clone()),
                ("section", r["section_sv"].clone()),
                ("text", r["text_sv"].clone()),
                ("numbered", r["numbered"].clone()),
            ],
        );
    }

    // ---- photos: copied as blobs named by their hash
    let blobs = to.parent().unwrap_or(Path::new(".")).join("blobs");
    std::fs::create_dir_all(&blobs)?;
    let mut missing = 0;
    for r in rows(&db, "SELECT * FROM recipe_image")? {
        let path = from.join("images").join(s(&r, "key_orig"));
        let Ok(bytes) = std::fs::read(&path) else {
            missing += 1;
            continue;
        };
        let hash = blake3::hash(&bytes).to_hex().to_string();
        let dest = blobs.join(&hash);
        if !dest.exists() {
            std::fs::write(&dest, &bytes)?;
        }
        o.add(
            "recipe_image",
            uid(
                "recipe_image",
                format!("{}/{}", r["recipe_id"], r["position"]),
            ),
            vec![
                ("recipe_id", fk(&r, "recipe_id", "recipe")),
                ("position", r["position"].clone()),
                ("blob", json!(hash)),
                ("rotation", r["rotation"].clone()),
                ("crop", r["crop"].clone()),
            ],
        );
    }
    if missing > 0 {
        let _ = writeln!(
            notes,
            "{missing} photos not found under {}",
            from.join("images").display()
        );
    }

    // ---- eating out
    for r in rows(&db, "SELECT * FROM place")? {
        o.add(
            "place",
            uid("place", &r["id"]),
            vec![("name", r["name"].clone()), ("note", r["note"].clone())],
        );
    }
    for r in rows(&db, "SELECT * FROM dish")? {
        o.add(
            "dish",
            uid("dish", &r["id"]),
            vec![
                ("place_id", fk(&r, "place_id", "place")),
                ("name", r["name"].clone()),
                ("nutrition", js(&r, "nutrition")),
                ("source", r["source"].clone()),
                ("note", r["note"].clone()),
                ("restaurant_extra", r["restaurant_extra"].clone()),
                ("facts", facts(js(&r, "facts"))),
            ],
        );
    }
    for r in rows(&db, "SELECT * FROM dish_part")? {
        o.add(
            "dish_part",
            uid("dish_part", format!("{}/{}", r["dish_id"], r["position"])),
            vec![
                ("dish_id", fk(&r, "dish_id", "dish")),
                ("position", r["position"].clone()),
                ("grocery_id", fk(&r, "grocery_id", "grocery")),
                ("sub_recipe_id", fk(&r, "sub_recipe_id", "recipe")),
                ("quantity", r["quantity"].clone()),
                ("unit", r["unit"].clone()),
                ("name", r["name_sv"].clone()),
            ],
        );
    }
    for r in rows(&db, "SELECT * FROM food_shopping_section")? {
        o.add(
            "section_choice",
            s(&r, "name"),
            vec![("section", r["section"].clone())],
        );
    }

    // ---- one person's own things
    if let Some(p) = person {
        let email: Option<String> = db
            .query_row("SELECT email FROM person WHERE id = ?1", [p], |r| r.get(0))
            .ok();
        anyhow::ensure!(email.is_some(), "no person {p} in kitchen.db");
        let mine = |t: &str, owner: &str, share: &str, key: &str| {
            format!(
                "SELECT * FROM {t} WHERE {owner} = {p} OR id IN (SELECT {key} FROM {share} WHERE person_id = {p})"
            )
        };
        for r in rows(
            &db,
            &mine(
                "food_collection",
                "owner_id",
                "food_collection_share",
                "collection_id",
            ),
        )? {
            o.add(
                "collection",
                uid("collection", &r["id"]),
                vec![
                    ("name", r["name"].clone()),
                    ("by_day", r["by_day"].clone()),
                    ("week", r["week"].clone()),
                ],
            );
            for i in rows(
                &db,
                &format!(
                    "SELECT * FROM food_collection_item WHERE collection_id = {}",
                    r["id"]
                ),
            )? {
                o.add(
                    "collection_item",
                    uid("collection_item", &i["id"]),
                    vec![
                        ("collection_id", fk(&i, "collection_id", "collection")),
                        ("recipe_id", fk(&i, "recipe_id", "recipe")),
                        ("title", i["title"].clone()),
                        ("weekday", i["weekday"].clone()),
                        ("servings", i["servings"].clone()),
                        ("position", i["position"].clone()),
                    ],
                );
            }
        }
        for r in rows(
            &db,
            &mine("food_list", "owner_id", "food_list_share", "list_id"),
        )? {
            o.add(
                "list",
                uid("list", &r["id"]),
                vec![("name", r["name"].clone())],
            );
            for i in rows(
                &db,
                &format!("SELECT * FROM food_list_item WHERE list_id = {}", r["id"]),
            )? {
                o.add(
                    "list_item",
                    uid("list_item", &i["id"]),
                    vec![
                        ("list_id", fk(&i, "list_id", "list")),
                        ("name", i["name"].clone()),
                        ("quantity", i["quantity"].clone()),
                        ("unit", i["unit"].clone()),
                        ("section", i["section"].clone()),
                        ("checked", i["checked"].clone()),
                        ("grocery_id", fk(&i, "grocery_id", "grocery")),
                        ("position", i["id"].clone()),
                    ],
                );
            }
            for i in rows(
                &db,
                &format!("SELECT * FROM food_list_choice WHERE list_id = {}", r["id"]),
            )? {
                o.add(
                    "list_choice",
                    uid("list_choice", &i["id"]),
                    vec![
                        ("list_id", fk(&i, "list_id", "list")),
                        ("recipe", i["recipe_sv"].clone()),
                        ("options", js(&i, "options")),
                    ],
                );
            }
        }
        for r in rows(
            &db,
            &format!("SELECT * FROM food_log WHERE person_id = {p}"),
        )? {
            o.add(
                "log_entry",
                uid("log", &r["id"]),
                vec![
                    ("day", r["day"].clone()),
                    ("meal", r["meal"].clone()),
                    ("position", r["position"].clone()),
                    ("recipe_id", fk(&r, "recipe_id", "recipe")),
                    ("grocery_id", fk(&r, "grocery_id", "grocery")),
                    ("dish_id", fk(&r, "dish_id", "dish")),
                    ("amount", r["amount"].clone()),
                    ("unit", r["unit"].clone()),
                    ("title", r["title"].clone()),
                    ("picks", picks(js(&r, "picks"))),
                    ("nutrition", js(&r, "nutrition")),
                    ("complete", r["complete"].clone()),
                    ("note", r["note"].clone()),
                    ("facts", facts(js(&r, "facts"))),
                    // "fast" (before 0019's three tags) is eating out
                    (
                        "tag",
                        if r["tag"] == json!("fast") {
                            json!("out")
                        } else {
                            r["tag"].clone()
                        },
                    ),
                    ("created_at", r["created_at"].clone()),
                ],
            );
        }
        for r in rows(
            &db,
            &format!("SELECT * FROM food_weight WHERE person_id = {p}"),
        )? {
            o.add("weight", s(&r, "day"), vec![("kg", r["kg"].clone())]);
        }
        for r in rows(
            &db,
            &format!("SELECT * FROM food_goal WHERE person_id = {p}"),
        )? {
            o.add(
                "goal",
                "goal".into(),
                vec![
                    ("kcal", r["kcal"].clone()),
                    ("protein", r["protein"].clone()),
                    ("fat", r["fat"].clone()),
                    ("carbs", r["carbs"].clone()),
                    ("weight", r["weight"].clone()),
                ],
            );
        }
        for r in rows(
            &db,
            &format!("SELECT * FROM food_profile WHERE person_id = {p}"),
        )? {
            let f: Vec<(&str, Value)> = [
                "sex",
                "height",
                "birth_date",
                "activity",
                "pace",
                "protein_per_kg",
                "fat_pct",
                "auto",
                "adaptive",
                "tracking",
                "show_kcal",
            ]
            .iter()
            .map(|k| (*k, r[*k].clone()))
            .collect();
            let mut f = f;
            f.push(("targets", js(&r, "targets")));
            o.add("profile", "profile".into(), f);
        }
        for r in rows(
            &db,
            &format!("SELECT * FROM food_rating WHERE person_id = {p}"),
        )? {
            o.add(
                "rating",
                uid("recipe", &r["recipe_id"]),
                vec![("stars", r["stars"].clone())],
            );
        }
        let email = email.unwrap().replace('\'', "''");
        for r in rows(
            &db,
            &format!("SELECT * FROM food_favourite WHERE email = '{email}'"),
        )? {
            o.add("favourite", uid("recipe", &r["recipe_id"]), vec![]);
        }
        for r in rows(
            &db,
            &format!("SELECT * FROM food_kind_pref WHERE person_id = {p}"),
        )? {
            o.add(
                "kind_pref",
                uid("grocery", &r["grocery_id"]),
                vec![("kind_id", fk(&r, "kind_id", "grocery"))],
            );
        }
    }

    let mut store = Store::open(to).with_context(|| format!("opening {}", to.display()))?;
    store.write_rows(&o.rows)?;

    let mut report = format!(
        "Imported into {} (photos in {}):\n",
        to.display(),
        blobs.display()
    );
    for (t, n) in &o.counts {
        let _ = writeln!(report, "  {t:16} {n}");
    }
    report += &notes;
    Ok(report)
}
