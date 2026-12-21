//! Browsing recipes: filters (categories, ingredients, time, a collection, words)
//! and the sort order, all on the list of recipes already in memory. Filters can
//! be written as a query string ("?tag=Middag&ing=…&time=30&q=pasta&sort=quick"),
//! for links into the app and the catalog. Ported from Food's `src/lib/browse.ts`.

use std::cmp::Ordering;
use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};

use super::nutrients::{Nutrition, is_sortable};
use super::sv;
use crate::Id;

/// A plain order, or by a value per serving ("most:iron", "least:salt").
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Sort {
    #[default]
    Az,
    Rating,
    New,
    Quick,
    Most(String),
    Least(String),
}

impl Sort {
    pub fn parse(s: &str) -> Option<Sort> {
        Some(match s {
            "az" => Sort::Az,
            "rating" => Sort::Rating,
            "new" => Sort::New,
            "quick" => Sort::Quick,
            _ => {
                let (way, key) = s.split_once(':')?;
                if !is_sortable(key) {
                    return None;
                }
                match way {
                    "most" => Sort::Most(key.into()),
                    "least" => Sort::Least(key.into()),
                    _ => return None,
                }
            }
        })
    }

    pub fn as_text(&self) -> String {
        match self {
            Sort::Az => "az".into(),
            Sort::Rating => "rating".into(),
            Sort::New => "new".into(),
            Sort::Quick => "quick".into(),
            Sort::Most(k) => format!("most:{k}"),
            Sort::Least(k) => format!("least:{k}"),
        }
    }

    /// The nutrient a sort is by, and whether most first; `None` for a plain order.
    pub fn nutrient(&self) -> Option<(&str, bool)> {
        match self {
            Sort::Most(k) => Some((k, true)),
            Sort::Least(k) => Some((k, false)),
            _ => None,
        }
    }
}

/// The time choices: at most this many minutes.
pub const TIMES: [u32; 4] = [15, 30, 45, 60];

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Filters {
    /// Categories: a recipe needs all of them.
    pub tags: Vec<String>,
    /// Library ids: a recipe needs each, or something under it (Bönor finds Kidneybönor).
    pub ing: Vec<Id>,
    /// At most this many minutes.
    pub time: Option<u32>,
    /// One collection: "new", "top", "fav" or the id of one of my collections.
    pub c: Option<String>,
    /// Words typed in the search box, all must match.
    pub q: String,
    pub sort: Sort,
}

fn decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < bytes.len() => {
                match u8::from_str_radix(
                    std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("zz"),
                    16,
                ) {
                    Ok(b) => {
                        out.push(b);
                        i += 2;
                    }
                    Err(_) => out.push(b'%'),
                }
            }
            b => out.push(b),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b' ' => out.push('+'),
            b if b.is_ascii_alphanumeric() || b"-_.*".contains(&b) => out.push(b as char),
            b => out += &format!("%{b:02X}"),
        }
    }
    out
}

/// Filters from a query string ("tag=Middag&time=30"); nonsense is ignored.
pub fn read_filters(query: &str) -> Filters {
    let mut f = Filters::default();
    for pair in query
        .trim_start_matches('?')
        .split('&')
        .filter(|p| !p.is_empty())
    {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        let v = decode(v);
        match k {
            "tag" if !v.is_empty() && !f.tags.contains(&v) => f.tags.push(v),
            "ing" if !v.is_empty() && !f.ing.contains(&v) => f.ing.push(v),
            "time" => f.time = v.parse().ok().filter(|t| TIMES.contains(t)),
            "c" => f.c = Some(v).filter(|c| !c.is_empty()),
            "q" => f.q = v.trim().to_string(),
            "sort" => f.sort = Sort::parse(&v).unwrap_or_default(),
            _ => {}
        }
    }
    f
}

/// The query for these filters ("" when none), in a fixed order.
pub fn filter_query(f: &Filters) -> String {
    let mut p: Vec<String> = vec![];
    p.extend(f.tags.iter().map(|t| format!("tag={}", encode(t))));
    p.extend(f.ing.iter().map(|i| format!("ing={}", encode(i))));
    if let Some(t) = f.time {
        p.push(format!("time={t}"));
    }
    if let Some(c) = &f.c {
        p.push(format!("c={}", encode(c)));
    }
    if !f.q.is_empty() {
        p.push(format!("q={}", encode(&f.q)));
    }
    if f.sort != Sort::Az {
        p.push(format!("sort={}", encode(&f.sort.as_text())));
    }
    if p.is_empty() {
        String::new()
    } else {
        format!("?{}", p.join("&"))
    }
}

/// Any filter at all (sorting alone isn't one).
pub fn is_filtered(f: &Filters) -> bool {
    !f.tags.is_empty() || !f.ing.is_empty() || f.time.is_some() || f.c.is_some() || !f.q.is_empty()
}

