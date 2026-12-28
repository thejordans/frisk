//! Frisk's own exercises (`data/exercises.tsv`), so that there is something to begin with.
//! They are not in the database: one that is changed gets a row there with the same id,
//! which then goes before it (`app::training`).

use std::sync::LazyLock;

use super::Count;
use crate::food::format::{Lang, lang, say};

const DATA: &str = include_str!("../../data/exercises.tsv");
/// What their ids begin with.
pub const PREFIX: &str = "x/";

/// (key, Swedish, English), in the order they are shown.
type Names = [(&'static str, &'static str, &'static str)];

/// The parts of the body an exercise trains.
pub const MUSCLES: [(&str, &str, &str); 13] = [
    ("chest", "Bröst", "Chest"),
    ("back", "Rygg", "Back"),
    ("shoulders", "Axlar", "Shoulders"),
    ("biceps", "Biceps", "Biceps"),
    ("triceps", "Triceps", "Triceps"),
    ("forearms", "Underarmar", "Forearms"),
    ("abs", "Mage", "Abs"),
    ("lower_back", "Ländrygg", "Lower back"),
    ("glutes", "Rumpa", "Glutes"),
    ("quads", "Framsida lår", "Quads"),
    ("hamstrings", "Baksida lår", "Hamstrings"),
    ("hips", "Höft", "Hips"),
    ("calves", "Vader", "Calves"),
];

/// The groups Frisk's exercises are in. One's own groups are words of one's own.
pub const GROUPS: [(&str, &str, &str); 6] = [
    ("pull", "Drag", "Pull"),
    ("push", "Press", "Push"),
    ("legs", "Ben", "Legs"),
    ("core", "Bål", "Core"),
    ("mobility", "Rörlighet", "Mobility"),
    ("cardio", "Kondition", "Cardio"),
];

fn named(names: &'static Names, key: &str) -> Option<&'static str> {
    names.iter().find(|n| n.0 == key).map(|n| say(n.1, n.2))
}

pub fn muscle(key: &str) -> Option<&'static str> {
    named(&MUSCLES, key)
}

/// A group's name: Frisk's in the language shown, one's own as it is.
pub fn group(key: &str) -> String {
    named(&GROUPS, key).map_or_else(|| key.to_string(), Into::into)
}

/// What is kept for a group that was written: "Drag" and "Pull" are the same.
pub fn group_key(text: &str) -> String {
    let t = text.trim();
    let k = t.to_lowercase();
    GROUPS
        .iter()
        .find(|g| g.0 == k || g.1.to_lowercase() == k || g.2.to_lowercase() == k)
        .map_or_else(|| t.to_string(), |g| g.0.into())
}

pub struct Known {
    /// "x/pull-up"
    pub id: String,
    sv: &'static str,
    en: &'static str,
    /// What it mostly is counted in, one side at a time or not, and what one mostly aims for: a
    /// first guess at how it is done, for one who hasn't done it.
    pub count: Count,
    pub sides: bool,
    /// As it is kept (`aim::write`).
    pub aim: String,
    pub groups: Vec<&'static str>,
    pub main: Vec<&'static str>,
    pub also: Vec<&'static str>,
    words: &'static str,
    how: [&'static str; 2],
}

impl Known {
    pub fn name(&self) -> &'static str {
        say(self.sv, self.en)
    }

    /// What it can be found by: its names in both languages, and others it goes by.
    pub fn words(&self) -> String {
        format!("{} {} {}", self.sv, self.en, self.words)
    }

    /// How it is done, step by step.
    pub fn how(&self) -> Vec<&'static str> {
        self.how[usize::from(lang() == Lang::En)]
            .split(';')
            .collect()
    }
}

static KNOWN: LazyLock<Vec<Known>> = LazyLock::new(|| {
    DATA.lines()
        .filter(|l| !l.starts_with('#'))
        .skip(1)
        .filter_map(|l| {
            let c: Vec<&'static str> = l.split('\t').collect();
            let [
                key,
                sv,
                en,
                count,
                sides,
                aim,
                groups,
                main,
                also,
                words,
                how_sv,
                how_en,
            ] = c[..]
            else {
                return None;
            };
            let count = Count::of(count)?;
            let list = |s: &'static str| s.split(',').filter(|x| !x.is_empty()).collect();
            Some(Known {
                id: format!("{PREFIX}{key}"),
                sv,
                en,
                count,
                sides: sides == "x",
                aim: super::aim::write(&super::aim::read(aim, count)?),
                groups: list(groups),
                main: list(main),
                also: list(also),
                words,
                how: [how_sv, how_en],
            })
        })
        .collect()
});

pub fn all() -> &'static [Known] {
    &KNOWN
}

pub fn get(id: &str) -> Option<&'static Known> {
    KNOWN.iter().find(|k| k.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_is_read() {
        let lines = DATA.lines().filter(|l| !l.starts_with('#')).count() - 1;
        assert_eq!(all().len(), lines);
        for k in all() {
            assert!(k.main.iter().chain(&k.also).all(|m| muscle(m).is_some()));
            assert!(k.groups.iter().all(|g| GROUPS.iter().any(|x| x.0 == *g)));
            assert!(!k.groups.is_empty() && !k.main.is_empty(), "{}", k.id);
            assert!(!k.aim.is_empty(), "{}", k.id);
            assert!(!k.how().is_empty());
        }
        let p = get("x/pull-up").unwrap();
        assert_eq!((p.name(), &*p.aim, p.sides), ("Pull-up", "4-7", false));
        assert!(p.words().contains("räckhäv"));
        assert_eq!(get("x/jump-rope").unwrap().aim, "60-120");
    }

    #[test]
    fn a_group_is_the_same_in_both_languages() {
        assert_eq!(group_key(" drag "), "pull");
        assert_eq!(group_key("Pull"), "pull");
        assert_eq!(group_key("Över"), "Över");
        assert_eq!(
            (group("pull"), group("Över")),
            ("Drag".into(), "Över".into())
        );
    }
}
