use std::collections::HashMap;

use pretty_assertions::assert_eq;
use serde_json::json;

use super::super::goals::Sex;
use super::super::nutrients::{NutritionEntry, NutritionSource};
use super::super::recipe_nutrition::{NLine, NRecipe};
use super::*;

fn g(id: &str, name: &str, group: &str, color: Option<&str>, n: Nutrition) -> (Id, NGrocery) {
    let entry = NutritionEntry {
        id: id.into(),
        parent_id: None,
        nutrition: Some(n),
        nutrition_source: Some(NutritionSource::Lmv),
        units: nutrition([("st", 100.0)]),
    };
    (
        id.into(),
        NGrocery {
            entry,
            name: name.into(),
            food_group: Some(group.into()),
            color: color.map(Into::into),
            ..Default::default()
        },
    )
}
fn groceries() -> HashMap<Id, NGrocery> {
    HashMap::from([
        g(
            "1",
            "Tomat",
            "veg",
            Some("red"),
            nutrition([("kcal", 20.0), ("fiber", 1.0)]),
        ),
        g(
            "2",
            "Pasta",
            "grain",
            None,
            nutrition([("kcal", 350.0), ("protein", 12.0)]),
        ),
        g(
            "3",
            "Lax",
            "fish",
            None,
            nutrition([("kcal", 200.0), ("protein", 20.0)]),
        ),
        g(
            "4",
            "Socker",
            "sweets",
            None,
            nutrition([("kcal", 400.0), ("sugars", 100.0)]),
        ),
    ])
}
fn line(
    position: i64,
    grocery: Option<&str>,
    q: Option<f64>,
    unit: Option<&str>,
    sub: Option<&str>,
) -> NLine {
    NLine {
        position,
        quantity_min: q,
        unit: unit.map(Into::into),
        grocery_id: grocery.map(Into::into),
        sub_recipe_id: sub.map(Into::into),
        name: "x".into(),
        ..Default::default()
    }
}
fn data() -> NData {
    NData {
        groceries: groceries(),
        recipes: HashMap::from([
            (
                "10".into(),
                NRecipe {
                    id: "10".into(),
                    servings: Some(4.0),
                    lines: vec![
                        line(0, Some("1"), Some(400.0), Some("g"), None),
                        line(1, Some("2"), Some(400.0), Some("g"), None),
                        line(2, None, None, Some("g"), None),
                    ],
                },
            ),
            (
                "11".into(),
                NRecipe {
                    id: "11".into(),
                    servings: Some(2.0),
                    lines: vec![
                        line(0, None, Some(2.0), None, Some("10")),
                        line(1, Some("3"), Some(200.0), Some("g"), None),
                    ],
                },
            ),
        ]),
    }
}
fn groups(f: &Facts) -> Vec<(Group, f64)> {
    f.g.iter().map(|(k, v)| (*k, *v)).collect()
}

#[test]
fn counts_groups_plants_colours_and_zero_point_values_per_serving() {
    let f = recipe_facts(&data(), "10", 1.0, &Picks::default());
    assert_eq!(groups(&f), vec![(Group::Veg, 100.0), (Group::Grain, 100.0)]);
    assert_eq!(f.plants, vec!["1"]);
    assert_eq!(f.colors, vec![Color::Red]);
    assert!((f.zero["kcal"] - 20.0).abs() < 1e-9);
}

#[test]
fn goes_into_recipes_used_as_ingredients() {
    let f = recipe_facts(&data(), "11", 2.0, &Picks::default());
    assert!((f.grams(Group::Veg) - 200.0).abs() < 1e-9);
    assert_eq!(f.grams(Group::Fish), 200.0);
}