/// What browsing needs of a recipe card.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct BrowseCard {
    pub id: Id,
    pub slug: String,
    pub title: String,
    pub tags: Vec<String>,
    /// Its ingredients in the library and everything they are under.
    pub ing: Vec<Id>,
    /// "new", "top", "fav" and the ids of my collections it is in.
    pub in_: Vec<String>,
    pub minutes: Option<f64>,
    /// kcal per serving, `None` when not counted.
    pub kcal: Option<f64>,
    /// Values per serving, for sorting by nutrition.
    pub n: Option<Nutrition>,
    pub rating_avg: Option<f64>,
    pub rating_count: u32,
    pub created_at: String,
    /// Lower-case text searched by the words.
    pub search: String,
}

pub fn matches(c: &BrowseCard, f: &Filters) -> bool {
    if !f.tags.iter().all(|t| c.tags.contains(t)) || !f.ing.iter().all(|i| c.ing.contains(i)) {
        return false;
    }
    if let Some(t) = f.time
        && c.minutes.is_none_or(|m| m > t as f64)
    {
        return false;
    }
    if f.c.as_ref().is_some_and(|x| !c.in_.contains(x)) {
        return false;
    }
    f.q.to_lowercase()
        .split_whitespace()
        .all(|w| c.search.contains(w))
}

pub fn sort_cards(cards: &[BrowseCard], sort: &Sort) -> Vec<BrowseCard> {
    let az = |a: &BrowseCard, b: &BrowseCard| sv::cmp(&a.title, &b.title);
    let mut out = cards.to_vec();
    if let Some((key, most)) = sort.nutrient() {
        // recipes not counted (or without the value) last
        let v = |c: &BrowseCard| c.n.as_ref().and_then(|n| n.get(key)).copied();
        out.sort_by(|a, b| match (v(a), v(b)) {
            (Some(x), Some(y)) => (if most {
                y.total_cmp(&x)
            } else {
                x.total_cmp(&y)
            })
            .then_with(|| az(a, b)),
            (x, y) => x.is_none().cmp(&y.is_none()).then_with(|| az(a, b)),
        });
        return out;
    }
    type Cmp = Box<dyn Fn(&BrowseCard, &BrowseCard) -> Ordering>;
    let cmp: Cmp = match sort {
        Sort::Rating => Box::new(move |a, b| {
            b.rating_avg
                .unwrap_or(-1.0)
                .total_cmp(&a.rating_avg.unwrap_or(-1.0))
                .then(b.rating_count.cmp(&a.rating_count))
                .then_with(|| az(a, b))
        }),
        Sort::New => Box::new(move |a, b| b.created_at.cmp(&a.created_at).then_with(|| az(a, b))),
        Sort::Quick => Box::new(move |a, b| {
            a.minutes
                .unwrap_or(f64::INFINITY)
                .total_cmp(&b.minutes.unwrap_or(f64::INFINITY))
                .then_with(|| az(a, b))
        }),
        _ => Box::new(az),
    };
    out.sort_by(|a, b| cmp(a, b));
    out
}

