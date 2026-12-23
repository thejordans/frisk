//! How good a food is, judged by what is in it (never by which group it sits in):
//! nutrient density, treats, what a serving is rich in or has a lot of, and a
//! day's vitamins and minerals. Reference intakes are the Nordic Nutrition
//! Recommendations 2023, which Livsmedelsverket has adopted; the limits are theirs
//! too (free sugar and saturated fat under 10 % of energy, salt 6 g). Ported from
//! Food's `src/lib/quality.ts` (Food's ARCHITECTURE, "Judging food", "Kostråd").

use serde::{Deserialize, Serialize};

use super::goals::Sex;
use super::nutrients::{Nutrition, val};

/// What to get more of: nutrient -> daily reference intake (NNR 2023, the average
/// of women and men 25–50), and wholegrain (Livsmedelsverket: about 90 g a day).
pub const ENCOURAGE: &[(&str, f64)] = &[
    ("protein", 50.0),
    ("fiber", 30.0),
    ("wholegrain", 90.0),
    ("vita", 750.0),
    ("vitc", 100.0),
    ("vite", 10.5),
    ("calcium", 950.0),
    ("iron", 12.0),
    ("magnesium", 325.0),
    ("potassium", 3500.0),
];

/// What to keep down: nutrient -> daily limit at 2 000 kcal (NNR 2023).
pub const LIMIT: &[(&str, f64)] = &[("satfat", 22.0), ("freesugar", 50.0), ("salt", 6.0)];

/// How the nutrients are named in running text ("Rik på C-vitamin, kalium").
pub fn short_name(key: &str) -> &str {
    if super::format::lang() == super::format::Lang::En {
        return match key {
            "vita" => "vitamin A",
            "vitc" => "vitamin C",
            "vite" => "vitamin E",
            "vitd" => "vitamin D",
            "vitb12" => "vitamin B12",
            "fiber" => "fibre",
            "satfat" => "saturated fat",
            "addedsugar" => "added sugar",
            "freesugar" | "sugars" => "sugar",
            "carbs" => "carbohydrate",
            "ala" => "omega-3",
            k => k, // protein, folate, iron, wholegrain, salt, kcal …
        };
    }
    match key {
        "vita" => "A-vitamin",
        "vitc" => "C-vitamin",
        "vite" => "E-vitamin",
        "vitd" => "D-vitamin",
        "folate" => "folat",
        "vitb12" => "B12-vitamin",
        "calcium" => "kalcium",
        "iron" => "järn",
        "potassium" => "kalium",
        "zinc" => "zink",
        "satfat" => "mättat fett",
        "addedsugar" => "tillsatt socker",
        "freesugar" | "sugars" => "socker",
        "wholegrain" => "fullkorn",
        "fat" => "fett",
        "carbs" => "kolhydrater",
        "ala" => "omega-3",
        "iodine" => "jod",
        "selenium" => "selen",
        k => k, // protein, fiber, magnesium, salt, kcal
    }
}

/// Whose reference intakes (NNR 2023 differs by sex, and for iron by age).
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Person {
    pub sex: Option<Sex>,
    pub age: Option<f64>,
}

