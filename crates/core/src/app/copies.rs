//! Copies made by themselves, one a day, in a folder: `Frisk 2026-12-22.frisk` (the
//! database, as `backup` writes it but without photos) and every photo once in
//! `Foton/`. A photo weighs more than a year of logging, so a copy a day costs little.
//!
//! Going back to a copy is not merging it: what is here is newer and would win. It is
//! written as new changes that make everything as it was, so it can be undone the same
//! way and syncs like anything else.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use super::App;
use super::view::{CopiesView, CopyView};
use crate::food::week::{add_days, days_between, is_day};
use crate::store::{Error, Result, Store};

const PHOTOS: &str = "Foton";
/// Made just before going back to a copy.
const BEFORE: &str = "Frisk innan återställning.frisk";
/// How many days, and after that months, there is a copy from.
const DAYS: usize = 7;
const MONTHS: usize = 12;
/// Days without a copy of one's own elsewhere before the app says so: from the start,
/// and since the last one.
const REMIND_FIRST: i64 = 14;
const REMIND_AGAIN: i64 = 30;
const SNOOZE: i64 = 14;

fn file_of(day: &str) -> String {
    format!("Frisk {day}.frisk")
}

fn day_of(file: &str) -> Option<&str> {
    file.strip_prefix("Frisk ")?
        .strip_suffix(".frisk")
        .filter(|d| is_day(d))
}

/// The days to keep of `days`: the last ones, and the last of each month.
fn kept(days: &BTreeSet<String>) -> BTreeSet<String> {
    let mut months = BTreeSet::new();
    days.iter()
        .rev()
        .enumerate()
        .filter(|(i, d)| {
            let first = months.len() < MONTHS && months.insert(d[..7].to_string());
            *i < DAYS || first
        })
        .map(|(_, d)| d.clone())
        .collect()
}

impl App {
    /// The language chosen on this device ("sv", "en"); None: the device's own.
    pub fn language(&self) -> Result<Option<String>> {
        self.store.note("language")
    }

    /// What is chosen on this device only: "theme" (light, dark), "menu" (folded),
    /// "random" (smart), "aisles" (the shopping list's folded sections), "chart_…" (how a chart is
    /// shown), "training_sound" (off), "clock" (the clock used last),
    /// "training_reminder" (after how many days without training).
    pub fn choice(&self, key: &str) -> Result<Option<String>> {
        self.store.note(&choice_key(key)?)
    }

    pub fn set_choice(&mut self, key: &str, value: Option<&str>) -> Result<()> {
        self.store.set_note(&choice_key(key)?, value)
    }

    pub fn set_language(&mut self, lang: Option<&str>) -> Result<()> {
        self.store.set_note("language", lang)
    }

    fn copy_days(&self, dir: &Path) -> BTreeSet<String> {
        std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .filter_map(|f| day_of(f.ok()?.file_name().to_str()?).map(Into::into))
            .collect()
    }

    fn version_text(&self) -> Result<String> {
        Ok(serde_json::to_string(&self.store.version()?).unwrap_or_default())
    }

    /// Today's copy in `dir`, if there is none and something has changed since the last.
    /// True when one was made.
    pub fn auto_copy(&mut self, dir: &Path, today: &str) -> Result<bool> {
        if !is_day(today) {
            return Err(Error::Bad("day".into()));
        }
        // nothing in it yet: no copy, and those in the folder from before are left alone
        if self.store.version()?.is_empty() {
            return Ok(false);
        }
        if self.store.note("first_day")?.is_none() {
            self.store.set_note("first_day", Some(today))?;
        }
        let days = self.copy_days(dir);
        let version = self.version_text()?;
        let unchanged = self.store.note("copied_version")?.as_ref() == Some(&version);
        if days.contains(today) || (unchanged && !days.is_empty()) {
            return Ok(false);
        }
        self.write_copy(dir, &file_of(today))?;
        self.store.set_note("copied_version", Some(&version))?;
        let days = self.copy_days(dir);
        for old in days.difference(&kept(&days)) {
            let _ = std::fs::remove_file(dir.join(file_of(old)));
        }
        Ok(true)
    }

    /// Whole or not at all: written beside, then put in place.
    fn write_copy(&self, dir: &Path, file: &str) -> Result<()> {
        let photos = dir.join(PHOTOS);
        std::fs::create_dir_all(&photos)?;
        let place = |from: &Path, to: PathBuf| -> Result<()> {
            let part = to.with_extension("tmp");
            std::fs::copy(from, &part)?;
            Ok(std::fs::rename(part, to)?)
        };
        for b in self.used_photos()? {
            let to = photos.join(format!("{b}.jpg"));
            if !to.exists()
                && let Some(from) = self.photo(Some(b))
            {
                place(Path::new(&from), to)?;
            }
        }
        let part = dir.join(format!("{file}.tmp"));
        self.write_database(&part)?;
        Ok(std::fs::rename(part, dir.join(file))?)
    }

