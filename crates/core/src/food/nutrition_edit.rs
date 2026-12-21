//! Changing an ingredient's values in its sheet: what taking values from
//! Livsmedelsverket or Open Food Facts would change, and applying values typed by
//! hand on top of what it has. Ported from Food's `src/lib/nutritionEdit.ts`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::nutrients::{LABEL_KEYS, NUTRIENTS, Nutrient, Nutrition, clean, label_nutrition};

/// The values that can be typed: everything but kJ and sodium, which follow kcal and salt.
pub fn editable() -> impl Iterator<Item = &'static Nutrient> {
    NUTRIENTS
        .iter()
        .filter(|n| n.key != "kj" && n.key != "sodium")
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Change {
    pub key: String,
    pub from: Option<f64>,
    pub to: Option<f64>,
}

/// What taking `next` instead of `now` changes, in the order values are shown.
pub fn diff_values(now: &Nutrition, next: &Nutrition) -> Vec<Change> {
    let same = |a: Option<&f64>, b: Option<&f64>| match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => (a - b).abs() < 1e-9,
        _ => false,
    };
    editable()
        .filter(|n| !same(now.get(n.key), next.get(n.key)))
        .map(|n| Change {
            key: n.key.into(),
            from: now.get(n.key).copied(),
            to: next.get(n.key).copied(),
        })
        .collect()
}

/// `base` with the values typed for the keys in `dirty` (missing in `typed` =
/// taken away). A new kcal drops the old kJ, a new salt the old sodium (both are
/// worked out again). `vol` (% vol, drinks) sets alcohol, and then kcal may be
/// left empty and is worked out. `None` when there would be no energy.
pub fn apply_edits(
    base: &Nutrition,
    typed: &BTreeMap<String, f64>,
    dirty: &[&str],
    vol: Option<f64>,
) -> Option<Nutrition> {
    let mut out = base.clone();
    for k in dirty {
        match typed.get(*k) {
            Some(v) => out.insert((*k).into(), *v),
            None => out.remove(*k),
        };
    }
    if dirty.contains(&"kcal") {
        out.remove("kj");
    }
    if dirty.contains(&"salt") {
        out.remove("sodium");
    }
    if let Some(vol) = vol {
        let label_rows: BTreeMap<String, f64> = LABEL_KEYS
            .iter()
            .filter_map(|k| out.get(*k).map(|v| (k.to_string(), *v)))
            .collect();
        let label = label_nutrition(&label_rows, Some(vol))?;
        if !out.contains_key("kcal") {
            out.remove("kj");
        }
        out.extend(label);
    }
    let n = clean(&out);
    n.contains_key("kcal").then_some(n)
}

/// The keys changed by hand: the ones before and the new ones, in the order values are shown.
pub fn edited_after(before: &[&str], dirty: &[&str]) -> Vec<&'static str> {
    editable()
        .map(|n| n.key)
        .filter(|k| before.contains(k) || dirty.contains(k))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::nutrients::nutrition;
    use super::*;
    use pretty_assertions::assert_eq;

    #[test]
    fn lists_what_changes_leaving_kj_and_sodium_out() {
        let d = diff_values(
            &nutrition([
                ("kcal", 19.0),
                ("kj", 79.0),
                ("fat", 0.1),
                ("fiber", 2.4),
                ("vitc", 2.0),
            ]),
            &nutrition([
                ("kcal", 23.0),
                ("kj", 96.0),
                ("fat", 0.1),
                ("vitc", 3.0),
                ("iron", 0.3),
            ]),
        );
        let c = |k: &str, from: Option<f64>, to: Option<f64>| Change {
            key: k.into(),
            from,
            to,
        };
        assert_eq!(
            d,
            vec![
                c("kcal", Some(19.0), Some(23.0)),
                c("fiber", Some(2.4), None),
                c("vitc", Some(2.0), Some(3.0)),
                c("iron", None, Some(0.3))
            ]
        );
    }

    #[test]
    fn changes_only_what_was_typed_and_works_kj_and_sodium_out_again() {
        let base = nutrition([
            ("kcal", 19.0),
            ("kj", 79.0),
            ("fat", 0.1),
            ("salt", 0.0),
            ("sodium", 0.0),
            ("vitc", 2.0),
        ]);
        let n = apply_edits(
            &base,
            &nutrition([("kcal", 25.0), ("salt", 0.5)]),
            &["kcal", "salt", "vitc"],
            None,
        );
        assert_eq!(
            n,
            Some(nutrition([
                ("kcal", 25.0),
                ("kj", 105.0),
                ("fat", 0.1),
                ("salt", 0.5),
                ("sodium", 200.0)
            ]))
        );
    }

    #[test]
    fn works_a_drinks_energy_out_from_vol() {
        let n = apply_edits(
            &Nutrition::new(),
            &nutrition([("sugars", 22.9)]),
            &["sugars"],
            Some(20.0),
        )
        .unwrap();
        assert!((n["alcohol"] - 15.8).abs() < 0.05);
        assert!(n["kcal"] > 150.0);
    }

    #[test]
    fn needs_energy() {
        assert_eq!(
            apply_edits(
                &nutrition([("kcal", 19.0)]),
                &Nutrition::new(),
                &["kcal"],
                None
            ),
            None
        );
    }

    #[test]
    fn keeps_earlier_changes_and_adds_the_new_in_order() {
        assert_eq!(
            edited_after(&["fat"], &["kcal", "fat"]),
            vec!["kcal", "fat"]
        );
    }
}