/// How many recipes each choice would show, added to the filters there are now
/// (facet counts). `base` is `f` with the filter being chosen taken out; `key`
/// reads a card's values for the kind of choice.
pub fn counts(
    cards: &[BrowseCard],
    base: &Filters,
    key: impl Fn(&BrowseCard) -> Vec<String>,
) -> BTreeMap<String, usize> {
    let mut out = BTreeMap::new();
    for c in cards.iter().filter(|c| matches(c, base)) {
        for k in key(c).into_iter().collect::<HashSet<_>>() {
            *out.entry(k).or_insert(0) += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::nutrients::nutrition;
    use super::*;
    use pretty_assertions::assert_eq;

    fn card(slug: &str) -> BrowseCard {
        BrowseCard {
            id: slug.into(),
            slug: slug.into(),
            title: slug.into(),
            created_at: "2026-01-01".into(),
            search: slug.into(),
            ..Default::default()
        }
    }
    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }
    fn cards() -> Vec<BrowseCard> {
        vec![
            BrowseCard {
                tags: s(&["Middag"]),
                ing: s(&["1", "2"]),
                minutes: Some(45.0),
                rating_avg: Some(4.0),
                rating_count: 2,
                created_at: "2026-03-01".into(),
                search: "chili bönor".into(),
                ..card("chili")
            },
            BrowseCard {
                tags: s(&["Middag", "Snabbt"]),
                ing: s(&["5"]),
                minutes: Some(20.0),
                rating_avg: Some(5.0),
                rating_count: 1,
                in_: s(&["new", "7"]),
                search: "tacos".into(),
                ..card("tacos")
            },
            BrowseCard {
                tags: s(&["Bakning"]),
                minutes: Some(90.0),
                created_at: "2026-05-01".into(),
                search: "bullar".into(),
                ..card("bullar")
            },
        ]
    }
    fn slugs(v: &[BrowseCard]) -> Vec<&str> {
        v.iter().map(|c| c.slug.as_str()).collect()
    }

    #[test]
    fn reads_and_writes_filters() {
        let f = read_filters("tag=Middag&tag=Snabbt&ing=2&time=30&c=7&q=%20tacos%20&sort=quick");
        assert_eq!(
            f,
            Filters {
                tags: s(&["Middag", "Snabbt"]),
                ing: s(&["2"]),
                time: Some(30),
                c: Some("7".into()),
                q: "tacos".into(),
                sort: Sort::Quick
            }
        );
        assert_eq!(
            filter_query(&f),
            "?tag=Middag&tag=Snabbt&ing=2&time=30&c=7&q=tacos&sort=quick"
        );
        assert_eq!(filter_query(&Filters::default()), "");
        assert_eq!(
            read_filters(&filter_query(&Filters {
                q: "köttbullar & mos".into(),
                ..Default::default()
            }))
            .q,
            "köttbullar & mos"
        );
    }

    #[test]
    fn ignores_nonsense() {
        let f = read_filters("time=17&sort=x");
        assert_eq!((f.time, f.sort), (None, Sort::Az));
        assert!(!is_filtered(&Filters {
            sort: Sort::New,
            ..Default::default()
        }));
        assert_eq!(Sort::parse("most:iron"), Some(Sort::Most("iron".into())));
        assert_eq!(Sort::parse("most:nonsense"), None);
        assert_eq!(Sort::Az.nutrient(), None);
    }

    #[test]
    fn every_filter_must_hold() {
        let pick = |f: Filters| {
            cards()
                .into_iter()
                .filter(|c| matches(c, &f))
                .map(|c| c.slug)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            pick(Filters {
                tags: s(&["Middag"]),
                ..Default::default()
            }),
            vec!["chili", "tacos"]
        );
        assert_eq!(
            pick(Filters {
                tags: s(&["Middag", "Snabbt"]),
                ..Default::default()
            }),
            vec!["tacos"]
        );
        assert_eq!(
            pick(Filters {
                ing: s(&["1"]),
                ..Default::default()
            }),
            vec!["chili"]
        );
        assert_eq!(
            pick(Filters {
                time: Some(45),
                ..Default::default()
            }),
            vec!["chili", "tacos"]
        );
        assert_eq!(
            pick(Filters {
                c: Some("7".into()),
                ..Default::default()
            }),
            vec!["tacos"]
        );
        assert_eq!(
            pick(Filters {
                q: "BÖNOR chili".into(),
                ..Default::default()
            }),
            vec!["chili"]
        );
    }

    #[test]
    fn sorts() {
        assert_eq!(
            slugs(&sort_cards(&cards(), &Sort::Rating)),
            vec!["tacos", "chili", "bullar"]
        );
        assert_eq!(
            slugs(&sort_cards(&cards(), &Sort::New)),
            vec!["bullar", "chili", "tacos"]
        );
        assert_eq!(
            slugs(&sort_cards(&cards(), &Sort::Quick)),
            vec!["tacos", "chili", "bullar"]
        );
        assert_eq!(
            slugs(&sort_cards(&cards(), &Sort::Az)),
            vec!["bullar", "chili", "tacos"]
        );
    }

    #[test]
    fn sorts_by_a_value_per_serving_uncounted_last() {
        let c = |t: &str, iron: Option<f64>| BrowseCard {
            n: iron.map(|i| nutrition([("iron", i)])),
            ..card(t)
        };
        let v = vec![
            c("A", Some(2.0)),
            c("B", None),
            c("C", Some(5.0)),
            c("D", Some(1.0)),
        ];
        assert_eq!(
            slugs(&sort_cards(&v, &Sort::Most("iron".into()))),
            vec!["C", "A", "D", "B"]
        );
        assert_eq!(
            slugs(&sort_cards(&v, &Sort::Least("iron".into()))),
            vec!["D", "A", "C", "B"]
        );
    }

    #[test]
    fn counts_what_each_choice_would_show() {
        let f = Filters {
            tags: s(&["Middag"]),
            ..Default::default()
        };
        assert_eq!(
            counts(&cards(), &f, |c| c.tags.clone()),
            BTreeMap::from([("Middag".into(), 2), ("Snabbt".into(), 1)])
        );
        let base = Filters { time: None, ..f };
        assert_eq!(
            counts(&cards(), &base, |c| {
                if c.minutes.is_some_and(|m| m <= 30.0) {
                    vec!["30".into()]
                } else {
                    vec![]
                }
            }),
            BTreeMap::from([("30".into(), 1)])
        );
    }
}