#[test]
fn follows_lines_changed_for_one_log_entry() {
    let picks = Picks {
        line_at: HashMap::from([
            (
                0,
                LineOverride {
                    grocery_id: Some("3".into()),
                    grams: 200.0,
                    unit: None,
                },
            ),
            (
                1,
                LineOverride {
                    grocery_id: Some("2".into()),
                    grams: 0.0,
                    unit: None,
                },
            ),
        ]),
        extra: vec![LineOverride {
            grocery_id: Some("1".into()),
            grams: 400.0,
            unit: None,
        }],
        ..Default::default()
    };
    let f = recipe_facts(&data(), "10", 1.0, &picks);
    assert_eq!(groups(&f), vec![(Group::Veg, 100.0), (Group::Fish, 50.0)]);
    assert_eq!(f.plants, vec!["1"]);
}

#[test]
fn gives_a_single_ingredient_its_facts() {
    let gs = groceries();
    let s = &gs["4"];
    let f = grocery_facts(s, 30.0, s.entry.nutrition.as_ref());
    assert_eq!(groups(&f), vec![(Group::Sweets, 30.0)]);
    assert_eq!(f.zero, Nutrition::new());
}

#[test]
fn points_cost_and_give_back() {
    let none = Nutrition::new();
    assert_eq!(points(&nutrition([("kcal", 350.0)]), &none), 10.0);
    assert_eq!(
        points(
            &nutrition([("kcal", 350.0), ("satfat", 8.0), ("sugars", 16.0)]),
            &none
        ),
        14.0
    );
    assert_eq!(
        points(
            &nutrition([("kcal", 350.0), ("protein", 30.0), ("fiber", 8.0)]),
            &none
        ),
        6.0
    );
    assert_eq!(
        points(&nutrition([("kcal", 40.0), ("protein", 30.0)]), &none),
        0.0
    );
    assert_eq!(
        points(&nutrition([("kcal", 120.0)]), &nutrition([("kcal", 120.0)])),
        0.0
    );
    assert_eq!(
        points(&nutrition([("kcal", 470.0)]), &nutrition([("kcal", 120.0)])),
        10.0
    );
    assert_eq!(points_budget(Some(2100.0), None), 60.0);
    assert_eq!(points_budget(None, None), 57.0);
    assert_eq!(points_budget(Some(2100.0), Some(45.0)), 45.0);
    assert_eq!(points_budget(Some(2100.0), Some(0.0)), 60.0);
    assert_eq!(read_targets(&json!({ "points": 45 })).points, 45.0);
    assert_eq!(read_targets(&json!({ "points": 999 })).points, 0.0);
}

fn full() -> Nutrition {
    nutrition([
        ("vita", 800.0),
        ("vitd", 10.0),
        ("vite", 11.0),
        ("vitc", 110.0),
        ("folate", 330.0),
        ("vitb12", 4.0),
        ("calcium", 950.0),
        ("iron", 15.0),
        ("magnesium", 350.0),
        ("potassium", 3500.0),
        ("zinc", 12.7),
    ])
}
fn facts(g: &[(Group, f64)], plants: Vec<Id>, colors: Vec<Color>) -> Facts {
    Facts {
        g: g.iter().copied().collect(),
        plants,
        colors,
        zero: Nutrition::new(),
    }
}
fn e(day: &str, f: Facts, n: Nutrition, tag: Option<&str>) -> BalanceEntry {
    BalanceEntry {
        day: day.into(),
        nutrition: n,
        facts: Some(f),
        tag: tag.map(Into::into),
    }
}
fn with(mut a: Nutrition, b: Nutrition) -> Nutrition {
    a.extend(b);
    a
}
fn plain() -> Facts {
    Facts::default()
}
fn bar<'a>(b: &'a DayBalance, k: &str) -> &'a Bar {
    b.sections
        .iter()
        .flat_map(|s| &s.bars)
        .find(|x| x.key == k)
        .unwrap()
}
fn sec<'a>(b: &'a DayBalance, k: &str) -> &'a Section {
    b.sections.iter().find(|s| s.key == k).unwrap()
}
fn tip_keys(b: &DayBalance) -> Vec<&str> {
    b.tips.iter().map(|t| t.key.as_str()).collect()
}
fn anyone() -> BalanceFor {
    BalanceFor::default()
}
/// A good week behind the day: fish twice, legumes four days, 30 different plants.
fn good_week() -> Vec<BalanceEntry> {
    let mut v: Vec<BalanceEntry> = ["2026-11-15", "2026-11-16", "2026-11-18", "2026-11-19"]
        .iter()
        .map(|d| {
            e(
                d,
                facts(&[(Group::Legumes, 100.0)], vec![], vec![]),
                Nutrition::new(),
                None,
            )
        })
        .collect();
    v.push(e(
        "2026-11-17",
        facts(
            &[(Group::Fish, 150.0)],
            (10..40).map(|i| i.to_string()).collect(),
            vec![],
        ),
        Nutrition::new(),
        None,
    ));
    v.push(e(
        "2026-11-19",
        facts(&[(Group::Fish, 150.0)], vec![], vec![]),
        Nutrition::new(),
        None,
    ));
    v
}

