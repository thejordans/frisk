use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use proptest::prelude::*;
use serde_json::json;

use super::*;

/// A store whose wall clock is a counter we control.
fn store_at(start: u64) -> (Store, Arc<AtomicU64>) {
    let mut s = Store::open_in_memory().unwrap();
    let t = Arc::new(AtomicU64::new(start));
    let t2 = t.clone();
    s.set_time_source(move || t2.load(Ordering::SeqCst));
    (s, t)
}

fn get(s: &Store, tbl: &str, row: &str, col: &str) -> Option<SqlValue> {
    s.conn()
        .query_row(
            &format!("SELECT \"{col}\" FROM \"{tbl}\" WHERE id = ?1"),
            [row],
            |r| r.get::<_, SqlValue>(0),
        )
        .optional()
        .unwrap()
}

/// Everything in the data tables, for comparing two stores.
fn dump(s: &Store) -> Vec<(String, Vec<Vec<SqlValue>>)> {
    let mut tables: Vec<&String> = s.columns.keys().collect();
    tables.sort();
    tables
        .into_iter()
        .map(|t| {
            let mut st = s
                .conn()
                .prepare(&format!("SELECT * FROM \"{t}\" ORDER BY id"))
                .unwrap();
            let n = st.column_count();
            let rows = st
                .query_map([], |r| {
                    (0..n)
                        .map(|i| r.get::<_, SqlValue>(i))
                        .collect::<std::result::Result<Vec<_>, _>>()
                })
                .unwrap()
                .map(|r| r.unwrap())
                .collect();
            (t.clone(), rows)
        })
        .collect()
}

#[test]
fn migrates_and_has_a_device_id() {
    let (s, _) = store_at(1);
    let v: i64 = s
        .conn()
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap();
    assert_eq!(v as usize, schema::MIGRATIONS.len());
    assert_eq!(s.device().len(), 36);
    assert!(s.columns["recipe"].contains("title"));
    assert!(!s.columns.contains_key("crdt_op"));
}