    /// The copies in `dir`, the newest first, and whether to remind of keeping one
    /// elsewhere. `chosen`: the folder is one the person picked, so it is where they want it.
    pub fn copies(&self, dir: &Path, today: &str, chosen: bool) -> Result<CopiesView> {
        let mut list: Vec<CopyView> = self
            .copy_days(dir)
            .into_iter()
            .rev()
            .map(|d| CopyView {
                file: file_of(&d),
                day: Some(d),
            })
            .collect();
        if dir.join(BEFORE).exists() {
            list.push(CopyView {
                file: BEFORE.into(),
                day: None,
            });
        }
        let since = |key: &str| -> Result<Option<i64>> {
            Ok(self
                .store
                .note(key)?
                .filter(|d| is_day(d))
                .map(|d| days_between(&d, today)))
        };
        let waited = match since("exported_day")? {
            Some(n) => n >= REMIND_AGAIN,
            None => since("first_day")?.is_some_and(|n| n >= REMIND_FIRST),
        };
        let snoozed = self
            .store
            .note("remind_after")?
            .is_some_and(|d| d.as_str() > today);
        Ok(CopiesView {
            copies: list,
            exported: self.store.note("exported_day")?,
            remind: !chosen && waited && !snoozed,
        })
    }

    /// A copy was saved or sent somewhere by hand.
    pub fn exported(&mut self, today: &str) -> Result<()> {
        self.store.set_note("exported_day", Some(today))
    }

    /// Doesn't remind for a while.
    pub fn remind_later(&mut self, today: &str) -> Result<()> {
        self.store
            .set_note("remind_after", Some(&add_days(today, SNOOZE)))
    }

    /// The folder picked for the copies on this device, if any.
    pub fn copy_folder(&self) -> Result<Option<String>> {
        self.store.note("copy_folder")
    }

    pub fn set_copy_folder(&mut self, dir: Option<&str>) -> Result<()> {
        self.store.set_note("copy_folder", dir)
    }

    /// Makes everything as it was in a copy. How it is now is kept as a copy first.
    pub fn go_back(&mut self, dir: &Path, file: &str) -> Result<()> {
        if file != BEFORE && day_of(file).is_none() {
            return Err(Error::Bad("no such copy".into()));
        }
        let old = self.open_database(&dir.join(file))?;
        self.write_copy(dir, BEFORE)?;
        self.store.become_like(&old.store)?;
        self.kitchen_changed();
        self.photos_beside(&dir.join(file))?;
        Ok(())
    }

    /// Fetches the photos missing here from beside a copy; returns how many.
    pub(super) fn photos_beside(&self, copy: &Path) -> Result<i64> {
        let Some(dir) = copy.parent() else {
            return Ok(0);
        };
        let mut n = 0;
        for b in self.used_photos()? {
            let from = dir.join(PHOTOS).join(format!("{b}.jpg"));
            let to = self.blobs.join(&b);
            if to.exists() || !from.exists() {
                continue;
            }
            let bytes = std::fs::read(from)?;
            // a photo's name is its hash: anything else is not a photo of ours
            if blake3::hash(&bytes).to_hex().as_str() == b {
                std::fs::write(to, bytes)?;
                n += 1;
            }
        }
        Ok(n)
    }
}

/// A database taken out of a file; removed when it is no longer used.
pub(super) struct Taken {
    pub store: Store,
    pub path: PathBuf,
}

impl Drop for Taken {
    fn drop(&mut self) {
        for ext in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{ext}", self.path.display()));
        }
    }
}

fn choice_key(key: &str) -> Result<String> {
    const KNOWN: [&str; 7] = [
        "theme",
        "menu",
        "random",
        "aisles",
        "training_sound",
        "clock",
        "training_reminder",
    ];
    if !KNOWN.contains(&key) && !key.starts_with("chart_") {
        return Err(Error::Bad("choice".into()));
    }
    Ok(format!("choice_{key}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_a_week_of_days_and_a_year_of_months() {
        let days: BTreeSet<String> = (0..800).map(|i| add_days("2024-10-14", i)).collect();
        let k = kept(&days);
        assert_eq!(days.last().unwrap(), "2026-12-22");
        assert_eq!(k.len(), DAYS + MONTHS - 1);
        let v: Vec<&str> = k.iter().rev().map(String::as_str).collect();
        assert_eq!(v[..2], ["2026-12-22", "2026-12-21"]);
        assert_eq!(v[7..9], ["2026-11-30", "2026-10-31"]);
        assert_eq!(v.last(), Some(&"2026-01-31"));
        assert_eq!(kept(&k), k);
    }

    #[test]
    fn knows_its_own_files() {
        assert_eq!(day_of(&file_of("2026-12-22")), Some("2026-12-22"));
        for f in [
            "Frisk 2026-13-22.frisk",
            "Frisk.frisk",
            BEFORE,
            "a.jpg",
            "Frisk 2026-12-22.frisk.tmp",
        ] {
            assert_eq!(day_of(f), None, "{f}");
        }
    }
}