#[test]
fn gives_a_full_day() {
    let today = vec![e(
        "2026-11-20",
        facts(
            &[
                (Group::Veg, 300.0),
                (Group::Fruit, 200.0),
                (Group::Nuts, 25.0),
            ],
            ["1", "2", "3", "4", "5"].map(String::from).to_vec(),
            COLORS.to_vec(),
        ),
        with(nutrition([("fiber", 30.0), ("wholegrain", 90.0)]), full()),
        None,
    )];
    let mut week = good_week();
    week.extend(today.clone());
    let b = day_balance(&today, &week, "2026-11-20", &anyone(), &Targets::default());
    assert_eq!(b.score, 100.0);
    assert_eq!(b.tips, vec![]);
    assert_eq!(
        b.sections
            .iter()
            .map(|s| (s.key.as_str(), s.max))
            .collect::<Vec<_>>(),
        vec![("more", 35.0), ("less", 30.0), ("nutrients", 35.0)]
    );
}

#[test]
fn does_not_count_protein() {
    let today = vec![
        e(
            "2026-11-20",
            facts(&[(Group::Veg, 500.0)], vec![], COLORS.to_vec()),
            with(
                nutrition([("protein", 0.0), ("wholegrain", 90.0), ("fiber", 30.0)]),
                full(),
            ),
            None,
        ),
        e(
            "2026-11-20",
            facts(&[(Group::Nuts, 20.0)], vec![], vec![]),
            Nutrition::new(),
            None,
        ),
    ];
    let mut week = good_week();
    week.extend(today.clone());
    assert_eq!(
        day_balance(&today, &week, "2026-11-20", &anyone(), &Targets::default()).score,
        100.0
    );
}

#[test]
fn fills_mindre_av_up_to_the_limits_and_empties_it_past_them() {
    let today = vec![
        e(
            "2026-11-20",
            plain(),
            nutrition([("addedsugar", 75.0), ("salt", 9.0)]),
            None,
        ),
        e(
            "2026-11-20",
            plain(),
            nutrition([("kcal", 900.0)]),
            Some("out"),
        ),
    ];
    let b = day_balance(&today, &today, "2026-11-20", &anyone(), &Targets::default());
    let s = bar(&b, "sugar");
    assert_eq!((s.value, s.target, s.score), (75.0, 50.0, 0.5));
    let s = bar(&b, "salt");
    assert_eq!((s.value, s.target, s.score), (9.0, 6.0, 0.5));
    assert_eq!(sec(&b, "less").score, 24.0);
    for k in ["greens", "colors", "micro", "sugar", "salt"] {
        assert!(tip_keys(&b).contains(&k), "{k}");
    }
    assert!(!tip_keys(&b).contains(&"out"));
}

#[test]
fn counts_a_sweet_quick_entry_without_values_as_sugar() {
    let b = day_balance(
        &[e(
            "2026-11-20",
            plain(),
            nutrition([("kcal", 300.0)]),
            Some("sweet"),
        )],
        &[],
        "2026-11-20",
        &anyone(),
        &Targets::default(),
    );
    assert_eq!(bar(&b, "sugar").value, 25.0);
}

