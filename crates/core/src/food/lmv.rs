//! Livsmedelsverket's food database, all of it, in the app: finding a food and its
//! values works offline. `data/lmv.tsv` is made by `frisk lmv-data` (README, "The
//! frisk tool") from their open API: Livsmedelsverkets livsmedelsdatabas, CC BY 4.0.

use std::collections::HashMap;
use std::sync::LazyLock;

use super::format::{Lang, lang, say};
use super::nutrients::{NUTRIENTS, Nutrition};

/// Lines starting with # say what it is; then the columns; then a food per line,
/// with nothing where there is no value.
const DATA: &str = include_str!("../../data/lmv.tsv");

pub struct Food {
    pub nr: i64,
    pub name: &'static str,
    pub english: &'static str,
    /// The words of its names, lower case: Swedish, English.
    words: [Vec<String>; 2],
    values: Vec<(&'static str, f64)>,
}

impl Food {
    /// Its name in the language shown.
    pub fn shown(&self) -> &'static str {
        match self.english {
            "" => self.name,
            en => say(self.name, en),
        }
    }

    /// Per 100 g.
    pub fn nutrition(&self) -> Nutrition {
        self.values
            .iter()
            .map(|(k, v)| (k.to_string(), *v))
            .collect()
    }

    pub fn kcal(&self) -> Option<f64> {
        self.values.iter().find(|(k, _)| *k == "kcal").map(|x| x.1)
    }
}

fn words(s: &str) -> Vec<String> {
    s.to_lowercase()
        .split(|c: char| !c.is_alphanumeric() && c != '%')
        .filter(|w| !w.is_empty())
        .map(Into::into)
        .collect()
}

static FOODS: LazyLock<Vec<Food>> = LazyLock::new(|| read(DATA));

fn read(data: &'static str) -> Vec<Food> {
    let mut lines = data.lines().filter(|l| !l.starts_with('#'));
    let keys: Vec<&'static str> = lines.next().unwrap_or("").split('\t').skip(3).collect();
    lines
        .filter_map(|l| {
            let mut cells = l.split('\t');
            let nr = cells.next()?.parse().ok()?;
            let name = cells.next()?;
            let english = cells.next()?;
            Some(Food {
                nr,
                name,
                english,
                words: [words(name), words(english)],
                values: keys
                    .iter()
                    .zip(cells)
                    .filter_map(|(k, v)| Some((*k, v.parse().ok()?)))
                    .collect(),
            })
        })
        .collect()
}

pub fn food(nr: i64) -> Option<&'static Food> {
    FOODS.iter().find(|f| f.nr == nr)
}

/// Foods where every word typed starts a word of the name, in either language. Those whose name starts with
/// the first word come before the others ("Mjölk fett 3%", then "Mjölkchoklad", then
/// "Brunsås m. mjölk"), shorter names first.
pub fn search(q: &str, limit: usize) -> Vec<&'static Food> {
    let q = words(q);
    if q.is_empty() {
        return vec![];
    }
    let i = usize::from(lang() == Lang::En);
    let mut hits: Vec<(usize, &Food)> = FOODS
        .iter()
        .filter(|f| {
            f.words.iter().any(|words| {
                q.iter()
                    .all(|x| words.iter().any(|w| w.starts_with(x.as_str())))
            })
        })
        .map(|f| {
            let first = match f.words[i].first() {
                Some(w) if *w == q[0] => 0,
                Some(w) if w.starts_with(&q[0]) => 50,
                _ => 100,
            };
            (f.shown().chars().count() + first, f)
        })
        .collect();
    hits.sort_by_key(|(score, f)| (*score, f.nr));
    hits.into_iter().take(limit).map(|(_, f)| f).collect()
}

/// `data/lmv.tsv` from foods and their values.
pub fn write(about: &str, foods: &[(i64, String, String, Nutrition)]) -> String {
    let used: HashMap<&str, usize> = foods
        .iter()
        .flat_map(|(_, _, _, n)| n.keys().map(String::as_str))
        .fold(HashMap::new(), |mut m, k| {
            *m.entry(k).or_default() += 1;
            m
        });
    let keys: Vec<&str> = NUTRIENTS
        .iter()
        .map(|n| n.key)
        .filter(|k| used.contains_key(k))
        .collect();
    let mut out = format!("# {about}\nnr\tnamn\tenglish\t{}\n", keys.join("\t"));
    let tidy = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    for (nr, name, english, n) in foods {
        out += &format!("{nr}\t{}\t{}", tidy(name), tidy(english));
        for k in &keys {
            out.push('\t');
            if let Some(v) = n.get(*k) {
                out += &v.to_string();
            }
        }
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::nutrients::{clean, nutrition};
    use super::*;

    #[test]
    fn every_food_has_sound_values() {
        assert!(FOODS.len() > 2500, "{}", FOODS.len());
        for f in FOODS.iter() {
            assert!(f.kcal().is_some(), "{}", f.name);
            let n = f.nutrition();
            assert_eq!(clean(&n), n, "{}", f.name);
        }
    }

    #[test]
    fn finds_by_the_start_of_words_shorter_first() {
        let names = |q: &str| search(q, 5).iter().map(|f| f.name).collect::<Vec<_>>();
        assert!(names("aubergine")[0].starts_with("Aubergine"));
        assert!(!names("GUL lök").is_empty());
        assert!(names("mjölk")[0].starts_with("Mjölk "));
        assert!(names("  ").is_empty() && names("zzzz").is_empty());
        crate::food::format::set_lang(Lang::En);
        assert!(search("milk", 1)[0].shown().starts_with("Milk"));
        assert!(!search("mjölk", 5).is_empty());
        crate::food::format::set_lang(Lang::Sv);
        let nr = search("aubergine", 1)[0].nr;
        assert_eq!(food(nr).unwrap().nr, nr);
    }

    #[test]
    fn what_is_written_is_read_again() {
        let foods = vec![
            (
                7,
                "Ett\tnamn ".to_string(),
                "A name".to_string(),
                nutrition([("kcal", 12.5)]),
            ),
            (
                8,
                "Två".to_string(),
                String::new(),
                nutrition([("kcal", 0.0), ("salt", 0.1)]),
            ),
        ];
        let read = read(write("om", &foods).leak());
        assert_eq!((read[0].nr, read[0].name), (7, "Ett namn"));
        assert_eq!(read[0].nutrition(), foods[0].3);
        assert_eq!(read[1].nutrition(), foods[1].3);
    }
}
