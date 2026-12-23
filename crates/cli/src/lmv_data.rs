//! Livsmedelsverket's food database as the file the app carries (`food::lmv`).

use std::collections::HashMap;
use std::path::Path;

use anyhow::{Context, Result};
use frisk_core::food::lmv;
use frisk_core::food::nutrients::{LmvValue, clean, from_lmv};
use serde_json::Value;

/// `from` holds the API's answers: `foods.json` and `foods-en.json` (every row of
/// `/livsmedel?sprak=1`, and `sprak=2`)
/// and `<nummer>.json` (`/livsmedel/<nummer>/naringsvarden?sprak=1`) for each.
pub fn run(from: &Path, day: &str) -> Result<String> {
    let read = |name: String| -> Result<Value> {
        let text = std::fs::read_to_string(from.join(&name)).with_context(|| name.clone())?;
        serde_json::from_str(&text).context(name)
    };
    let mut english: HashMap<i64, String> = HashMap::new();
    for f in read("foods-en.json".into())?
        .as_array()
        .context("no list")?
    {
        if let (Some(nr), Some(name)) = (f["nummer"].as_i64(), f["namn"].as_str()) {
            english.insert(nr, name.into());
        }
    }
    let mut foods = vec![];
    for f in read("foods.json".into())?.as_array().context("no list")? {
        let nr = f["nummer"].as_i64().context("no nummer")?;
        let name = f["namn"].as_str().context("no namn")?.to_string();
        let values: Vec<LmvValue> = read(format!("{nr}.json"))?
            .as_array()
            .context("no values")?
            .iter()
            // a value that is missing is null
            .filter_map(|v| serde_json::from_value(v.clone()).ok())
            .collect();
        let mut n = from_lmv(&values);
        // cooking oil has 102 g of fat in 100 g (2026): as much as there can be
        for (k, most) in [("fat", 100.0), ("kcal", 900.0)] {
            if let Some(v) = n.get_mut(k) {
                *v = v.min(most);
            }
        }
        foods.push((nr, name, english.remove(&nr).unwrap_or_default(), clean(&n)));
    }
    foods.sort_by_key(|f| f.0);
    Ok(lmv::write(
        &format!("Källa: Livsmedelsverkets livsmedelsdatabas (CC BY 4.0), hämtad {day}"),
        &foods,
    ))
}