#[test]
fn does_not_care_what_group_sugar_is_in() {
    let n = nutrition([("kcal", 400.0), ("addedsugar", 100.0)]);
    let fruit = vec![e(
        "2026-11-20",
        facts(&[(Group::Fruit, 100.0)], vec![], vec![]),
        n.clone(),
        None,
    )];
    let sweets = vec![e(
        "2026-11-20",
        facts(&[(Group::Sweets, 100.0)], vec![], vec![]),
        n,
        None,
    )];
    let t = Targets::default();
    assert_eq!(
        sec(
            &day_balance(&fruit, &fruit, "2026-11-20", &anyone(), &t),
            "less"
        )
        .score,
        sec(
            &day_balance(&sweets, &sweets, "2026-11-20", &anyone(), &t),
            "less"
        )
        .score
    );
}

#[test]
fn scores_an_empty_day_as_0() {
    assert_eq!(
        day_balance(&[], &[], "2026-11-20", &anyone(), &Targets::default()).score,
        0.0
    );
}

#[test]
fn sets_limits_from_the_kcal_goal_and_nutrients_from_sex_and_age() {
    let day = vec![e(
        "2026-11-20",
        plain(),
        nutrition([("addedsugar", 60.0), ("satfat", 25.0), ("iron", 9.0)]),
        None,
    )];
    let t = Targets::default();
    let small = day_balance(
        &day,
        &day,
        "2026-11-20",
        &BalanceFor {
            kcal: Some(1600.0),
            ..anyone()
        },
        &t,
    );
    assert_eq!(
        (bar(&small, "sugar").target, bar(&small, "satfat").target),
        (40.0, 18.0)
    );
    let who = |sex| BalanceFor {
        person: Person {
            sex: Some(sex),
            age: Some(30.0),
        },
        kcal: None,
    };
    assert_eq!(
        bar(
            &day_balance(&day, &day, "2026-11-20", &who(Sex::Male), &t),
            "n:iron"
        )
        .score,
        1.0
    );
    assert_eq!(
        bar(
            &day_balance(&day, &day, "2026-11-20", &who(Sex::Female), &t),
            "n:iron"
        )
        .score,
        0.6
    );
    assert_eq!(
        bar(
            &day_balance(&day, &day, "2026-11-20", &anyone(), &t),
            "n:fiber"
        )
        .target,
        30.0
    );
}

#[test]
fn links_every_bar_to_advice_and_puts_tips_under_their_bars() {
    let day = vec![
        e(
            "2026-11-20",
            plain(),
            nutrition([("kcal", 500.0), ("salt", 8.0)]),
            None,
        ),
        e("2026-11-20", plain(), nutrition([("kcal", 200.0)]), None),
    ];
    let b = day_balance(&day, &[], "2026-11-20", &anyone(), &Targets::default());
    assert!(
        b.sections
            .iter()
            .flat_map(|s| &s.bars)
            .all(|x| !x.advice.is_empty())
    );
    assert_eq!(
        bar(&b, "salt")
            .tips
            .iter()
            .map(|t| t.key.as_str())
            .collect::<Vec<_>>(),
        vec!["salt"]
    );
    let v = &bar(&b, "n:vitd").tips[0];
    assert_eq!(
        (v.key.as_str(), v.nutrient.as_deref()),
        ("micro", Some("vitd"))
    );
}