#[test]
fn keeps_its_device_id_and_clock_when_reopened() {
    let dir = std::env::temp_dir().join(format!("frisk-test-{}", new_id()));
    let path = dir.with_extension("db");
    let (device, clock) = {
        let mut s = Store::open(&path).unwrap();
        s.insert("recipe", &[("title", json!("Lasagne"))]).unwrap();
        (s.device().to_string(), s.clock)
    };
    let s = Store::open(&path).unwrap();
    assert_eq!(s.device(), device);
    assert_eq!(s.clock, clock);
    drop(s);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn writes_fields_as_changes() {
    let (mut s, _) = store_at(1000);
    let id = s
        .insert(
            "recipe",
            &[
                ("title", json!("Lasagne")),
                ("servings", json!(4)),
                ("nutrition", json!({ "kcal": 600 })),
            ],
        )
        .unwrap();
    assert_eq!(
        get(&s, "recipe", &id, "title"),
        Some(SqlValue::Text("Lasagne".into()))
    );
    assert_eq!(
        get(&s, "recipe", &id, "servings"),
        Some(SqlValue::Real(4.0))
    );
    assert_eq!(
        get(&s, "recipe", &id, "nutrition"),
        Some(SqlValue::Text(r#"{"kcal":600}"#.into()))
    );
    assert_eq!(s.version().unwrap()[s.device()], 4); // deleted, title, servings, nutrition
    s.delete("recipe", &id).unwrap();
    assert_eq!(
        get(&s, "recipe", &id, "deleted"),
        Some(SqlValue::Integer(1))
    );
}

#[test]
fn refuses_unknown_tables_and_columns() {
    let (mut s, _) = store_at(1);
    assert!(matches!(
        s.write("nope", "x", &[("a", json!(1))]),
        Err(Error::Unknown(_))
    ));
    assert!(matches!(
        s.write("recipe", "x", &[("title; DROP TABLE recipe", json!(1))]),
        Err(Error::Unknown(_))
    ));
    assert!(matches!(
        s.write("recipe", "x", &[("id", json!("y"))]),
        Err(Error::Unknown(_))
    ));
    let bad = Op {
        device: "d".into(),
        seq: 1,
        hlc: Hlc::default().to_string(),
        tbl: "crdt_clock".into(),
        row: "x".into(),
        col: "hlc".into(),
        val: json!("z"),
    };
    assert!(s.apply(&[bad]).is_err());
}

#[test]
fn two_devices_end_up_the_same() {
    let (mut a, _) = store_at(1000);
    let (mut b, _) = store_at(1000);
    let id = a
        .insert(
            "list_item",
            &[("name", json!("Mjölk")), ("quantity", json!(2))],
        )
        .unwrap();
    b.write("list_item", &id, &[("checked", json!(1))]).unwrap();
    let to_b = a.ops_since(&b.version().unwrap()).unwrap();
    let to_a = b.ops_since(&a.version().unwrap()).unwrap();
    assert_eq!(b.apply(&to_b).unwrap(), to_b.len());
    assert_eq!(a.apply(&to_a).unwrap(), to_a.len());
    assert_eq!(dump(&a), dump(&b));
    assert_eq!(
        get(&a, "list_item", &id, "checked"),
        Some(SqlValue::Integer(1))
    );
    // again: nothing new
    assert_eq!(a.apply(&to_a).unwrap(), 0);
    assert!(a.ops_since(&b.version().unwrap()).unwrap().is_empty());
}

#[test]
fn the_later_change_to_a_field_wins_on_both() {
    let (mut a, ta) = store_at(1000);
    let (mut b, tb) = store_at(1000);
    let id = a.insert("list_item", &[("name", json!("Mjölk"))]).unwrap();
    b.apply(&a.ops_since(&Version::new()).unwrap()).unwrap();
    ta.store(2000, Ordering::SeqCst);
    a.write("list_item", &id, &[("quantity", json!(1))])
        .unwrap();
    tb.store(3000, Ordering::SeqCst);
    b.write("list_item", &id, &[("quantity", json!(3))])
        .unwrap();
    let to_b = a.ops_since(&b.version().unwrap()).unwrap();
    let to_a = b.ops_since(&a.version().unwrap()).unwrap();
    a.apply(&to_a).unwrap();
    b.apply(&to_b).unwrap();
    assert_eq!(
        get(&a, "list_item", &id, "quantity"),
        Some(SqlValue::Real(3.0))
    );
    assert_eq!(dump(&a), dump(&b));
}

#[test]
fn an_older_change_arriving_late_does_not_undo_a_deletion() {
    let (mut a, ta) = store_at(1000);
    let (mut b, tb) = store_at(1000);
    let id = a.insert("recipe", &[("title", json!("Soppa"))]).unwrap();
    b.apply(&a.ops_since(&Version::new()).unwrap()).unwrap();
    tb.store(1500, Ordering::SeqCst);
    b.write("recipe", &id, &[("title", json!("Tomatsoppa"))])
        .unwrap(); // offline edit
    ta.store(5000, Ordering::SeqCst);
    a.delete("recipe", &id).unwrap();
    a.apply(&b.ops_since(&a.version().unwrap()).unwrap())
        .unwrap();
    assert_eq!(
        get(&a, "recipe", &id, "deleted"),
        Some(SqlValue::Integer(1))
    );
    assert_eq!(
        get(&a, "recipe", &id, "title"),
        Some(SqlValue::Text("Tomatsoppa".into()))
    );
}

#[test]
fn a_change_made_after_receiving_is_later_than_what_was_received() {
    // b's clock is far behind; its next change must still win over a's
    let (mut a, _) = store_at(10_000);
    let (mut b, _) = store_at(10);
    let id = a.insert("weight", &[("kg", json!(80))]).unwrap();
    b.apply(&a.ops_since(&Version::new()).unwrap()).unwrap();
    b.write("weight", &id, &[("kg", json!(79))]).unwrap();
    a.apply(&b.ops_since(&a.version().unwrap()).unwrap())
        .unwrap();
    assert_eq!(get(&a, "weight", &id, "kg"), Some(SqlValue::Real(79.0)));
}

// ---------------------------------------------------------------- merging in any order

#[derive(Debug, Clone)]
struct Edit {
    device: usize,
    row: usize,
    col: usize,
    val: i64,
    /// How far the device's wall clock moves before the edit (0 = the same millisecond).
    step: u64,
}

const COLS: [&str; 4] = ["name", "quantity", "checked", "deleted"];

fn edit() -> impl Strategy<Value = Edit> {
    (0..3usize, 0..4usize, 0..COLS.len(), 0..5i64, 0..3u64).prop_map(
        |(device, row, col, val, step)| Edit {
            device,
            row,
            col,
            val,
            step,
        },
    )
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// Three devices edit the same rows; every change reaches two fresh stores in
    /// two different orders (some twice). Both end up exactly the same, and the
    /// same as each device once it has everything.
    #[test]
    fn any_order_gives_the_same_database(edits in proptest::collection::vec(edit(), 1..40), seed in any::<u64>()) {
        let rows: Vec<String> = (0..4).map(|i| format!("row-{i}")).collect();
        let mut devices: Vec<(Store, Arc<AtomicU64>)> = (0..3).map(|i| store_at(1000 + i * 7)).collect();
        for (k, e) in edits.iter().enumerate() {
            let (s, t) = &mut devices[e.device];
            t.fetch_add(e.step, Ordering::SeqCst);
            let val = if COLS[e.col] == "name" { json!(format!("v{}", e.val)) } else { json!(e.val) };
            s.write("list_item", &rows[e.row], &[(COLS[e.col], val)]).unwrap();
            // now and then two devices sync halfway through
            if k % 7 == 3 {
                let ops = devices[0].0.ops_since(&Version::new()).unwrap();
                devices[1].0.apply(&ops).unwrap();
            }
        }
        let mut all: Vec<Op> = devices.iter().flat_map(|(s, _)| s.ops_since(&Version::new()).unwrap()).collect();
        // a simple deterministic shuffle from the seed
        let shuffled = |mut v: Vec<Op>, mut x: u64| { for i in (1..v.len()).rev() { x ^= x << 13; x ^= x >> 7; x ^= x << 17; v.swap(i, (x % (i as u64 + 1)) as usize); } v };
        let order1 = shuffled(all.clone(), seed | 1);
        all.extend(all.clone().into_iter().take(5)); // duplicates
        let order2 = shuffled(all, seed.rotate_left(17) | 1);
        let (mut x, _) = store_at(1);
        let (mut y, _) = store_at(1);
        for chunk in order1.chunks(3) { x.apply(chunk).unwrap(); }
        for chunk in order2.chunks(5) { y.apply(chunk).unwrap(); }
        prop_assert_eq!(dump(&x), dump(&y));
        for (s, _) in devices.iter_mut() {
            let missing = x.ops_since(&s.version().unwrap()).unwrap();
            s.apply(&missing).unwrap();
            prop_assert_eq!(dump(s), dump(&x));
        }
    }
}