/// The vitamins and minerals a day is checked for ("Näring" in Balans): the NNR
/// 2023 recommended or adequate intake for adults by sex; the average of the two
/// when not known. Iron: 15 mg for women up to 50, 8 after; vitamin D 20 µg over 70.
pub fn micro_refs(p: Person) -> Vec<(&'static str, f64)> {
    let iron_w = if p.age.unwrap_or(30.0) > 50.0 {
        8.0
    } else {
        15.0
    };
    let w = [
        ("vita", 700.0),
        ("vitd", 10.0),
        ("vite", 10.0),
        ("vitc", 95.0),
        ("folate", 330.0),
        ("vitb12", 4.0),
        ("calcium", 950.0),
        ("iron", iron_w),
        ("magnesium", 300.0),
        ("potassium", 3500.0),
        ("zinc", 9.7),
    ];
    let m = [
        ("vita", 800.0),
        ("vitd", 10.0),
        ("vite", 11.0),
        ("vitc", 110.0),
        ("folate", 330.0),
        ("vitb12", 4.0),
        ("calcium", 950.0),
        ("iron", 9.0),
        ("magnesium", 350.0),
        ("potassium", 3500.0),
        ("zinc", 12.7),
    ];
    let mut out: Vec<(&str, f64)> = match p.sex {
        Some(Sex::Female) => w.to_vec(),
        Some(Sex::Male) => m.to_vec(),
        None => w
            .iter()
            .zip(&m)
            .map(|((k, a), (_, b))| (*k, (a + b) / 2.0))
            .collect(),
    };
    if p.age.unwrap_or(0.0) > 70.0 {
        out.iter_mut().find(|(k, _)| *k == "vitd").unwrap().1 = 20.0;
    }
    out
}

/// The average adult's reference intakes (for "Rik på …" on a food).
pub fn micros() -> Vec<(&'static str, f64)> {
    micro_refs(Person::default())
}

fn micro(key: &str) -> f64 {
    micros()
        .into_iter()
        .find(|(k, _)| *k == key)
        .map_or(0.0, |(_, v)| v)
}

/// Free sugar (NNR, WHO): added sugar, plus the sugar in honey, syrup and juice.
/// Livsmedelsverket's values only say "added", so a food whose energy is mostly
/// sugar with hardly any fibre or protein counts all its sugar; whole fruit
/// (fibre) and milk (protein) don't.
pub fn free_sugar(n: &Nutrition) -> f64 {
    if let Some(f) = n.get("freesugar") {
        return *f; // a sum of foods (scaled() adds it)
    }
    let kcal = val(n, "kcal");
    let added = val(n, "addedsugar");
    let sugars = val(n, "sugars");
    if kcal > 0.0
        && val(n, "fiber") * 100.0 / kcal < 1.0
        && sugars * 4.0 / kcal >= 0.6
        && val(n, "protein") * 4.0 / kcal < 0.1
    {
        return added.max(sugars);
    }
    added
}

fn limited(n: &Nutrition, key: &str) -> f64 {
    if key == "freesugar" {
        free_sugar(n)
    } else {
        val(n, key)
    }
}