#[test]
fn counts_the_weekly_advice_over_the_7_days_up_to_the_day() {
    let we = |day: &str, g: &[(Group, f64)], plants: Vec<Id>| {
        e(day, facts(g, plants, vec![]), Nutrition::new(), None)
    };
    let week = vec![
        we("2026-11-13", &[(Group::Fish, 200.0)], vec![]), // 8 days before: outside
        we(
            "2026-11-15",
            &[(Group::Fish, 120.0), (Group::Legumes, 40.0)],
            vec![],
        ),
        we(
            "2026-11-17",
            &[(Group::RedMeat, 400.0), (Group::ProcessedMeat, 200.0)],
            vec![],
        ),
        we(
            "2026-11-20",
            &[(Group::Fish, 100.0), (Group::Veg, 300.0)],
            ["1", "2", "3"].map(String::from).to_vec(),
        ),
    ];
    let today: Vec<_> = week
        .iter()
        .filter(|x| x.day == "2026-11-20")
        .cloned()
        .collect();
    let b = day_balance(&today, &week, "2026-11-20", &anyone(), &Targets::default());
    assert_eq!(b.days[0], "2026-11-14");
    let f = bar(&b, "fish");
    assert_eq!(
        (f.value, f.score, f.days.clone().unwrap()),
        (
            2.0,
            1.0,
            vec![false, true, false, false, false, false, true]
        )
    );
    let l = bar(&b, "legumes");
    assert_eq!((l.value, l.target, l.score), (1.0, 4.0, 0.25));
    let m = bar(&b, "red_meat");
    assert_eq!(
        (m.kind, m.value, m.processed, m.score),
        (BarKind::Less, 600.0, Some(200.0), 0.8)
    );
    assert_eq!(bar(&b, "greens").plants, Some(3));
    assert_eq!(
        sec(&b, "more")
            .bars
            .iter()
            .map(|x| x.key.as_str())
            .collect::<Vec<_>>(),
        vec!["greens", "wholegrain", "nuts", "fish", "legumes"]
    );
    assert_eq!(
        sec(&b, "less")
            .bars
            .iter()
            .map(|x| x.key.as_str())
            .collect::<Vec<_>>(),
        vec!["sugar", "satfat", "salt", "alcohol", "red_meat"]
    );
    for k in ["legumes", "red_meat", "processed", "plants"] {
        assert!(tip_keys(&b).contains(&k), "{k}");
    }
}

#[test]
fn reads_targets_keeping_suggestions_for_odd_values() {
    let d = Targets::default();
    assert_eq!(read_targets(&Value::Null), d);
    assert_eq!(
        read_targets(&json!({ "greens": 400, "plants": 2, "fish": 3 })),
        Targets {
            greens: 400.0,
            fish: 3.0,
            ..d.clone()
        }
    );
    let t = read_targets(
        &json!({ "salt": 5, "redMeat": 350, "micros": { "vitd": 20, "nope": 3, "iron": -1 } }),
    );
    assert_eq!(
        (t.salt, t.red_meat, t.micros),
        (5.0, 350.0, BTreeMap::from([("vitd".to_string(), 20.0)]))
    );
}

#[test]
fn uses_own_limits_and_own_nutrient_intakes() {
    let day = vec![e(
        "2026-11-20",
        plain(),
        nutrition([
            ("salt", 5.0),
            ("addedsugar", 40.0),
            ("vitd", 10.0),
            ("alcohol", 12.0),
        ]),
        None,
    )];
    let own = Targets {
        salt: 4.0,
        sugar_pct: 5.0,
        alcohol: 12.0,
        micros: BTreeMap::from([("vitd".to_string(), 20.0)]),
        ..Targets::default()
    };
    let b = day_balance(&day, &day, "2026-11-20", &anyone(), &own);
    assert_eq!((bar(&b, "salt").target, bar(&b, "salt").score), (4.0, 0.75));
    assert_eq!(bar(&b, "sugar").target, 25.0);
    assert_eq!(bar(&b, "alcohol").score, 1.0);
    assert_eq!(bar(&b, "n:vitd").score, 0.5);
}

#[test]
fn uses_the_targets() {
    let today = vec![
        e(
            "2026-11-20",
            facts(&[(Group::Veg, 300.0)], vec![], COLORS.to_vec()),
            Nutrition::new(),
            None,
        ),
        e("2026-11-20", plain(), nutrition([("satfat", 31.0)]), None),
    ];
    let b = day_balance(
        &today,
        &today,
        "2026-11-20",
        &anyone(),
        &Targets {
            greens: 300.0,
            ..Targets::default()
        },
    );
    assert_eq!(
        (
            b.sections[0].bars[0].key.as_str(),
            b.sections[0].bars[0].score
        ),
        ("greens", 0.8)
    );
    assert_eq!(
        (
            b.sections[1].bars[1].key.as_str(),
            b.sections[1].bars[1].value,
            b.sections[1].bars[1].target
        ),
        ("satfat", 31.0, 22.0)
    );
    let w = day_balance(
        &today,
        &today,
        "2026-11-20",
        &anyone(),
        &Targets {
            fish: 1.0,
            legumes: 0.0,
            ..Targets::default()
        },
    );
    assert_eq!(
        w.tips
            .iter()
            .map(|t| t.key.as_str())
            .filter(|k| ["fish", "legumes", "plants"].contains(k))
            .collect::<Vec<_>>(),
        vec!["fish", "plants"]
    );
}

#[test]
fn says_what_a_serving_brings() {
    let b = brings(
        &facts(
            &[(Group::Veg, 120.0), (Group::Fruit, 30.0)],
            ["1", "2", "3"].map(String::from).to_vec(),
            vec![Color::Green, Color::Red],
        ),
        &nutrition([("kcal", 300.0), ("addedsugar", 2.0)]),
    );
    assert_eq!(
        b,
        Brings {
            greens: 150.0,
            colors: vec![Color::Red, Color::Green],
            plants: 3,
            treat: false
        }
    );
    assert!(
        brings(
            &facts(&[(Group::Veg, 40.0)], vec![], vec![]),
            &nutrition([("kcal", 400.0), ("addedsugar", 40.0)])
        )
        .treat
    );
}

#[test]
fn only_gives_0_points_and_plant_credit_when_the_values_agree() {
    assert!(is_zero_point(
        Some(Group::Veg),
        Some(&nutrition([
            ("kcal", 20.0),
            ("addedsugar", 0.0),
            ("satfat", 0.0),
            ("salt", 0.0)
        ]))
    ));
    assert!(!is_zero_point(
        Some(Group::Fruit),
        Some(&nutrition([("kcal", 400.0), ("addedsugar", 100.0)]))
    ));
    assert!(is_plant(
        Some(Group::Grain),
        Some(&nutrition([("wholegrain", 100.0)]))
    ));
    assert!(!is_plant(
        Some(Group::Grain),
        Some(&nutrition([("wholegrain", 0.0)]))
    ));
    assert!(!is_plant(
        Some(Group::Herb),
        Some(&nutrition([("salt", 99.0)]))
    ));
}

#[test]
fn an_empty_day_scores_0_though_the_week_shows_on_its_bars() {
    let before = vec![e(
        "2026-11-25",
        facts(
            &[(Group::Veg, 100.0), (Group::Fish, 120.0)],
            (0..25).map(|i| i.to_string()).collect(),
            vec![Color::Red],
        ),
        nutrition([("kcal", 500.0)]),
        None,
    )];
    let b = day_balance(&[], &before, "2026-11-27", &anyone(), &Targets::default());
    assert_eq!(b.score, 0.0);
    assert_eq!(
        b.sections.iter().map(|s| s.score).collect::<Vec<_>>(),
        vec![0.0, 0.0, 0.0]
    );
    assert_eq!(bar(&b, "fish").value, 1.0);
    assert_eq!(b.sections[0].bars[0].plants, Some(25));
}

#[test]
fn facts_round_trip_as_food_stored_them() {
    let f: Facts = serde_json::from_value(json!({ "g": { "veg": 100, "red_meat": 50 }, "plants": ["7"], "colors": ["red"], "zero": { "kcal": 20 } })).unwrap();
    assert_eq!(f.grams(Group::RedMeat), 50.0);
    assert_eq!(
        serde_json::to_value(&f).unwrap()["g"]["red_meat"],
        json!(50.0)
    );
}