/// Nutrient density (after NRF 9.3): per 100 kcal, the % of the reference intake of
/// 10 good nutrients (each at most 100) minus the % of the daily limit of saturated
/// fat, free sugar and salt. Vegetables score in the hundreds, sugar below 0.
/// `None` with too little energy to judge (spices, water).
pub fn density(n: &Nutrition) -> Option<f64> {
    let kcal = val(n, "kcal");
    if kcal < 15.0 {
        return None;
    }
    let per = 100.0 / kcal;
    let good: f64 = ENCOURAGE
        .iter()
        .map(|(k, ri)| (val(n, k) * per / ri * 100.0).min(100.0))
        .sum();
    let bad: f64 = LIMIT
        .iter()
        .map(|(k, lim)| limited(n, k) * per / lim * 100.0)
        .sum();
    Some((good - bad).round())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Grade {
    Rich,
    Good,
    Fair,
    Poor,
}

/// Density in words: rich ≥ 90, good ≥ 40, fair ≥ 0, poor below.
pub fn grade_of(d: Option<f64>) -> Option<Grade> {
    d.map(|d| match d {
        d if d >= 90.0 => Grade::Rich,
        d if d >= 40.0 => Grade::Good,
        d if d >= 0.0 => Grade::Fair,
        _ => Grade::Poor,
    })
}

/// A treat ("Unna dig"; Livsmedelsverket's "sällanmat"): at least a sixth of its
/// energy from free sugar, or a tenth with a fifth from saturated fat (pastries).
/// Needs some energy (a pinch of sugar in a stew isn't a treat).
pub fn is_treat(n: &Nutrition) -> bool {
    let kcal = val(n, "kcal");
    if kcal < 40.0 {
        return false;
    }
    let sugar = free_sugar(n) * 4.0 / kcal;
    sugar >= 0.17 || (sugar >= 0.1 && val(n, "satfat") * 9.0 / kcal >= 0.2)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Share {
    pub key: String,
    pub share: f64,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Highlights {
    /// Good nutrients a serving gives at least a fifth of the day's need of, most first.
    pub rich: Vec<Share>,
    /// Limits a serving uses at least 30 % of.
    pub much: Vec<Share>,
}

/// What a serving (or an amount eaten) is rich in, and what it has a lot of.
pub fn highlights(n: &Nutrition, max: usize) -> Highlights {
    let extra = [
        ("vitd", micro("vitd")),
        ("folate", micro("folate")),
        ("vitb12", micro("vitb12")),
        ("zinc", micro("zinc")),
    ];
    let mut rich: Vec<Share> = ENCOURAGE
        .iter()
        .copied()
        .chain(extra)
        .map(|(k, ri)| Share {
            key: k.into(),
            share: val(n, k) / ri,
        })
        .filter(|x| x.share >= 0.2)
        .collect();
    rich.sort_by(|a, b| b.share.total_cmp(&a.share));
    rich.truncate(max);
    let mut much: Vec<Share> = LIMIT
        .iter()
        .map(|(k, lim)| Share {
            key: (*k).into(),
            share: limited(n, k) / lim,
        })
        .filter(|x| x.share >= 0.3)
        .collect();
    much.sort_by(|a, b| b.share.total_cmp(&a.share));
    Highlights { rich, much }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Coverage {
    pub average: f64,
    /// Lowest first.
    pub each: Vec<Share>,
}

/// A day's vitamins and minerals: each one's share of the reference intake (at most
/// 1), and their average. Values not known simply add nothing.
pub fn micro_coverage(day: &Nutrition, refs: &[(&str, f64)]) -> Coverage {
    let mut each: Vec<Share> = refs
        .iter()
        .map(|(k, ri)| Share {
            key: (*k).into(),
            share: (val(day, k) / ri).min(1.0),
        })
        .collect();
    let average = each.iter().map(|x| x.share).sum::<f64>() / each.len() as f64;
    each.sort_by(|a, b| a.share.total_cmp(&b.share));
    Coverage { average, each }
}

#[cfg(test)]
mod tests {
    use super::super::nutrients::nutrition;
    use super::*;

    fn spinach() -> Nutrition {
        nutrition([
            ("kcal", 23.0),
            ("protein", 2.9),
            ("fiber", 2.2),
            ("vita", 469.0),
            ("vitc", 28.0),
            ("vite", 2.0),
            ("calcium", 99.0),
            ("iron", 2.7),
            ("magnesium", 79.0),
            ("potassium", 558.0),
            ("satfat", 0.0),
            ("addedsugar", 0.0),
            ("salt", 0.2),
        ])
    }
    fn sugar() -> Nutrition {
        nutrition([("kcal", 405.0), ("addedsugar", 100.0), ("sugars", 100.0)])
    }

    #[test]
    fn scores_vegetables_high_and_sugar_below_0() {
        assert!(density(&spinach()).unwrap() > 300.0);
        assert!(density(&sugar()).unwrap() < 0.0);
        assert_eq!(grade_of(density(&spinach())), Some(Grade::Rich));
        assert_eq!(grade_of(density(&sugar())), Some(Grade::Poor));
        assert_eq!(density(&nutrition([("kcal", 5.0), ("salt", 3.0)])), None);
    }

    #[test]
    fn treats() {
        assert!(is_treat(&sugar()));
        assert!(is_treat(&nutrition([
            ("kcal", 556.0),
            ("satfat", 30.0),
            ("addedsugar", 45.0)
        ])));
        assert!(!is_treat(&nutrition([("kcal", 30.0), ("addedsugar", 5.0)])));
        assert!(!is_treat(&nutrition([
            ("kcal", 52.0),
            ("sugars", 10.0),
            ("addedsugar", 0.0),
            ("fiber", 2.4)
        ]))); // an apple
        assert!(is_treat(&nutrition([
            ("kcal", 450.0),
            ("addedsugar", 20.0),
            ("satfat", 5.0)
        ]))); // Mariekex
        assert!(is_treat(&nutrition([
            ("kcal", 45.0),
            ("sugars", 9.0),
            ("addedsugar", 0.0),
            ("fiber", 0.1),
            ("protein", 0.7)
        ]))); // juice
        assert!(!is_treat(&nutrition([
            ("kcal", 700.0),
            ("satfat", 25.0),
            ("addedsugar", 3.0)
        ]))); // a creamy curry
    }

    #[test]
    fn says_what_a_serving_is_rich_in_and_has_a_lot_of() {
        let h = highlights(
            &nutrition([
                ("kcal", 600.0),
                ("vitc", 60.0),
                ("potassium", 900.0),
                ("fiber", 4.0),
                ("salt", 2.4),
                ("satfat", 3.0),
            ]),
            4,
        );
        assert_eq!(
            h.rich.iter().map(|x| x.key.as_str()).collect::<Vec<_>>(),
            vec!["vitc", "potassium"]
        );
        assert_eq!(
            h.much.iter().map(|x| x.key.as_str()).collect::<Vec<_>>(),
            vec!["salt"]
        );
    }

    #[test]
    fn averages_a_day_of_vitamins_and_minerals() {
        let c = micro_coverage(&nutrition([("vitc", 160.0), ("iron", 7.0)]), &micros());
        assert_eq!(
            c.each.last().unwrap(),
            &Share {
                key: "vitc".into(),
                share: 1.0
            }
        );
        assert!((c.average - (1.0 + 7.0 / 12.0) / 11.0).abs() < 1e-9);
    }

    #[test]
    fn uses_nnr_reference_intakes_by_sex_and_age() {
        let get = |p: Person, k: &str| micro_refs(p).into_iter().find(|(x, _)| *x == k).unwrap().1;
        assert_eq!(
            get(
                Person {
                    sex: Some(Sex::Female),
                    age: Some(30.0)
                },
                "iron"
            ),
            15.0
        );
        assert_eq!(
            get(
                Person {
                    sex: Some(Sex::Female),
                    age: Some(60.0)
                },
                "iron"
            ),
            8.0
        );
        assert_eq!(
            get(
                Person {
                    sex: Some(Sex::Male),
                    age: Some(30.0)
                },
                "vitc"
            ),
            110.0
        );
        assert_eq!(
            get(
                Person {
                    sex: Some(Sex::Male),
                    age: Some(75.0)
                },
                "vitd"
            ),
            20.0
        );
        assert_eq!(get(Person::default(), "iron"), 12.0);
    }

    #[test]
    fn free_sugar_in_honey_and_juice_not_fruit_or_milk() {
        assert_eq!(
            free_sugar(&nutrition([
                ("kcal", 332.0),
                ("sugars", 80.0),
                ("addedsugar", 0.0)
            ])),
            80.0
        );
        assert_eq!(
            free_sugar(&nutrition([
                ("kcal", 52.0),
                ("sugars", 10.0),
                ("addedsugar", 0.0),
                ("fiber", 2.4)
            ])),
            0.0
        );
        assert_eq!(
            free_sugar(&nutrition([
                ("kcal", 46.0),
                ("sugars", 5.0),
                ("addedsugar", 0.0),
                ("protein", 3.5)
            ])),
            0.0
        );
        assert_eq!(
            free_sugar(&nutrition([
                ("kcal", 100.0),
                ("sugars", 12.0),
                ("addedsugar", 8.0),
                ("protein", 3.0)
            ])),
            8.0
        );
    }
}
