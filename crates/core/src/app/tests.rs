use std::collections::HashMap;

use pretty_assertions::assert_eq;
use serde_json::json;

use super::tips::all_advice;
use super::view::*;
use super::*;
use crate::food::week::{add_days, days_between};

const DAY: &str = "2026-12-22";

struct Kitchen {
    app: App,
    milk: Id,
    light: Id,
    salt: Id,
    pancakes: Id,
    _dir: Dir,
}

struct Dir(PathBuf);
impl Dir {
    fn new() -> Dir {
        let p = std::env::temp_dir().join(format!("frisk-app-{}", crate::store::new_id()));
        std::fs::create_dir_all(&p).unwrap();
        Dir(p)
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Mjölk (with Lättmjölk as a kind), Smör, Salt; Pannkakor for 4 with butter or oil.
fn kitchen() -> Kitchen {
    let dir = Dir::new();
    let mut app = App::open(&dir.0).unwrap();
    let mut g = |f: Vec<(&str, Value)>| app.store.insert("grocery", &f).unwrap();
    let milk = g(vec![
        ("name", json!("Mjölk")),
        (
            "nutrition",
            json!({ "kcal": 60, "protein": 3.5, "vitd": 1 }),
        ),
        ("nutrition_source", json!("lmv")),
        ("shop_section", json!("Mejeri & ägg")),
        ("category", json!("dairy")),
    ]);
    let light = g(vec![
        ("name", json!("Lättmjölk")),
        ("parent_id", json!(milk)),
        ("is_kind", json!(1)),
        ("nutrition", json!({ "kcal": 40 })),
        ("nutrition_source", json!("lmv")),
        ("shop_section", json!("Mejeri & ägg")),
    ]);
    let salt = g(vec![
        ("name", json!("Salt")),
        ("nutrition_source", json!("zero")),
        ("shop_section", json!("Kryddor")),
    ]);
    let butter = g(vec![
        ("name", json!("Smör")),
        ("nutrition", json!({ "kcal": 700, "fat": 80 })),
        ("nutrition_source", json!("lmv")),
        ("shop_section", json!("Mejeri & ägg")),
    ]);
    app.store
        .write(
            "grocery_unit",
            &format!("{milk}/dl"),
            &[
                ("grocery_id", json!(milk)),
                ("unit", json!("dl")),
                ("grams", json!(100)),
            ],
        )
        .unwrap();
    let pancakes = app
        .save_recipe(&RecipeDraft {
            id: None,
            title: "Pannkakor".into(),
            description: String::new(),
            servings: "4".into(),
            yield_unit: "portion".into(),
            minutes: Some(30),
            tags: vec!["Middag".into()],
            ingredients: "6 dl mjölk\n50 g smör (till stekning)\neller 2 msk rapsolja\nSalt".into(),
            lines: None,
            method: "Vispa {mjölk} och {salt}.\nStek i {smör}.\n> Tips: servera varma".into(),
            tools: vec![],
            photos: vec![],
        })
        .unwrap();
    let _ = butter;
    Kitchen {
        app,
        milk,
        light,
        salt,
        pancakes,
        _dir: dir,
    }
}

fn eat(kind: &str, id: &str, amount: f64, unit: Option<&str>) -> NewEntry {
    NewEntry {
        kind: kind.into(),
        id: Some(id.into()),
        amount,
        unit: unit.map(Into::into),
        title: String::new(),
        kcal: None,
        protein: None,
        carbs: None,
        fat: None,
        tag: None,
        picks: None,
    }
}
fn quick(title: &str, kcal: f64) -> NewEntry {
    NewEntry {
        kind: "quick".into(),
        id: None,
        amount: 0.0,
        unit: None,
        title: title.into(),
        kcal: Some(kcal),
        protein: None,
        carbs: None,
        fat: None,
        tag: Some("out".into()),
        picks: None,
    }
}
fn entry(d: &DayView, meal: &str, i: usize) -> (String, String, Option<f64>, String) {
    let e = &d.meals.iter().find(|m| m.key == meal).unwrap().entries[i];
    (e.id.clone(), e.title.clone(), e.kcal, e.amount_text.clone())
}
fn lines(r: &RecipeView) -> Vec<String> {
    r.ingredients
        .iter()
        .flat_map(|s| &s.lines)
        .map(|l| {
            format!(
                "{}{} {}",
                if l.alternative { "eller " } else { "" },
                l.amount,
                l.name
            )
            .trim()
            .to_string()
        })
        .collect()
}
fn step_text(r: &RecipeView) -> Vec<String> {
    r.method
        .iter()
        .flat_map(|s| &s.steps)
        .map(|s| s.parts.iter().map(|p| p.text.as_str()).collect())
        .collect()
}

#[test]
fn a_recipe_page_scales_its_amounts_everywhere() {
    let mut k = kitchen();
    let r = k.app.recipe(&k.pancakes, None, None).unwrap();
    assert_eq!(
        lines(&r),
        vec!["6 dl mjölk", "50 g smör", "eller 2 msk rapsolja", "Salt"]
    );
    assert_eq!(
        step_text(&r),
        vec![
            "Vispa 6 dl mjölk och salt.",
            "Stek i 50 g smör.",
            "Tips: servera varma"
        ]
    );
    assert_eq!(
        r.method[0]
            .steps
            .iter()
            .map(|s| s.number)
            .collect::<Vec<_>>(),
        vec![Some(1), Some(2), None]
    );
    assert_eq!(
        (r.yield_text.as_deref(), r.kcal),
        (Some("4 portioner"), Some(178.0))
    ); // (360 + 350) / 4
    let two = k.app.recipe(&k.pancakes, Some(2.0), None).unwrap();
    assert_eq!(lines(&two)[0], "3 dl mjölk");
    assert_eq!(step_text(&two)[1], "Stek i 25 g smör.");
    assert_eq!(two.kcal, Some(178.0)); // per portion, the same
}

#[test]
fn logging_freezes_what_it_gave() {
    let mut k = kitchen();
    let id = k
        .app
        .add_entry(DAY, "dinner", &eat("recipe", &k.pancakes, 2.0, None))
        .unwrap();
    k.app
        .add_entry(DAY, "breakfast", &eat("grocery", &k.milk, 2.0, Some("dl")))
        .unwrap();
    k.app
        .add_entry(DAY, "snack", &quick("Bulle", 300.0))
        .unwrap();
    let d = k.app.day(DAY).unwrap();
    assert_eq!(
        entry(&d, "dinner", 0),
        (id.clone(), "Pannkakor".into(), Some(355.0), "2".into())
    );
    assert_eq!(entry(&d, "breakfast", 0).2, Some(120.0));
    assert_eq!(entry(&d, "breakfast", 0).3, "2 dl");
    assert_eq!(d.kcal, 355.0 + 120.0 + 300.0);
    // the library changes: what was logged doesn't
    let mut g = k.app.grocery_draft(Some(&k.milk)).unwrap();
    g.kcal = Some(100.0);
    k.app.save_grocery(&g).unwrap();
    assert_eq!(k.app.day(DAY).unwrap().kcal, 775.0);
    // half as much: its frozen values halve
    k.app
        .update_entry(&id, "lunch", &eat("recipe", &k.pancakes, 1.0, None))
        .unwrap();
    let d = k.app.day(DAY).unwrap();
    assert_eq!(entry(&d, "lunch", 0).2, Some(178.0));
    let gone = k.app.take_away("entry", &id).unwrap();
    assert_eq!(k.app.day(DAY).unwrap().kcal, 420.0);
    k.app.undo(gone).unwrap();
    assert_eq!(k.app.day(DAY).unwrap().kcal, 598.0);
}

#[test]
fn a_new_unit_counts_an_ingredient_again_and_unknown_weights_are_refused() {
    let mut k = kitchen();
    let id = k
        .app
        .add_entry(DAY, "lunch", &eat("grocery", &k.milk, 200.0, Some("g")))
        .unwrap();
    k.app
        .update_entry(&id, "lunch", &eat("grocery", &k.milk, 1.0, Some("dl")))
        .unwrap();
    assert_eq!(entry(&k.app.day(DAY).unwrap(), "lunch", 0).2, Some(60.0));
    assert!(
        k.app
            .add_entry(DAY, "lunch", &eat("grocery", &k.milk, 1.0, Some("burk")))
            .is_err()
    );
    assert!(
        k.app
            .add_entry(DAY, "lunch", &eat("grocery", &k.milk, -1.0, Some("g")))
            .is_err()
    );
    assert!(
        k.app
            .add_entry("2026-13-01", "lunch", &quick("x", 1.0))
            .is_err()
    );
    assert!(k.app.add_entry(DAY, "brunch", &quick("x", 1.0)).is_err());
}

#[test]
fn finds_things_to_log_and_what_was_logged_lately() {
    let mut k = kitchen();
    let hits: Vec<(String, String)> = k
        .app
        .search_log("m")
        .unwrap()
        .into_iter()
        .map(|h| (h.kind, h.title))
        .collect();
    assert!(hits.contains(&("grocery".into(), "Mjölk".into())));
    assert_eq!(k.app.search_log("pann").unwrap()[0].kcal, Some(178.0));
    assert!(k.app.search_log("").unwrap().is_empty());
    k.app
        .add_entry(DAY, "lunch", &quick("Bulle", 300.0))
        .unwrap();
    k.app
        .add_entry(DAY, "lunch", &quick("bulle", 300.0))
        .unwrap();
    assert_eq!(k.app.search_log(" ").unwrap().len(), 1);
    let o = k.app.log_options("grocery", &k.milk).unwrap();
    assert_eq!(
        (o.amount, o.unit.as_deref(), o.units),
        (
            100.0,
            Some("g"),
            vec!["g".into(), "dl".into(), "msk".into(), "tsk".into()]
        )
    );
}

#[test]
fn my_usual_kind_is_counted_and_bought() {
    let mut k = kitchen();
    k.app
        .store
        .write("kind_pref", &k.milk, &[("kind_id", json!(k.light))])
        .unwrap();
    assert_eq!(
        k.app.recipe(&k.pancakes, None, None).unwrap().kcal,
        Some(148.0)
    ); // (240 + 350) / 4
    let list = k.app.save_list(None, "Handla").unwrap();
    k.app
        .add_recipe_to_list(&list, &k.pancakes, 4.0, None)
        .unwrap();
    let l = k.app.list(&list).unwrap();
    assert!(
        l.sections
            .iter()
            .flat_map(|s| &s.items)
            .any(|i| i.name == "Lättmjölk")
    );
}

/// Every ingredient row's id and links, for seeing what an edit kept.
fn stored(app: &App, recipe: &str) -> Vec<(String, String, Option<String>, Option<String>)> {
    let mut st = app.store.conn().prepare("SELECT name, id, grocery_id, alternative_of FROM ingredient WHERE recipe_id = ?1 AND deleted = 0 ORDER BY position").unwrap();
    st.query_map([recipe], |r| {
        Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
    })
    .unwrap()
    .map(|r| r.unwrap())
    .collect()
}

#[test]
fn editing_a_recipe_keeps_its_lines_and_their_links() {
    let mut k = kitchen();
    let before = stored(&k.app, &k.pancakes);
    assert_eq!(before[0].2.as_deref(), Some(k.milk.as_str())); // linked by its name when made
    let d = k.app.recipe_draft(Some(&k.pancakes)).unwrap();
    assert_eq!(
        d.ingredients,
        "6 dl Mjölk\n50 g Smör (till stekning)\neller 2 msk rapsolja\nSalt\n"
    );
    assert_eq!(
        d.method,
        "Vispa {mjölk} och {salt}.\nStek i {smör}.\n> Tips: servera varma\n"
    );
    // saved as it is: not one change
    let v = k.app.store.version().unwrap();
    let ops = |app: &App, v: &crate::store::Version| {
        app.store
            .ops_since(v)
            .unwrap()
            .into_iter()
            .map(|o| format!("{}.{}", o.tbl, o.col))
            .collect::<Vec<_>>()
    };
    k.app.save_recipe(&d).unwrap();
    assert!(
        ops(&k.app, &v).iter().all(|o| o == "recipe.updated_at"
            || o == "ingredient.name"
            || o == "ingredient.original"),
        "{:?}",
        ops(&k.app, &v)
    );
    // another amount, a new line first, the oil gone
    let d = RecipeDraft {
        ingredients: "3 dl vetemjöl\n7 dl Mjölk\n50 g Smör (till stekning)\nSalt".into(),
        lines: None,
        ..k.app.recipe_draft(Some(&k.pancakes)).unwrap()
    };
    k.app.save_recipe(&d).unwrap();
    let after = stored(&k.app, &k.pancakes);
    assert_eq!(
        after.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(),
        vec!["vetemjöl", "Mjölk", "Smör", "Salt"]
    );
    assert_eq!((&after[1].1, &after[1].2), (&before[0].1, &before[0].2));
    assert_eq!(after[2].1, before[1].1);
    assert_eq!(after[3].2.as_deref(), Some(k.salt.as_str()));
}

#[test]
fn an_alternative_survives_the_text_and_belongs_to_the_line_above() {
    let mut k = kitchen();
    let s = stored(&k.app, &k.pancakes);
    assert_eq!(s[2].3.as_ref(), Some(&s[1].1));
    let d = k.app.recipe_draft(Some(&k.pancakes)).unwrap();
    k.app.save_recipe(&d).unwrap();
    let t = stored(&k.app, &k.pancakes);
    assert_eq!(
        t.iter().map(|x| (&x.1, &x.3)).collect::<Vec<_>>(),
        s.iter().map(|x| (&x.1, &x.3)).collect::<Vec<_>>()
    );
    // with a heading above, "eller" still counts from the right line
    let d = RecipeDraft {
        ingredients: "## Smet\n6 dl Mjölk\n## Stekning\n50 g Smör\neller 2 msk rapsolja".into(),
        lines: None,
        ..d
    };
    k.app.save_recipe(&d).unwrap();
    let u = stored(&k.app, &k.pancakes);
    assert_eq!(u[2].3.as_ref(), Some(&u[1].1));
}

#[test]
fn refuses_a_recipe_without_a_title_or_with_odd_servings() {
    let mut k = kitchen();
    let d = k.app.recipe_draft(Some(&k.pancakes)).unwrap();
    assert!(
        k.app
            .save_recipe(&RecipeDraft {
                title: " ".into(),
                ..k.app.recipe_draft(None).unwrap()
            })
            .is_err()
    );
    assert!(
        k.app
            .save_recipe(&RecipeDraft {
                servings: "många".into(),
                ..d
            })
            .is_err()
    );
    k.app.delete_recipe(&k.pancakes).unwrap();
    assert!(k.app.recipe(&k.pancakes, None, None).is_err());
    assert!(k.app.recipes("").unwrap().is_empty());
}

#[test]
fn a_shopping_list_merges_sorts_and_waits_for_a_choice() {
    let mut k = kitchen();
    let list = k.app.save_list(None, " Veckan ").unwrap();
    k.app.add_list_item(&list, "2 dl mjölk").unwrap();
    k.app.add_list_item(&list, "bananer").unwrap();
    k.app
        .add_recipe_to_list(&list, &k.pancakes, 8.0, None)
        .unwrap();
    let l = k.app.list(&list).unwrap();
    let show = |l: &ShoppingList| {
        l.sections
            .iter()
            .map(|s| {
                format!(
                    "{}: {}",
                    s.name,
                    s.items
                        .iter()
                        .map(|i| format!("{} {}", i.amount, i.name).trim().to_string())
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(
        show(&l),
        vec![
            "Frukt & grönt: bananer",
            "Mejeri & ägg: 14 dl mjölk",
            "Kryddor: Salt"
        ]
    );
    assert_eq!(l.choices[0].options, vec!["100 g Smör", "4 msk rapsolja"]);
    k.app.pick_choice(&l.choices[0].id, Some(0), false).unwrap();
    let l = k.app.list(&list).unwrap();
    assert_eq!(show(&l)[1], "Mejeri & ägg: 14 dl mjölk, 100 g Smör");
    assert!(l.choices.is_empty());
    let first = l.sections[0].items[0].id.clone();
    k.app.check_list_item(&first, true).unwrap();
    let s = &k.app.lists().unwrap()[0];
    assert_eq!((s.name.as_str(), s.left, s.total), ("Veckan", 3, 4));
    k.app.clear_done(&list).unwrap();
    assert_eq!(k.app.list(&list).unwrap().ticked, 0);
}

#[test]
fn editing_an_ingredient_keeps_the_values_not_typed() {
    let mut k = kitchen();
    let mut d = k.app.grocery_draft(Some(&k.milk)).unwrap();
    assert_eq!((d.kcal, d.grams_per_dl), (Some(60.0), Some(100.0)));
    d.kcal = Some(64.0);
    d.grams_per_dl = None;
    d.grams_per_piece = Some(1000.0);
    k.app.save_grocery(&d).unwrap();
    let g = k.app.grocery(&k.milk).unwrap();
    let n = g.nutrition.unwrap();
    assert!(
        n.micro
            .iter()
            .any(|n| n.key == "vitd" && n.amount == "1 µg")
    );
    assert_eq!(
        (g.weights, g.source.as_deref()),
        (vec!["1 st = 1\u{a0}000 g".to_string()], Some("lmv"))
    );
    assert_eq!(g.recipes[0].title, "Pannkakor");
    // out of range, or no energy: refused, not dropped
    d.fat = Some(500.0);
    assert!(k.app.save_grocery(&d).is_err());
    let new = GroceryDraft {
        name: "havregryn".into(),
        category: "grains".into(),
        kcal: Some(370.0),
        ..k.app.grocery_draft(None).unwrap()
    };
    let id = k.app.save_grocery(&new).unwrap();
    let g = k.app.grocery(&id).unwrap();
    assert_eq!(
        (g.name.as_str(), g.path.as_str(), g.source.as_deref()),
        ("Havregryn", "Skafferi", Some("label"))
    );
    // a kind without values of its own shows its parent's
    k.app
        .store
        .write(
            "grocery",
            &k.light,
            &[
                ("nutrition", Value::Null),
                ("nutrition_source", Value::Null),
            ],
        )
        .unwrap();
    k.app.kitchen_changed();
    assert_eq!(
        k.app.grocery(&k.light).unwrap().inherited_from.as_deref(),
        Some("Mjölk")
    );
}

#[test]
fn goals_are_typed_or_worked_out() {
    let mut k = kitchen();
    let mut p = k.app.profile(DAY).unwrap();
    assert_eq!(p.missing, vec!["sex", "height", "birth_date", "weight"]);
    p.kcal = Some(2100.0);
    k.app.save_profile(&p).unwrap();
    assert_eq!(k.app.day(DAY).unwrap().goal_kcal, Some(2100.0));
    k.app.set_weight("2026-12-20", Some(80.04)).unwrap();
    p = ProfileView {
        sex: Some("male".into()),
        height: Some(180.0),
        birth_date: Some("1993-04-02".into()),
        auto: true,
        pace: 0.0,
        ..k.app.profile(DAY).unwrap()
    };
    k.app.save_profile(&p).unwrap();
    let p = k.app.profile(DAY).unwrap();
    assert_eq!(p.weight.as_ref().map(|w| w.kg), Some(80.0));
    assert!(p.missing.is_empty() && p.burn.is_some());
    assert_eq!(p.kcal, p.burn.map(|b| (b / 10.0).round() * 10.0));
    // typed again: the goal from before is still there
    k.app
        .save_profile(&ProfileView {
            auto: false,
            kcal: Some(1900.0),
            ..p
        })
        .unwrap();
    assert_eq!(k.app.profile(DAY).unwrap().kcal, Some(1900.0));
    k.app.set_weight("2026-12-20", None).unwrap();
    assert!(k.app.profile(DAY).unwrap().weight.is_none());
}

#[test]
fn tracking_balance_shows_its_bars() {
    let mut k = kitchen();
    let p = ProfileView {
        tracking: "balance".into(),
        ..k.app.profile(DAY).unwrap()
    };
    k.app.save_profile(&p).unwrap();
    k.app
        .add_entry(DAY, "dinner", &eat("recipe", &k.pancakes, 1.0, None))
        .unwrap();
    let b = k.app.day(DAY).unwrap().balance.unwrap();
    assert_eq!(
        b.sections
            .iter()
            .map(|s| s.key.as_str())
            .collect::<Vec<_>>(),
        vec!["more", "less", "nutrients"]
    );
    assert!(b.sections[2].bars.iter().all(|b| !b.name.is_empty()));
}

#[test]
fn a_backup_merges_into_another_device_without_taking_its_identity() {
    let mut k = kitchen();
    // a photo, named by its hash
    let photo = b"not really a jpeg";
    let hash = blake3::hash(photo).to_hex().to_string();
    std::fs::write(k.app.blobs.join(&hash), photo).unwrap();
    k.app
        .store
        .insert(
            "recipe_image",
            &[
                ("recipe_id", json!(k.pancakes)),
                ("blob", json!(hash)),
                ("position", json!(0)),
            ],
        )
        .unwrap();
    let file = k._dir.0.join("allt.frisk");
    k.app.write_backup(&file).unwrap();

    let dir = Dir::new();
    let mut phone = App::open(&dir.0).unwrap();
    phone
        .add_entry(DAY, "lunch", &quick("Bulle", 300.0))
        .unwrap();
    let me = phone.store.device().to_string();
    let r = phone.merge_backup(&file).unwrap();
    assert!(r.changes > 0);
    assert_eq!(r.photos, 1);
    assert_eq!(phone.store.device(), me);
    assert_ne!(phone.store.device(), k.app.store.device());
    let page = phone.recipe(&k.pancakes, None, None).unwrap();
    assert_eq!((page.kcal, page.photos.len()), (Some(178.0), 1));
    assert_eq!(phone.day(DAY).unwrap().kcal, 300.0); // what was here stays
    // the same file again: nothing new; and an edit here is not undone by it
    let d = RecipeDraft {
        title: "Plättar".into(),
        ..phone.recipe_draft(Some(&k.pancakes)).unwrap()
    };
    phone.save_recipe(&d).unwrap();
    let r = phone.merge_backup(&file).unwrap();
    assert_eq!((r.changes, r.photos), (0, 0));
    assert_eq!(
        phone.recipe(&k.pancakes, None, None).unwrap().title,
        "Plättar"
    );
    // nothing left lying about
    let left: Vec<_> = std::fs::read_dir(&dir.0)
        .unwrap()
        .map(|f| f.unwrap().file_name().into_string().unwrap())
        .filter(|f| f.starts_with("merge"))
        .collect();
    assert!(left.is_empty(), "{left:?}");
    // something else is refused
    std::fs::write(&file, "hej").unwrap();
    assert!(phone.merge_backup(&file).is_err());
}

/// Open Food Facts' answer about a carton of milk.
fn carton() -> String {
    json!({ "status": 1, "product": {
        "code": "7310865004703", "product_name_sv": "Ko Ekologisk mjölk 1,5 %", "brands": "Arla Ko,Arla",
        "quantity": "1 l", "product_quantity": "1000", "product_quantity_unit": "ml",
        "nutriments": { "energy-kcal_100g": 46, "proteins_100g": 3.5, "salt_100g": 0.1, "vitamin-d_100g": 0.000001 }
    }})
    .to_string()
}

#[test]
fn a_scanned_product_becomes_a_kind_of_what_it_is() {
    let mut k = kitchen();
    let code = " 7310865004703 ";
    let hit = k.app.find_barcode(code).unwrap();
    assert_eq!((hit.code.as_str(), hit.grocery_id), ("7310865004703", None));
    assert!(k.app.find_barcode("7310865004704").is_err()); // a digit wrong
    let d = k.app.product_draft(code, &carton()).unwrap().unwrap();
    assert_eq!(
        (d.name.as_str(), d.brand.as_str(), d.kcal),
        ("Arla Ko Ekologisk mjölk 1,5 %", "Arla Ko", Some(46.0))
    );
    assert_eq!(d.parent.as_ref().map(|p| p.title.as_str()), Some("Mjölk"));
    assert_eq!(
        (d.grams_per_pack, d.grams_per_dl, d.category.as_str()),
        (Some(1000.0), Some(100.0), "dairy")
    );
    let id = k.app.save_grocery(&d).unwrap();
    let g = k.app.grocery(&id).unwrap();
    assert_eq!(g.barcodes, vec!["7310865004703"]);
    assert_eq!(
        (g.path.as_str(), g.source.as_deref()),
        ("Mejeri & ägg › Mjölk", Some("label"))
    );
    let n = g.nutrition.unwrap();
    assert!(n.micro.iter().any(|n| n.key == "vitd")); // not on the form, but kept
    assert!(
        k.app
            .grocery(&k.milk)
            .unwrap()
            .kinds
            .iter()
            .any(|x| x.id == id)
    );
    // the next scan finds it, and the pack isn't the first amount offered
    assert_eq!(
        k.app.find_barcode(code).unwrap().grocery_id.as_deref(),
        Some(id.as_str())
    );
    assert_eq!(k.app.log_options("grocery", &id).unwrap().amount, 2.0);
    // the same code twice is refused, and moving it is a choice
    assert!(k.app.save_grocery(&d).is_err());
    k.app.link_barcode(code, &k.milk).unwrap();
    assert_eq!(
        k.app.find_barcode(code).unwrap().grocery_id.as_deref(),
        Some(k.milk.as_str())
    );
    k.app.unlink_barcode("7310865004703").unwrap();
    // as Food stored some: with a 0 in front
    k.app
        .store
        .write(
            "grocery_barcode",
            "07310865004703",
            &[("grocery_id", json!(k.salt))],
        )
        .unwrap();
    assert_eq!(
        k.app.find_barcode(code).unwrap().grocery_id.as_deref(),
        Some(k.salt.as_str())
    );
    k.app.unlink_barcode("07310865004703").unwrap();
    assert_eq!(k.app.find_barcode(code).unwrap().grocery_id, None);
}

#[test]
fn a_product_changed_by_hand_or_not_known_at_all() {
    let mut k = kitchen();
    let mut d = k
        .app
        .product_draft("7310865004703", &carton())
        .unwrap()
        .unwrap();
    d.kcal = Some(50.0);
    d.parent = None;
    let id = k.app.save_grocery(&d).unwrap();
    let g = k.app.grocery(&id).unwrap();
    assert_eq!(g.path, "Mejeri & ägg");
    let n = g.nutrition.unwrap();
    assert!(n.kcal == 50.0 && n.micro.iter().any(|n| n.key == "vitd"));
    for nothing in [
        r#"{"status":0}"#,
        r#"{"status":1,"product":{}}"#,
        "<html>",
        "",
    ] {
        assert!(
            k.app.product_draft("96385074", nothing).unwrap().is_none(),
            "{nothing}"
        );
    }
    // typed from the package: a liqueur says % vol and sugar, not its energy
    let own = GroceryDraft {
        name: "melonlikör".into(),
        category: "drink".into(),
        sugars: Some(22.9),
        alcohol_vol: Some(20.0),
        ..k.app.own_product_draft("96385074").unwrap()
    };
    let id = k.app.save_grocery(&own).unwrap();
    let d = k.app.grocery_draft(Some(&id)).unwrap();
    assert_eq!((d.kcal, d.alcohol_vol), (Some(202.0), Some(20.0)));
    // without energy, or anything to work it out from
    let none = GroceryDraft {
        name: "x".into(),
        fat: Some(2.0),
        ..k.app.own_product_draft("4006381333931").unwrap()
    };
    assert!(k.app.save_grocery(&none).is_err());
}

#[test]
fn reads_a_search_by_name() {
    let hits = library::product_hits(&json!({ "hits": [
        { "code": "7310865004703", "product_name": "Mellanmjölk", "brands": ["xx:arla-ko"], "quantity": "1 l", "nutriments": { "energy-kcal_100g": 46 } },
        { "code": "7310865004703" }, { "product_name": "utan kod" }
    ]}).to_string());
    assert_eq!(hits.len(), 1);
    assert_eq!(
        (hits[0].name.as_str(), hits[0].size.as_str(), hits[0].kcal),
        ("Arla Ko Mellanmjölk", "1 l", Some(46.0))
    );
    assert!(library::product_hits("nej").is_empty());
}

fn log_quick(app: &mut App, day: &str, title: &str, kcal: f64) -> Id {
    let e = NewEntry {
        kind: "quick".into(),
        id: None,
        amount: 0.0,
        unit: None,
        title: title.into(),
        kcal: Some(kcal),
        protein: Some(20.0),
        carbs: None,
        fat: None,
        tag: None,
        picks: None,
    };
    app.add_entry(day, "lunch", &e).unwrap()
}

fn goal(app: &mut App, kcal: f64, tracking: &str) {
    let mut p = app.profile(DAY).unwrap();
    (p.kcal, p.tracking, p.goal_weight) = (Some(kcal), tracking.into(), Some(78.0));
    app.save_profile(&p).unwrap();
}

#[test]
fn a_months_dots() {
    let mut k = kitchen();
    log_quick(&mut k.app, "2026-12-01", "a", 1500.0);
    log_quick(&mut k.app, "2026-12-01", "b", 600.0);
    log_quick(&mut k.app, "2026-12-02", "a", 1500.0);
    let gone = log_quick(&mut k.app, "2026-12-03", "a", 1500.0);
    k.app.delete_entry(&gone).unwrap();
    let dots = |app: &mut App| {
        let c = app.calendar("2026-12", DAY).unwrap();
        // whole weeks: 30 November to 3 January
        assert_eq!(
            (c.days.len(), c.days[0].day.as_str(), c.days[0].in_month),
            (35, "2026-11-30", false)
        );
        assert!(c.days[1].in_month);
        let dots: Vec<_> = c.days[1..4]
            .iter()
            .map(|d| d.dot.clone().unwrap_or_default())
            .collect();
        (dots.join(" "), c.goal)
    };
    assert_eq!(dots(&mut k.app), ("logged logged ".into(), None));
    goal(&mut k.app, 2000.0, "kcal");
    assert_eq!(dots(&mut k.app), ("over within ".into(), Some(2000.0)));
    goal(&mut k.app, 2000.0, "points");
    assert!(dots(&mut k.app).1.is_some_and(|b| b > 0.0 && b < 200.0));
    // by Balans the calendar says what each day's page says
    goal(&mut k.app, 2000.0, "balance");
    let score = k.app.day("2026-12-02").unwrap().balance.unwrap().score;
    let trend = k
        .app
        .balance_trend("2026-12-01", "2026-12-03", DAY)
        .unwrap();
    assert_eq!(trend.days[1].value, Some(score));
    assert_eq!((trend.days[2].value, trend.days[2].smooth), (None, None));
    let want = if score >= 70.0 {
        "within"
    } else if score >= 40.0 {
        "mid"
    } else {
        "over"
    };
    assert_eq!(dots(&mut k.app).0.split(' ').nth(1), Some(want));
    assert!(k.app.calendar("december", DAY).is_err());
}

#[test]
fn four_weeks_of_trends() {
    let mut k = kitchen();
    goal(&mut k.app, 2000.0, "kcal");
    // 28 days to today: 1 900 on weekdays, 2 300 on weekends, 0,1 kg down each day
    let from = add_days(DAY, -27);
    for i in 0..28 {
        let d = add_days(&from, i);
        let weekend = days_between("2026-11-28", &d).rem_euclid(7) < 2; // a Saturday
        log_quick(
            &mut k.app,
            &d,
            "Dagens",
            if weekend { 2300.0 } else { 1900.0 },
        );
        k.app.set_weight(&d, Some(82.7 - 0.1 * i as f64)).unwrap();
    }
    let t = k.app.trends(&from, DAY, DAY).unwrap();
    assert_eq!(
        (t.streak, t.best_streak, t.days, t.logged, t.longest),
        (28, 28, 28, 28, 28)
    );
    assert_eq!(
        (t.weekly, t.energy.len(), t.within_goal),
        (false, 28, Some(20))
    );
    assert_eq!(t.kcal.map(f64::round), Some(2014.0));
    assert_eq!(t.weekend.map(f64::round), Some(400.0));
    assert_eq!((t.weekdays[0], t.weekdays[6]), (Some(1900.0), Some(2300.0)));
    let w = k.app.body(&from, DAY, DAY).unwrap().weight.unwrap();
    assert_eq!((w.kg, w.highest, w.lowest), (80.0, 82.7, 80.0));
    assert!(
        w.trend > w.kg && w.rate.unwrap() < -0.3,
        "{} {:?}",
        w.trend,
        w.rate
    );
    assert!(w.weeks_left.is_some() && w.goal_day.is_some_and(|d| d.as_str() > DAY));
    assert!(w.way.is_some_and(|w| w.done > 0.0 && w.share < 1.0));
    let b = t.burn.unwrap();
    assert!(b.burned > b.eaten + 300.0 && b.weeks.len() == 3 && b.half == 0);
    // a body known: weighed against the formula, and half logged days left out
    let p = known(&mut k.app);
    log_quick(&mut k.app, &add_days(DAY, -30), "Fika", 300.0);
    let b = k
        .app
        .trends(&add_days(DAY, -31), DAY, DAY)
        .unwrap()
        .burn
        .unwrap();
    let formula = p.burn.unwrap();
    assert!(b.burned > formula && b.burned < formula + 400.0);
    assert_eq!((b.eaten.round(), b.half), (2014.0, 1));

    // a week: no weekdays; a year: a column a week; nonsense is refused
    assert!(
        k.app
            .trends(&add_days(DAY, -6), DAY, DAY)
            .unwrap()
            .weekdays
            .is_empty()
    );
    let year = k.app.trends(&add_days(DAY, -364), DAY, DAY).unwrap();
    assert!(year.weekly && (52..=54).contains(&year.energy.len()));
    assert!(k.app.trends(DAY, &from, DAY).is_err());
    assert!(k.app.trends("2020-01-01", DAY, DAY).is_err());
    // nothing at all
    let mut empty = kitchen();
    let t = empty.app.trends(&from, DAY, DAY).unwrap();
    assert!(t.kcal.is_none() && t.burn.is_none() && t.macros.is_empty());
}

/// A grown man of 180 cm, whose goals are worked out.
fn known(app: &mut App) -> ProfileView {
    let p = ProfileView {
        sex: Some("male".into()),
        height: Some(180.0),
        birth_date: Some("1991-04-02".into()),
        auto: true,
        ..app.profile(DAY).unwrap()
    };
    app.save_profile(&p).unwrap();
    app.profile(DAY).unwrap()
}

fn value(key: &str, value: Option<f64>) -> BodyValue {
    BodyValue {
        key: key.into(),
        value,
    }
}

#[test]
fn goals_for_the_body() {
    let mut k = kitchen();
    let a = &mut k.app;
    known(a);
    let mut p = a.profile(DAY).unwrap();
    assert!(p.age.is_some_and(|y| y > 0));
    assert_eq!((p.goal_body_fat, p.goal_waist), (None, None));
    (p.goal_body_fat, p.goal_waist) = (Some(15.0), Some(84.0));
    a.save_profile(&p).unwrap();
    a.follow(&["waist".into(), "fat".into(), "neck".into()])
        .unwrap();
    let from = add_days(DAY, -6);
    let b = a.body(&from, DAY, DAY).unwrap();
    // a weight from before the days shown is still what one weighs
    a.save_body(&add_days(DAY, -40), Some(81.0), &[]).unwrap();
    let b2 = a.body(&from, &from, DAY).unwrap();
    assert!(b2.weight.is_none());
    assert_eq!(b2.last_weight.map(|w| w.kg), Some(81.0));
    let goals = |b: &BodyView| -> Vec<(String, Option<f64>)> {
        let m = b.measures.iter().map(|m| (m.key.clone(), m.goal));
        m.chain(b.worked.iter().map(|w| (w.key.clone(), w.goal)))
            .filter(|g| g.1.is_some())
            .collect()
    };
    // the same goal, whether a scale says it or it is worked out
    assert_eq!(
        goals(&b),
        [
            ("waist".to_string(), Some(84.0)),
            ("fat".to_string(), Some(15.0)),
            ("body_fat".to_string(), Some(15.0)),
        ]
    );
    assert_eq!(
        a.measure_history("waist", &from, DAY).unwrap().goal,
        Some(84.0)
    );
    assert_eq!(a.measure_history("neck", &from, DAY).unwrap().goal, None);
    p.goal_body_fat = Some(90.0);
    assert!(a.save_profile(&p).is_err());
    (p.goal_body_fat, p.goal_waist) = (None, None);
    a.save_profile(&p).unwrap();
    assert!(goals(&a.body(&from, DAY, DAY).unwrap()).is_empty());
}

#[test]
fn what_is_measured_and_what_it_comes_to() {
    let mut k = kitchen();
    let a = &mut k.app;
    let from = add_days(DAY, -89);
    // the waist is followed until something else is chosen; nothing is known yet
    let b = a.body(&from, DAY, DAY).unwrap();
    assert!(b.weight.is_none() && b.since.is_none() && b.measures.len() == 1);
    assert_eq!(
        (b.measures[0].key.as_str(), b.measures[0].value),
        ("waist", None)
    );
    let needs = |b: &BodyView| {
        b.worked
            .iter()
            .map(|w| w.needs.join(" "))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        needs(&b),
        [
            "height waist",
            "sex height waist neck",
            "sex height birth_date waist thigh"
        ]
    );
    known(a);
    a.follow(&["thigh".into(), "waist".into(), "neck".into()])
        .unwrap();
    assert_eq!(a.profile(DAY).unwrap().measures, ["waist", "neck", "thigh"]);
    assert!(a.follow(&["ears".into()]).is_err());
    // saving the profile keeps the choice
    let p = a.profile(DAY).unwrap();
    a.save_profile(&p).unwrap();
    assert_eq!(a.profile(DAY).unwrap().measures.len(), 3);

    let old = add_days(DAY, -60);
    a.save_body(
        &old,
        Some(80.6),
        &[value("waist", Some(90.0)), value("neck", Some(38.0))],
    )
    .unwrap();
    a.save_body(
        DAY,
        None,
        &[value("waist", Some(88.04)), value("thigh", Some(56.0))],
    )
    .unwrap();
    let b = a.body(&from, DAY, DAY).unwrap();
    assert_eq!(b.since.as_deref(), Some(old.as_str()));
    assert_eq!(b.weight.as_ref().map(|w| w.kg), Some(80.6));
    let waist = &b.measures[0];
    assert_eq!((waist.value, waist.day.as_deref()), (Some(88.0), Some(DAY)));
    assert_eq!(
        waist.change.as_ref().map(|c| (c.by, c.since.as_str())),
        Some((-2.0, old.as_str()))
    );
    assert_eq!(b.measures[1].change, None); // once is no change
    // the neck from before counts today too; the thigh is only measured now
    let [height, fat, visceral] = &b.worked[..] else {
        panic!()
    };
    assert_eq!(
        (height.level.as_deref(), needs(&b).concat()),
        (Some("good"), String::new())
    );
    assert!((fat.value.unwrap() - 18.4).abs() < 0.05 && fat.change.as_ref().unwrap().by < 0.0);
    assert!((visceral.value.unwrap() - 109.0).abs() < 1.5 && visceral.level.is_none());
    assert_eq!(visceral.change, None);

    // the curve of each: by day, or by week for years
    let h = a.measure_history("waist", &from, DAY).unwrap();
    assert_eq!(
        (h.days.len(), h.weekly, h.times.len(), h.lowest),
        (90, false, 2, Some(88.0))
    );
    assert_eq!(h.times[0].day, DAY);
    let h = a.measure_history("body_fat", "2024-01-01", DAY).unwrap();
    assert!(h.weekly && h.days.len() < 160 && h.times.len() == 2 && h.unit == "%");
    assert_eq!(
        a.measure_history("weight", &from, DAY).unwrap().times.len(),
        1
    );
    assert!(a.measure_history("ears", &from, DAY).is_err());

    // the form for a day: what there is, and what there was before
    let f = a.body_form(DAY).unwrap();
    assert_eq!((f.weight, f.weight_last.map(|w| w.kg)), (None, Some(80.6)));
    let keys: Vec<_> = f.fields.iter().map(|x| (x.key.as_str(), x.value)).collect();
    assert_eq!(
        keys,
        [("waist", Some(88.0)), ("neck", None), ("thigh", Some(56.0))]
    );
    assert_eq!(f.fields[0].last.as_ref().map(|l| l.value), Some(90.0));
    // one left out still shows for a day that has it; left empty it is gone
    a.follow(&["waist".into()]).unwrap();
    assert_eq!(a.body_form(DAY).unwrap().fields.len(), 2);
    a.save_body(DAY, None, &[value("waist", None)]).unwrap();
    assert_eq!(a.day(DAY).unwrap().measured.len(), 1);
    // nonsense saves nothing at all
    assert!(
        a.save_body(DAY, Some(79.0), &[value("waist", Some(8.0))])
            .is_err()
    );
    assert!(a.save_body(DAY, Some(900.0), &[]).is_err());
    assert!(a.day(DAY).unwrap().weight.unwrap().day == old);

    // a child: nothing is worked out from formulas for adults
    let mut p = a.profile(DAY).unwrap();
    p.birth_date = Some("2014-04-02".into());
    a.save_profile(&p).unwrap();
    assert!(a.body(&from, DAY, DAY).unwrap().worked.is_empty());
}

#[test]
fn where_it_came_from() {
    let mut k = kitchen();
    for (day, title) in [
        (DAY, "Bulle"),
        ("2026-12-21", "bulle"),
        ("2026-12-01", "Bulle"),
    ] {
        log_quick(&mut k.app, day, title, 300.0);
    }
    let pancakes = k.pancakes.clone();
    let e = NewEntry {
        kind: "recipe".into(),
        id: Some(pancakes.clone()),
        amount: 1.0,
        unit: None,
        title: String::new(),
        kcal: None,
        protein: None,
        carbs: None,
        fat: None,
        tag: None,
        picks: None,
    };
    k.app.add_entry(DAY, "dinner", &e).unwrap();
    let s = k.app.trend_sources("kcal", "2026-12-20", DAY).unwrap();
    let bun = s.top.iter().find(|r| r.kind == "quick").unwrap();
    assert_eq!(
        (bun.times, bun.amount.as_str(), bun.id.clone()),
        (2, "600 kcal", None)
    );
    assert!(
        s.top
            .iter()
            .any(|r| r.id.as_ref() == Some(&pancakes) && r.title == "Pannkakor")
    );
    assert!((s.top.iter().map(|r| r.share).sum::<f64>() - 1.0).abs() < 1e-9);
    // a recipe since taken away is still counted, by the name it had
    k.app.delete_recipe(&pancakes).unwrap();
    let s = k.app.trend_sources("kcal", "2026-12-20", DAY).unwrap();
    let r = s.top.iter().find(|r| r.kind == "recipe").unwrap();
    assert_eq!((r.title.as_str(), r.id.clone()), ("Pannkakor", None));
    assert!(k.app.trend_sources("x' OR 1", DAY, DAY).is_err());
}

// ---------------------------------------------------------------- collections

fn dish(app: &mut App, title: &str, tag: &str) -> Id {
    app.save_recipe(&RecipeDraft {
        id: None,
        title: title.into(),
        description: String::new(),
        servings: "4".into(),
        yield_unit: "portion".into(),
        minutes: None,
        tags: vec![tag.into()],
        ingredients: "4 dl mjölk".into(),
        lines: None,
        method: String::new(),
        tools: vec![],
        photos: vec![],
    })
    .unwrap()
}

/// "måndag: Pannkakor ×4, Takeaway" for each day with something.
fn planned(app: &mut App, id: &str) -> Vec<String> {
    app.collection(id, DAY)
        .unwrap()
        .days
        .iter()
        .filter(|d| !d.items.is_empty())
        .map(|d| {
            let items: Vec<&str> = d.items.iter().map(|i| i.title.as_str()).collect();
            format!("{}: {}", d.weekday.unwrap_or(0), items.join(", "))
        })
        .collect()
}

#[test]
fn a_collection_keeps_its_order_and_takes_the_newest_first() {
    let mut k = kitchen();
    let soup = dish(&mut k.app, "Soppa", "Middag");
    let pie = dish(&mut k.app, "Paj", "Middag");
    let c = k
        .app
        .save_collection(None, " Helg ", false, Some("2026-W52"))
        .unwrap();
    assert!(!k.app.recipe(&soup, None, None).unwrap().saved);
    let mut add = |r: &str| {
        k.app
            .add_to_collection(&c, Some(r), "", Some(3), None)
            .unwrap()
    };
    let (p, s, y) = (add(&k.pancakes.clone()), add(&soup), add(&pie));
    let v = k.app.collection(&c, DAY).unwrap();
    assert_eq!(
        (v.name.as_str(), v.by_day, v.week, v.days.len()),
        ("Helg", false, None, 1)
    );
    assert_eq!(planned(&mut k.app, &c), ["0: Paj, Soppa, Pannkakor"]);
    assert!(k.app.recipe(&soup, None, None).unwrap().saved);
    // between, first, last
    k.app.move_collection_item(&p, None, Some(&s)).unwrap();
    assert_eq!(planned(&mut k.app, &c), ["0: Paj, Pannkakor, Soppa"]);
    k.app.move_collection_item(&s, None, Some(&y)).unwrap();
    assert_eq!(planned(&mut k.app, &c), ["0: Soppa, Paj, Pannkakor"]);
    k.app.move_collection_item(&s, None, None).unwrap();
    assert_eq!(planned(&mut k.app, &c), ["0: Paj, Pannkakor, Soppa"]);
    // out of room between two: still lands where it was put
    for _ in 0..60 {
        k.app.move_collection_item(&s, None, Some(&p)).unwrap();
        assert_eq!(planned(&mut k.app, &c), ["0: Paj, Soppa, Pannkakor"]);
        k.app.move_collection_item(&p, None, Some(&s)).unwrap();
        assert_eq!(planned(&mut k.app, &c), ["0: Paj, Pannkakor, Soppa"]);
    }
    k.app.remove_from_collection(&c, &pie).unwrap();
    let gone = k.app.take_away("collection_item", &s).unwrap();
    assert_eq!(planned(&mut k.app, &c), ["0: Pannkakor"]);
    k.app.undo(gone).unwrap();
    assert_eq!(planned(&mut k.app, &c), ["0: Pannkakor, Soppa"]);
    // a deleted recipe leaves its name; a deleted collection saves nothing
    let pancakes = k.pancakes.clone();
    k.app.delete_recipe(&pancakes).unwrap();
    let v = k.app.collection(&c, DAY).unwrap();
    assert_eq!(
        (
            v.days[0].items[0].title.as_str(),
            &v.days[0].items[0].recipe_id
        ),
        ("Pannkakor", &None)
    );
    k.app.delete_collection(&c).unwrap();
    assert!(!k.app.recipe(&soup, None, None).unwrap().saved);
    assert!(k.app.collection(&c, DAY).is_err());
}

#[test]
fn a_weekly_menu_has_days_dates_and_servings() {
    let mut k = kitchen(); // DAY is a Tuesday in week 52
    let pancakes = k.pancakes.clone();
    let m = k
        .app
        .save_collection(None, "Vecka 52", true, Some("2026-W52"))
        .unwrap();
    let mut add = |r: Option<&str>, t: &str, d: Option<i64>, n: Option<f64>| {
        k.app.add_to_collection(&m, r, t, d, n)
    };
    let mon = add(Some(&pancakes), "", Some(1), None).unwrap();
    add(None, " Takeaway ", Some(5), None).unwrap();
    let fri = add(Some(&pancakes), "", Some(5), Some(8.0)).unwrap();
    assert!(add(None, " ", Some(1), None).is_err());
    assert!(add(None, "x", Some(8), None).is_err());
    assert!(add(Some(&pancakes), "", None, Some(0.0)).is_err());
    assert_eq!(
        planned(&mut k.app, &m),
        ["1: Pannkakor", "5: Takeaway, Pannkakor"]
    );
    let v = k.app.collection(&m, DAY).unwrap();
    assert_eq!(
        (v.week_number, v.days.len(), v.empty_days, v.next_day),
        (Some(52), 8, 5, Some(2))
    );
    assert_eq!(v.days[1].date.as_deref(), Some("2026-12-21"));
    assert!(v.days[1].past && v.days[2].today && !v.days[2].past);
    let f = &v.days[5].items[1];
    assert_eq!(
        (f.servings, f.own_servings, f.servings_label.as_str()),
        (8.0, Some(8.0), "portioner")
    );
    let f = &v.days[1].items[0];
    assert_eq!(
        (f.servings, f.own_servings, f.kcal),
        (4.0, None, Some(178.0))
    );
    // to another day, in front of what is there
    let first = v.days[5].items[0].id.clone();
    k.app
        .move_collection_item(&mon, Some(5), Some(&first))
        .unwrap();
    k.app.move_collection_item(&fri, None, None).unwrap();
    assert_eq!(
        planned(&mut k.app, &m),
        ["0: Pannkakor", "5: Pannkakor, Takeaway"]
    );
    k.app.set_item_servings(&fri, None).unwrap();
    assert!(k.app.set_item_servings(&fri, Some(f64::NAN)).is_err());
    assert!(
        k.app
            .save_collection(Some(&m), "Vecka 52", true, Some("2026-W60"))
            .is_err()
    );
    // no longer by day: one list, and the days come back with it
    k.app
        .save_collection(Some(&m), "Vecka 52", false, None)
        .unwrap();
    assert_eq!(k.app.collection(&m, DAY).unwrap().days.len(), 1);
}

#[test]
fn collections_are_grouped_by_when_they_are_for() {
    let mut k = kitchen();
    let mut make =
        |n: &str, w: Option<&str>| k.app.save_collection(None, n, w.is_some(), w).unwrap();
    make("Vecka 50", Some("2026-W50"));
    make("Vecka 51", Some("2026-W51"));
    make("Vecka 53", Some("2026-W53"));
    let now = make("Vecka 52", Some("2026-W52"));
    make("Älskade", None);
    make("Bakning", None);
    let pancakes = k.pancakes.clone();
    for _ in 0..2 {
        k.app
            .add_to_collection(&now, Some(&pancakes), "", None, None)
            .unwrap();
    }
    let all = k.app.collections(DAY, Some(&pancakes)).unwrap();
    let show: Vec<String> = all
        .iter()
        .map(|c| format!("{} {} {}", c.group, c.name, c.has))
        .collect();
    assert_eq!(
        show,
        [
            "menu Vecka 52 2",
            "menu Vecka 53 0",
            "other Bakning 0",
            "other Älskade 0",
            "past Vecka 51 0",
            "past Vecka 50 0"
        ]
    );
    assert!(all[0].this_week && !all[1].this_week);
    let w = k.app.week_choices(DAY, Some("2025-W10")).unwrap();
    assert_eq!(
        (w[0].week.as_str(), w[0].from.as_str(), w[0].to.as_str()),
        ("2025-W10", "2025-03-03", "2025-03-09")
    );
    // 52 and 53 have a menu
    assert_eq!(w.iter().find(|w| w.suggested).unwrap().week, "2027-W01");
}

#[test]
fn a_whole_menu_goes_on_a_shopping_list() {
    let mut k = kitchen();
    let soup = dish(&mut k.app, "Soppa", "Middag"); // 4 dl milk for 4
    let pancakes = k.pancakes.clone();
    let m = k.app.save_collection(None, "Vecka 52", true, None).unwrap();
    k.app
        .add_to_collection(&m, Some(&soup), "", Some(1), Some(2.0))
        .unwrap();
    k.app
        .add_to_collection(&m, Some(&pancakes), "", Some(2), None)
        .unwrap();
    k.app
        .add_to_collection(&m, None, "Takeaway", Some(3), None)
        .unwrap();
    let list = k.app.save_list(None, "Veckan").unwrap();
    assert_eq!(k.app.add_collection_to_list(&list, &m).unwrap(), 2);
    let l = k.app.list(&list).unwrap();
    let milk = l
        .sections
        .iter()
        .flat_map(|s| &s.items)
        .find(|i| i.name == "Mjölk")
        .unwrap();
    assert_eq!(milk.amount, "8 dl");
    assert_eq!(
        l.choices
            .iter()
            .map(|c| c.recipe.as_str())
            .collect::<Vec<_>>(),
        ["Pannkakor"]
    );
}

#[test]
fn suggests_for_the_days_left_without_repeating() {
    let mut k = kitchen();
    for i in 0..4 {
        dish(&mut k.app, &format!("Rätt {i}"), "Middag");
    }
    dish(&mut k.app, "Kaka", "Bakning");
    dish(&mut k.app, "Drink", "Drinkar");
    let pancakes = k.pancakes.clone();
    let m = k
        .app
        .save_collection(None, "Vecka 52", true, Some("2026-W52"))
        .unwrap();
    k.app
        .add_to_collection(&m, Some(&pancakes), "", Some(3), None)
        .unwrap();
    // Tuesday and Thursday–Sunday are left, and four other dinners
    let mut got = k.app.suggest_dishes(&m, None, DAY).unwrap();
    got.sort();
    assert_eq!(got, ["Rätt 0", "Rätt 1", "Rätt 2", "Rätt 3"]);
    let days: Vec<i64> = k
        .app
        .collection(&m, DAY)
        .unwrap()
        .days
        .iter()
        .filter(|d| !d.items.is_empty())
        .filter_map(|d| d.weekday)
        .collect();
    assert_eq!(days, [2, 3, 4, 5, 6]);
    assert!(k.app.suggest_dishes(&m, Some(7), DAY).unwrap().is_empty());
    let plain = k.app.save_collection(None, "Helg", false, None).unwrap();
    assert!(k.app.suggest_dishes(&plain, None, DAY).is_err());
}

// ------------------------------------------------------------ what a recipe is made with

struct Stove {
    k: Kitchen,
    oil: Id,
    egg: Id,
    /// For 4: 6 dl mjölk, 50 g smör eller 2 msk rapsolja, salt.
    r: Id,
}

/// The kitchen with oil (that has values) as the alternative to butter, and eggs.
fn stove() -> Stove {
    let mut k = kitchen();
    let mut food = |name: &str, kcal: f64, unit: &str, grams: f64| {
        let s = &mut k.app.store;
        let id = s
            .insert(
                "grocery",
                &[
                    ("name", json!(name)),
                    ("nutrition", json!({ "kcal": kcal })),
                    ("nutrition_source", json!("lmv")),
                    ("shop_section", json!("Skafferi")),
                ],
            )
            .unwrap();
        s.write(
            "grocery_unit",
            &format!("{id}/{unit}"),
            &[
                ("grocery_id", json!(id)),
                ("unit", json!(unit)),
                ("grams", json!(grams)),
            ],
        )
        .unwrap();
        id
    };
    let oil = food("Rapsolja", 900.0, "dl", 90.0);
    let egg = food("Ägg", 140.0, "st", 60.0);
    let r = k
        .app
        .save_recipe(&RecipeDraft {
            id: None,
            title: "Crêpes".into(),
            description: String::new(),
            servings: "4".into(),
            yield_unit: "portion".into(),
            minutes: None,
            tags: vec![],
            ingredients: "6 dl mjölk\n50 g smör\neller 2 msk rapsolja\nSalt".into(),
            lines: None,
            method: String::new(),
            tools: vec![],
            photos: vec![],
        })
        .unwrap();
    Stove { k, oil, egg, r }
}

fn picks(p: &Option<String>) -> Option<&str> {
    p.as_deref()
}

#[test]
fn picking_an_alternative_and_a_kind_changes_the_recipes_page() {
    let Stove { mut k, r, .. } = stove();
    let v = k.app.recipe(&r, None, None).unwrap();
    assert_eq!(v.kcal, Some(178.0)); // (360 + 350) / 4 = 177.5
    let l = &v.ingredients[0].lines;
    assert_eq!(
        l.iter()
            .map(|l| (l.at, l.choices, l.used))
            .collect::<Vec<_>>(),
        [
            (0, true, true),
            (1, true, true),
            (1, false, false),
            (3, false, true)
        ]
    );
    let d = k
        .app
        .line_draft("recipe", &r, 4.0, None, Some(1), None)
        .unwrap();
    let names: Vec<_> = d
        .alternatives
        .iter()
        .map(|c| (&*c.name, c.selected))
        .collect();
    assert_eq!(names, [("Smör", true), ("Rapsolja", false)]);
    let p = k
        .app
        .pick_line("recipe", &r, None, 1, &d.alternatives[1].key)
        .unwrap();
    let v = k.app.recipe(&r, None, picks(&p)).unwrap();
    assert_eq!(v.kcal, Some(151.0)); // 27 g oil = 243; (360 + 243) / 4 = 150.75
    assert!(!v.ingredients[0].lines[1].used && v.ingredients[0].lines[2].used);

    let light = format!("kind:{}", k.light);
    let p = k.app.pick_line("recipe", &r, picks(&p), 0, &light).unwrap();
    let v = k.app.recipe(&r, None, picks(&p)).unwrap();
    assert_eq!(v.kcal, Some(121.0)); // (240 + 243) / 4
    assert_eq!(v.ingredients[0].lines[0].kind.as_deref(), Some("Lättmjölk"));

    // not a kind of milk, not an alternative to it
    assert!(
        k.app
            .pick_line("recipe", &r, None, 0, &format!("kind:{}", k.salt))
            .is_err()
    );
    assert!(k.app.pick_line("recipe", &r, None, 0, "alt:2").is_err());
    assert!(k.app.recipe(&r, None, Some("{")).is_err());
}

#[test]
fn a_usual_kind_can_be_set_and_picked_away_from() {
    let Stove { mut k, r, .. } = stove();
    let (milk, light) = (k.milk.clone(), k.light.clone());
    assert!(k.app.set_usual_kind(&milk, Some(&k.salt.clone())).is_err());
    assert!(k.app.set_usual_kind(&milk, Some(&milk)).is_err());
    k.app.set_usual_kind(&milk, Some(&light)).unwrap();
    assert_eq!(k.app.grocery(&milk).unwrap().usual, Some(light));
    assert_eq!(k.app.recipe(&r, None, None).unwrap().kcal, Some(148.0));
    // this time the ordinary one
    let p = k
        .app
        .pick_line("recipe", &r, None, 0, &format!("kind:{milk}"))
        .unwrap();
    assert_eq!(k.app.recipe(&r, None, picks(&p)).unwrap().kcal, Some(178.0));
    k.app.set_usual_kind(&milk, None).unwrap();
    assert_eq!(k.app.grocery(&milk).unwrap().usual, None);
    assert_eq!(k.app.recipe(&r, None, None).unwrap().kcal, Some(178.0));
}

#[test]
fn changes_ingredients_for_one_entry_only() {
    let Stove { mut k, oil, egg, r } = stove();
    // two of four portions: half of everything
    let l = k.app.entry_lines("recipe", &r, 2.0, None).unwrap();
    assert!(!l.changed);
    let rows: Vec<_> = l
        .lines
        .iter()
        .map(|l| (l.at, &*l.name, &*l.amount, l.kcal.map(f64::round)))
        .collect();
    assert_eq!(
        rows[..2],
        [
            (0, "Mjölk", "3 dl · 300 g", Some(180.0)),
            (1, "Smör", "25 g", Some(175.0)),
        ]
    );

    // more milk, no butter, an egg
    let p = k
        .app
        .set_line("recipe", &r, 2.0, None, Some(0), &k.milk.clone(), 4.0, "dl")
        .unwrap();
    let p = k.app.drop_line("recipe", &r, picks(&p), 1).unwrap();
    let p = k
        .app
        .set_line("recipe", &r, 2.0, picks(&p), None, &egg, 1.0, "st")
        .unwrap();
    let l = k.app.entry_lines("recipe", &r, 2.0, picks(&p)).unwrap();
    assert!(l.changed);
    let rows: Vec<_> = l
        .lines
        .iter()
        .map(|l| (&*l.name, &*l.amount, l.kcal.map(f64::round), &*l.status))
        .collect();
    assert_eq!(rows[0], ("Mjölk", "4 dl · 400 g", Some(240.0), ""));
    assert_eq!(rows[1], ("Smör", "", None, "removed"));
    assert_eq!(rows[3], ("Ägg", "1 st · 60 g", Some(84.0), ""));
    let added = l.lines[3].at;

    let e = NewEntry {
        picks: p.clone(),
        ..eat("recipe", &r, 2.0, None)
    };
    assert_eq!(k.app.preview_entry(&e).unwrap().kcal, Some(324.0));
    let id = k.app.add_entry(DAY, "dinner", &e).unwrap();
    let logged = |k: &mut Kitchen| {
        let d = k.app.day(DAY).unwrap();
        let e = d
            .meals
            .into_iter()
            .flat_map(|m| m.entries)
            .find(|e| e.id == id)
            .unwrap();
        (e.kcal, e.changed, e.picks)
    };
    assert_eq!(logged(&mut k), (Some(324.0), true, p.clone()));
    // the recipe itself is as before
    assert_eq!(k.app.recipe(&r, None, None).unwrap().kcal, Some(178.0));

    // only the amount: the frozen values are scaled, the changes stay
    k.app
        .update_entry(&id, "dinner", &NewEntry { amount: 1.0, ..e })
        .unwrap();
    assert_eq!(logged(&mut k), (Some(162.0), true, p.clone()));

    // the added egg away, everything back: counted as the recipe is
    let one = k.app.drop_line("recipe", &r, picks(&p), added).unwrap();
    assert_eq!(
        k.app
            .entry_lines("recipe", &r, 1.0, picks(&one))
            .unwrap()
            .lines
            .len(),
        3
    );
    let none = k.app.reset_line(picks(&p), None).unwrap();
    assert_eq!(none, None);
    k.app
        .update_entry(&id, "dinner", &eat("recipe", &r, 1.0, None))
        .unwrap();
    assert_eq!(logged(&mut k), (Some(178.0), false, None));

    assert!(
        k.app
            .set_line("recipe", &r, 0.0, None, Some(0), &oil, 1.0, "g")
            .is_err()
    );
    assert!(
        k.app
            .set_line("recipe", &r, 1.0, None, Some(0), &oil, -1.0, "g")
            .is_err()
    );
    assert!(
        k.app
            .set_line("recipe", &r, 1.0, None, Some(0), &oil, 1.0, "st")
            .is_err()
    );
    assert!(
        k.app
            .set_line("recipe", &r, 1.0, None, Some(77), &oil, 1.0, "g")
            .is_err()
    );
    assert!(k.app.drop_line("recipe", &r, None, added).is_err());
}

#[test]
fn a_line_is_changed_in_its_own_unit_and_swapped_by_weight() {
    let Stove { mut k, oil, egg, r } = stove();
    let milk = k.milk.clone();
    let d = k
        .app
        .line_draft("recipe", &r, 2.0, None, Some(0), None)
        .unwrap();
    assert_eq!((d.amount, &*d.unit), (Some(3.0), "dl"));
    assert!(!d.changed && d.kinds.len() == 2 && d.kinds[0].selected);
    // the same amount again is no change
    let same = k
        .app
        .set_line("recipe", &r, 2.0, None, Some(0), &milk, 300.0, "g")
        .unwrap();
    assert_eq!(same, None);
    // 0 leaves it out; the amount again brings it back
    let out = k
        .app
        .set_line("recipe", &r, 2.0, None, Some(0), &milk, 0.0, "dl")
        .unwrap();
    let d = k
        .app
        .line_draft("recipe", &r, 2.0, picks(&out), Some(0), None)
        .unwrap();
    assert!(d.removed && d.amount == Some(3.0));
    assert_eq!(k.app.reset_line(picks(&out), Some(0)).unwrap(), None);
    // oil for butter: the same 25 g; an egg for butter: 25 g too, not 25 eggs
    for other in [&oil, &egg] {
        let d = k
            .app
            .line_draft("recipe", &r, 2.0, None, Some(1), Some(other))
            .unwrap();
        assert_eq!((d.amount, &*d.unit), (Some(25.0), "g"));
        assert_eq!(d.grocery_id.as_ref(), Some(other));
    }
    // something new: one piece
    let d = k
        .app
        .line_draft("recipe", &r, 2.0, None, None, Some(&egg))
        .unwrap();
    assert_eq!((d.at, d.amount, &*d.unit), (None, Some(1.0), "st"));
    // a changed amount follows the kind picked afterwards
    let p = k
        .app
        .set_line("recipe", &r, 2.0, None, Some(0), &milk, 4.0, "dl")
        .unwrap();
    let light = format!("kind:{}", k.light);
    let p = k.app.pick_line("recipe", &r, picks(&p), 0, &light).unwrap();
    let l = k.app.entry_lines("recipe", &r, 2.0, picks(&p)).unwrap();
    assert_eq!(
        (&*l.lines[0].name, l.lines[0].kcal.map(f64::round)),
        ("Lättmjölk", Some(160.0))
    );
}

#[test]
fn a_dish_built_from_ingredients_can_be_changed_too() {
    let Stove { mut k, egg, .. } = stove();
    let s = &mut k.app.store;
    let place = s.insert("place", &[("name", json!("Caféet"))]).unwrap();
    let dish = s
        .insert(
            "dish",
            &[
                ("place_id", json!(place)),
                ("name", json!("Omelett")),
                ("nutrition", json!({ "kcal": 288 })),
                ("source", json!("built")),
                ("restaurant_extra", json!(1)),
            ],
        )
        .unwrap();
    s.insert(
        "dish_part",
        &[
            ("dish_id", json!(dish)),
            ("position", json!(0)),
            ("grocery_id", json!(egg)),
            ("quantity", json!(2)),
            ("unit", json!("st")),
            ("name", json!("ägg")),
        ],
    )
    .unwrap();
    assert!(k.app.log_options("dish", &dish).unwrap().has_lines);
    let l = k.app.entry_lines("dish", &dish, 1.0, None).unwrap();
    assert_eq!(l.lines[0].amount, "2 st · 120 g");
    let p = k
        .app
        .set_line("dish", &dish, 1.0, None, Some(0), &egg, 3.0, "st")
        .unwrap();
    let e = NewEntry {
        picks: p,
        ..eat("dish", &dish, 1.0, None)
    };
    // 3 × 84 and what a restaurant adds
    assert_eq!(k.app.preview_entry(&e).unwrap().kcal, Some(372.0));
    assert_eq!(
        k.app
            .preview_entry(&eat("dish", &dish, 1.0, None))
            .unwrap()
            .kcal,
        Some(288.0)
    );
    assert!(!k.app.log_options("grocery", &egg).unwrap().has_lines);
}

#[test]
fn what_was_picked_is_what_is_bought() {
    let Stove { mut k, r, .. } = stove();
    let names = |k: &mut Kitchen, p: Option<&str>| {
        let list = k.app.save_list(None, "Veckan").unwrap();
        k.app.add_recipe_to_list(&list, &r, 4.0, p).unwrap();
        let v = k.app.list(&list).unwrap();
        let items: Vec<String> = v
            .sections
            .iter()
            .flat_map(|s| s.items.iter().map(|i| i.name.clone()))
            .collect();
        (v.choices.len(), items)
    };
    assert_eq!(names(&mut k, None).0, 1);
    let p = k.app.pick_line("recipe", &r, None, 1, "alt:2").unwrap();
    let light = format!("kind:{}", k.light);
    let p = k.app.pick_line("recipe", &r, picks(&p), 0, &light).unwrap();
    let (asks, items) = names(&mut k, picks(&p));
    assert_eq!(asks, 0);
    assert!(items.contains(&"Rapsolja".to_string()) && items.contains(&"Lättmjölk".to_string()));
    assert!(!items.contains(&"Smör".to_string()) && !items.contains(&"Mjölk".to_string()));
}

// ------------------------------------------------------------ a recipe's photos

/// A picture of one colour, as the app hands it over.
fn pixels(rgba: [u8; 4], w: u32, h: u32) -> Vec<u8> {
    rgba.repeat((w * h) as usize)
}

fn files(dir: &Path) -> usize {
    std::fs::read_dir(dir).map_or(0, |d| d.count())
}

#[test]
fn photos_are_saved_with_the_recipe_and_only_then() {
    let mut k = kitchen();
    let blobs = k.app.blobs.clone();
    let drafts = blobs.with_file_name("drafts");
    let save = |k: &mut Kitchen, photos: Vec<DraftPhoto>| {
        let d = RecipeDraft {
            photos,
            ..k.app.recipe_draft(Some(&k.pancakes)).unwrap()
        };
        k.app.save_recipe(&d).unwrap();
        k.app.recipe_draft(Some(&k.pancakes)).unwrap().photos
    };
    let a = k
        .app
        .draft_photo(&pixels([200, 0, 0, 255], 40, 30), 40, 30)
        .unwrap();
    let b = k
        .app
        .draft_photo(&pixels([0, 200, 0, 255], 30, 40), 30, 40)
        .unwrap();
    assert_eq!((files(&drafts), files(&blobs)), (2, 0));
    let bytes = std::fs::read(a.path.as_ref().unwrap()).unwrap();
    assert!(bytes.starts_with(&[0xff, 0xd8, 0xff]));

    let v = save(&mut k, vec![a.clone(), b.clone()]);
    assert_eq!((v.len(), files(&blobs)), (2, 2));
    assert!(v[0].blob == a.blob && v[0].id.is_some() && v[0].path.is_some());

    // the other one as the cover, turned and cropped
    let crop = CropBox {
        x: 0.1,
        y: 0.2,
        w: 0.5,
        h: 0.6,
    };
    let v = save(
        &mut k,
        vec![
            DraftPhoto {
                quarter_turns: 5,
                crop: Some(crop),
                ..v[1].clone()
            },
            v[0].clone(),
        ],
    );
    let page = k.app.recipe(&k.pancakes, None, None).unwrap();
    assert_eq!(
        (page.photos[0].quarter_turns, page.photos[0].crop),
        (1, Some(crop))
    );
    let card = k.app.recipes("pannkakor").unwrap().remove(0).photo.unwrap();
    assert_eq!(
        (card.path, card.crop),
        (page.photos[0].path.clone(), Some(crop))
    );
    // saved again as it is: nothing to write
    let ops = |k: &Kitchen| k.app.store.ops_since(&Default::default()).unwrap().len();
    let n = ops(&k);
    let d = k.app.recipe_draft(Some(&k.pancakes)).unwrap();
    k.app.save_recipe(&d).unwrap();
    assert!(ops(&k) - n <= 1); // when it was changed

    // taken away: its file too, the other's stays
    let v = save(&mut k, vec![v[1].clone()]);
    assert_eq!((v.len(), files(&blobs)), (1, 1));
    assert_eq!(v[0].blob, a.blob);

    // the same photo in two recipes is one file, there until neither has it
    let other = k
        .app
        .save_recipe(&RecipeDraft {
            title: "Plättar".into(),
            photos: vec![a.clone()],
            ..k.app.recipe_draft(None).unwrap()
        })
        .unwrap();
    assert_eq!(files(&blobs), 1);
    save(&mut k, vec![]);
    assert_eq!(files(&blobs), 1);
    assert_eq!(k.app.recipe(&other, None, None).unwrap().photos.len(), 1);

    // what was picked but never saved is gone the next time
    k.app = App::open(&k._dir.0).unwrap();
    assert_eq!((files(&drafts), files(&blobs)), (0, 1));
    let d = RecipeDraft {
        photos: vec![b],
        ..k.app.recipe_draft(Some(&k.pancakes)).unwrap()
    };
    assert!(k.app.save_recipe(&d).is_err());
}

#[test]
fn a_photo_whose_file_is_elsewhere_survives_editing() {
    let mut k = kitchen();
    let hash = blake3::hash(b"on the phone").to_hex().to_string();
    k.app
        .store
        .insert(
            "recipe_image",
            &[
                ("recipe_id", json!(k.pancakes)),
                ("blob", json!(hash)),
                ("position", json!(0)),
                ("crop", json!("0,0,0.5,nonsense")),
            ],
        )
        .unwrap();
    let d = k.app.recipe_draft(Some(&k.pancakes)).unwrap();
    assert!(d.photos[0].path.is_none() && d.photos[0].crop.is_none());
    k.app.save_recipe(&d).unwrap();
    assert_eq!(
        k.app.recipe_draft(Some(&k.pancakes)).unwrap().photos.len(),
        1
    );
}

#[test]
fn what_is_no_picture_is_refused() {
    let k = kitchen();
    assert!(k.app.draft_photo(&[0; 10], 2, 2).is_err());
    assert!(k.app.draft_photo(&[], 0, 0).is_err());
    assert!(
        k.app
            .draft_photo(&pixels([0; 4], 3000, 1), 3000, 1)
            .is_err()
    );
}

// ------------------------------------------------------------ eating out

fn at(place: &str, name: &str, kcal: f64) -> DishDraft {
    DishDraft {
        id: None,
        place: place.into(),
        name: name.into(),
        source: "guess".into(),
        note: String::new(),
        kcal: Some(kcal),
        protein: None,
        fat: None,
        satfat: None,
        carbs: None,
        sugars: None,
        fiber: None,
        salt: None,
        restaurant_extra: true,
        parts: vec![],
    }
}

#[test]
fn places_and_dishes_are_added_changed_and_removed() {
    let mut k = kitchen();
    // the place is made with its first dish, and found again however it is written
    let pad = k
        .app
        .save_dish(&at(" Thai  Garden ", "Pad thai", 750.0))
        .unwrap();
    k.app
        .save_dish(&at("thai garden", "Massaman", 900.0))
        .unwrap();
    k.app
        .save_dish(&at("Årstakrogen", "Pannbiff", 800.0))
        .unwrap();
    let v = k.app.out("").unwrap();
    let names: Vec<_> = v.places.iter().map(|p| (&*p.name, p.dishes)).collect();
    assert_eq!(names, [("Thai Garden", 2), ("Årstakrogen", 1)]);
    assert!(v.lately.is_empty());
    let garden = v.places[0].id.clone();
    let p = k.app.place(&garden, "").unwrap();
    let names: Vec<_> = p.dishes.iter().map(|d| &*d.name).collect();
    assert_eq!(names, ["Massaman", "Pad thai"]);
    let p = k.app.place(&garden, "THAI").unwrap();
    assert_eq!((p.count, p.dishes.len()), (2, 1));
    assert_eq!(k.app.out("garden pad").unwrap().dishes[0].id, pad);

    let error = |r: Result<String>| r.unwrap_err().to_string();
    assert!(error(k.app.save_dish(&at("Thai Garden", "pad THAI", 1.0))).contains("name_taken"));
    assert!(error(k.app.save_dish(&at(" ", "Soppa", 1.0))).contains("place"));
    assert!(error(k.app.save_dish(&at("Max", "", 1.0))).contains("name"));
    assert!(error(k.app.save_dish(&at("Max", "Burgare", -1.0))).contains("values"));
    let none = DishDraft {
        kcal: None,
        ..at("Max", "Burgare", 1.0)
    };
    assert!(error(k.app.save_dish(&none)).contains("kcal"));
    assert!(error(k.app.save_place(None, "THAI garden", "")).contains("name_taken"));
    assert_eq!(k.app.out("").unwrap().places.len(), 2); // a refused dish makes no place

    // logged; then moved, renamed and removed: what was logged stays
    k.app
        .add_entry(DAY, "lunch", &eat("dish", &pad, 1.0, None))
        .unwrap();
    assert_eq!(k.app.out("").unwrap().lately[0].name, "Thai Garden");
    let d = DishDraft {
        place: "Årstakrogen".into(),
        salt: Some(3.0),
        ..k.app.dish_draft(Some(&pad), None).unwrap()
    };
    k.app.save_dish(&d).unwrap();
    let v = k.app.dish_view(&pad).unwrap();
    assert_eq!(
        (&*v.place, v.kcal, v.nutrition.map(|n| n.main.len())),
        ("Årstakrogen", Some(750.0), Some(1))
    );
    let gone = k.app.take_away("dish", &pad).unwrap();
    assert!(k.app.dish_view(&pad).is_err());
    k.app.undo(gone).unwrap();
    k.app
        .save_place(Some(&garden), "Thai Garden", "Bålsta")
        .unwrap();
    assert_eq!(k.app.place(&garden, "").unwrap().note, "Bålsta");
    k.app.delete_place(&v.place_id).unwrap();
    assert_eq!(k.app.out("").unwrap().places.len(), 1);
    assert!(k.app.out("pad").unwrap().dishes.is_empty());
    assert_eq!(k.app.day(DAY).unwrap().kcal, 750.0);
}

#[test]
fn a_dish_from_ingredients_follows_them() {
    let Stove { mut k, egg, r, .. } = stove();
    let mut two_eggs = k.app.part_draft(Some(&egg), None).unwrap();
    assert_eq!(
        (two_eggs.amount, two_eggs.unit.as_deref()),
        (1.0, Some("st"))
    );
    two_eggs.amount = 2.0;
    let crepe = k.app.part_draft(None, Some(&r)).unwrap();
    let d = DishDraft {
        source: "built".into(),
        kcal: None,
        parts: vec![two_eggs, crepe],
        ..at("Caféet", "Brunch", 0.0)
    };
    // 168 and a portion of crêpes 177.5, and what a restaurant adds
    let c = k.app.count_dish(&d).unwrap();
    assert_eq!(c.kcal.map(f64::round), Some(466.0));
    assert_eq!(
        (&*c.parts[0].amount, &*c.parts[1].amount),
        ("2 st", "1 portion")
    );
    let id = k.app.save_dish(&d).unwrap();
    let v = k.app.dish_view(&id).unwrap();
    assert_eq!((v.kcal.map(f64::round), v.parts.len()), (Some(466.0), 2));
    let logged = |k: &mut Kitchen| {
        k.app
            .preview_entry(&eat("dish", &id, 1.0, None))
            .unwrap()
            .kcal
    };
    assert_eq!(logged(&mut k), v.kcal.map(f64::round).or(None));

    // the egg gets other values: so does the dish, wherever it is seen
    let g = GroceryDraft {
        kcal: Some(240.0),
        ..k.app.grocery_draft(Some(&egg)).unwrap()
    };
    k.app.save_grocery(&g).unwrap();
    assert_eq!(logged(&mut k).map(f64::round), Some(586.0));
    assert_eq!(
        k.app.out("brunch").unwrap().dishes[0].kcal.map(f64::round),
        Some(586.0)
    );

    // without the adjustment and the crêpes
    let mut d = k.app.dish_draft(Some(&id), None).unwrap();
    assert_eq!(d.parts[1].recipe_id.as_ref(), Some(&r));
    d.parts.truncate(1);
    d.restaurant_extra = false;
    k.app.save_dish(&d).unwrap();
    assert_eq!(logged(&mut k), Some(288.0));
    // the place's own number instead: the ingredients are dropped
    let d = DishDraft {
        source: "menu".into(),
        kcal: Some(500.0),
        ..k.app.dish_draft(Some(&id), None).unwrap()
    };
    k.app.save_dish(&d).unwrap();
    assert_eq!(logged(&mut k), Some(500.0));
    assert!(!k.app.log_options("dish", &id).unwrap().has_lines);

    let empty = DishDraft {
        source: "built".into(),
        ..at("Caféet", "Luft", 0.0)
    };
    assert!(
        k.app
            .save_dish(&empty)
            .unwrap_err()
            .to_string()
            .contains("parts")
    );
}

// ------------------------------------------------------------ copies by themselves

#[test]
fn a_copy_a_day_when_something_changed_and_back_to_one() {
    let mut k = kitchen();
    let dir = k._dir.0.join("kopior");
    let photo = k
        .app
        .draft_photo(&pixels([9, 9, 9, 255], 8, 8), 8, 8)
        .unwrap();
    let d = RecipeDraft {
        photos: vec![photo],
        ..k.app.recipe_draft(Some(&k.pancakes)).unwrap()
    };
    k.app.save_recipe(&d).unwrap();
    let kept = k
        .app
        .add_entry("2026-12-20", "lunch", &quick("Bulle", 300.0))
        .unwrap();
    assert!(k.app.auto_copy(&dir, "2026-12-20").unwrap());
    assert!(!k.app.auto_copy(&dir, "2026-12-20").unwrap()); // once a day
    assert!(!k.app.auto_copy(&dir, "2026-12-21").unwrap()); // nothing new
    assert_eq!(files(&dir.join("Foton")), 1);

    // then: a recipe removed with its photo, an entry changed, another added
    let d = RecipeDraft {
        photos: vec![],
        ..k.app.recipe_draft(Some(&k.pancakes)).unwrap()
    };
    k.app.save_recipe(&d).unwrap();
    k.app.delete_recipe(&k.pancakes.clone()).unwrap();
    k.app
        .update_entry(&kept, "lunch", &quick("Bulle", 500.0))
        .unwrap();
    k.app
        .add_entry("2026-12-20", "snack", &quick("Kaka", 200.0))
        .unwrap();
    assert_eq!(files(&k.app.blobs), 0);
    assert!(k.app.auto_copy(&dir, "2026-12-22").unwrap());
    let c = k.app.copies(&dir, "2026-12-22", false).unwrap();
    let days: Vec<_> = c.copies.iter().map(|c| c.day.as_deref().unwrap()).collect();
    assert_eq!(days, ["2026-12-22", "2026-12-20"]);

    k.app.go_back(&dir, &c.copies[1].file).unwrap();
    assert_eq!(k.app.day("2026-12-20").unwrap().kcal, 300.0);
    let r = k.app.recipe(&k.pancakes, None, None).unwrap();
    assert_eq!((r.photos.len(), r.kcal), (1, Some(178.0)));

    // and forward again, to how it was just before
    let c = k.app.copies(&dir, "2026-12-22", false).unwrap();
    assert!(c.copies.last().unwrap().day.is_none());
    k.app.go_back(&dir, &c.copies.last().unwrap().file).unwrap();
    assert_eq!(k.app.day("2026-12-20").unwrap().kcal, 700.0);
    assert!(k.app.recipe(&k.pancakes, None, None).is_err());

    assert!(k.app.go_back(&dir, "../frisk.db").is_err());
    assert!(k.app.go_back(&dir, "Frisk 2020-01-01.frisk").is_err());
    let left: Vec<String> = std::fs::read_dir(&k._dir.0)
        .unwrap()
        .map(|f| f.unwrap().file_name().into_string().unwrap())
        .filter(|f| f.starts_with("merge-") || f.starts_with("backup-"))
        .collect();
    assert!(left.is_empty(), "{left:?}");
}

#[test]
fn a_copy_without_photos_can_be_merged_on_a_new_device() {
    let mut k = kitchen();
    let dir = k._dir.0.join("kopior");
    k.app.auto_copy(&dir, DAY).unwrap();
    let new = Dir::new();
    let mut phone = App::open(&new.0).unwrap();
    assert!(!phone.auto_copy(&dir, "2026-12-23").unwrap()); // empty: nothing to copy
    phone
        .merge_backup(dir.join(format!("Frisk {DAY}.frisk")))
        .unwrap();
    assert!(phone.recipe(&k.pancakes, None, None).is_ok());
    // and the other way of getting it back, on an empty app
    let third = Dir::new();
    let mut other = App::open(&third.0).unwrap();
    other.go_back(&dir, &format!("Frisk {DAY}.frisk")).unwrap();
    assert!(other.recipe(&k.pancakes, None, None).is_ok());
}

#[test]
fn reminds_of_a_copy_elsewhere_but_not_too_often() {
    let mut k = kitchen();
    let dir = k._dir.0.join("kopior");
    k.app.auto_copy(&dir, "2026-12-01").unwrap();
    let due = |k: &Kitchen, day: &str| k.app.copies(&dir, day, false).unwrap().remind;
    assert!(!due(&k, "2026-12-14"));
    assert!(due(&k, "2026-12-15"));
    assert!(!k.app.copies(&dir, "2026-12-15", true).unwrap().remind); // their own folder
    k.app.remind_later("2026-12-15").unwrap();
    assert!(!due(&k, "2026-12-28"));
    assert!(due(&k, "2026-12-29"));
    k.app.exported("2026-12-29").unwrap();
    assert!(!due(&k, "2027-01-27"));
    assert!(due(&k, "2027-01-28"));
}

// ------------------------------------------------------------ tips

/// Vegetables in every colour, fish and beans, and a dinner of each kind.
fn larder() -> (Kitchen, HashMap<&'static str, Id>) {
    let mut k = kitchen();
    let mut ids = HashMap::new();
    for (name, group, color, kcal, iron) in [
        ("Tomat", "veg", Some("red"), 20.0, 0.3),
        ("Morot", "veg", Some("orange"), 40.0, 0.3),
        ("Broccoli", "veg", Some("green"), 35.0, 0.7),
        ("Rödkål", "veg", Some("purple"), 30.0, 0.5),
        ("Blomkål", "veg", Some("white"), 25.0, 0.4),
        ("Torsk", "fish", None, 80.0, 0.2),
        ("Linser", "legumes", None, 340.0, 7.0),
        ("Köttfärs", "red_meat", None, 200.0, 2.0),
    ] {
        let id = k
            .app
            .store
            .insert(
                "grocery",
                &[
                    ("name", json!(name)),
                    ("nutrition", json!({ "kcal": kcal, "iron": iron })),
                    ("nutrition_source", json!("lmv")),
                    ("food_group", json!(group)),
                    ("color", json!(color)),
                    ("shop_section", json!("Frukt & grönt")),
                ],
            )
            .unwrap();
        ids.insert(name, id);
    }
    k.app.kitchen_changed();
    for (title, tag, ingredients) in [
        (
            "Fiskgratäng",
            "Middag",
            "600 g torsk\n400 g broccoli\n400 g morot",
        ),
        ("Linssoppa", "Soppa", "400 g linser\n400 g tomat"),
        ("Biffar", "Middag", "800 g köttfärs"),
        ("Linskaka", "Bakning", "400 g linser"),
    ] {
        let id = k
            .app
            .save_recipe(&RecipeDraft {
                id: None,
                title: title.into(),
                description: String::new(),
                servings: "4".into(),
                yield_unit: "portion".into(),
                minutes: None,
                tags: vec![tag.into()],
                ingredients: ingredients.into(),
                lines: None,
                method: String::new(),
                tools: vec![],
                photos: vec![],
            })
            .unwrap();
        ids.insert(title, id);
    }
    (k, ids)
}

#[test]
fn suggests_what_the_week_lacks() {
    let (mut k, ids) = larder();
    let t = k.app.log_tips(DAY).unwrap();
    let find = |t: &LogTips, title: &str| t.recipes.iter().position(|r| r.title == title);
    assert_eq!(t.recipes[find(&t, "Fiskgratäng").unwrap()].why[0], "fish");
    assert_eq!(t.recipes[find(&t, "Linssoppa").unwrap()].why[0], "legumes");
    assert_eq!(t.foods.len(), 4); // four of the five colours
    // the same when read again
    let again = k.app.log_tips(DAY).unwrap();
    let names = |t: &LogTips| {
        let r = t.recipes.iter().map(|r| r.title.clone());
        r.chain(t.foods.iter().map(|f| f.name.clone()))
            .collect::<Vec<_>>()
    };
    assert_eq!(names(&t), names(&again));

    // fish eaten: it is no longer what the soup must compete with
    k.app
        .add_entry(DAY, "lunch", &eat("recipe", &ids["Fiskgratäng"], 1.0, None))
        .unwrap();
    let t = k.app.log_tips(DAY).unwrap();
    assert_eq!(t.recipes[0].title, "Linssoppa");
    let colors: Vec<_> = t
        .foods
        .iter()
        .map(|f| f.color.as_deref().unwrap())
        .collect();
    assert_eq!(colors, ["red", "purple", "white"]); // green and orange are eaten
    assert!(k.app.log_tips("igår").is_err());

    // a dinner, never the cake
    for _ in 0..20 {
        let r = k.app.suggest_recipe(DAY).unwrap().unwrap();
        assert_ne!(r.title, "Linskaka");
    }
}

#[test]
fn each_bar_says_what_would_fill_it() {
    let (mut k, ids) = larder();
    k.app
        .add_entry(
            DAY,
            "lunch",
            &eat("grocery", &ids["Tomat"], 100.0, Some("g")),
        )
        .unwrap();
    let mut p = k.app.profile(DAY).unwrap();
    p.tracking = "balance".into();
    k.app.save_profile(&p).unwrap();
    let bars: Vec<(String, bool)> = k
        .app
        .day(DAY)
        .unwrap()
        .balance
        .unwrap()
        .sections
        .into_iter()
        .flat_map(|s| s.bars)
        .map(|b| (b.key, b.limit))
        .collect();
    assert!(bars.len() > 15);
    for (key, limit) in &bars {
        let t = k.app.bar_tips(DAY, key, 0).unwrap();
        assert!(t.advice.is_some(), "{key}");
        assert!(
            !limit || (t.recipes.is_empty() && t.foods.is_empty()),
            "{key}"
        );
    }
    let g = k.app.bar_tips(DAY, "greens", 0).unwrap();
    let eaten: Vec<_> = g
        .colors
        .iter()
        .filter(|c| c.eaten)
        .map(|c| &*c.key)
        .collect();
    assert_eq!((g.colors.len(), eaten, g.plants), (5, vec!["red"], Some(1)));
    assert_eq!(g.recipes[0].title, "Fiskgratäng"); // 200 g a serving
    assert!(!g.foods.is_empty() && g.foods.iter().all(|f| f.title != "Tomat"));
    let f = k.app.bar_tips(DAY, "fish", 0).unwrap();
    assert_eq!((f.days.len(), &*f.unit), (7, "days"));
    assert_eq!((f.recipes.len(), &*f.foods[0].title), (1, "Torsk"));
    let i = k.app.bar_tips(DAY, "n:iron", 0).unwrap();
    assert_eq!(&*i.unit, "mg");
    // by lot among the richest; other turns give others
    assert!((0..20).any(|turn| {
        let t = k.app.bar_tips(DAY, "n:iron", turn).unwrap();
        t.foods.iter().any(|f| f.title == "Linser")
    }));
    assert!(i.recipes.iter().all(|r| r.title != "Linskaka")); // rich, but no meal
    assert!(k.app.bar_tips(DAY, "n:guld", 0).is_err());
    assert!(
        all_advice()
            .iter()
            .all(|a| a.url.starts_with("https://www.livsmedelsverket.se/"))
    );
}

#[test]
fn a_list_says_what_is_good_to_have_at_home() {
    let (mut k, ids) = larder();
    let list = k.app.save_list(None, "Veckan").unwrap();
    // also before anything is logged: then all of it is lacking
    assert_eq!(k.app.list_tips(&list, DAY).unwrap().len(), 5);
    k.app
        .add_entry(
            DAY,
            "lunch",
            &eat("grocery", &ids["Tomat"], 100.0, Some("g")),
        )
        .unwrap();
    let t = k.app.list_tips(&list, DAY).unwrap();
    let why: Vec<_> = t.iter().map(|t| &*t.why).collect();
    assert_eq!(why, ["fish", "legumes", "color", "color", "color"]);
    assert!(t.iter().all(|t| t.name != "Tomat"));
    k.app.add_list_item(&list, "torsk").unwrap();
    let t = k.app.list_tips(&list, DAY).unwrap();
    assert!(t.iter().all(|t| t.name != "Torsk"));
    assert_eq!(t.len(), 5); // the next colour takes its place
}

// ------------------------------------------------------------ browsing the recipes

#[test]
fn recipes_are_filtered_and_sorted() {
    let mut k = kitchen();
    let make = |app: &mut App, title: &str, tags: &[&str], minutes, ingredients: &str| {
        app.save_recipe(&RecipeDraft {
            id: None,
            title: title.into(),
            description: String::new(),
            servings: "2".into(),
            yield_unit: "portion".into(),
            minutes,
            tags: tags.iter().map(|t| t.to_string()).collect(),
            ingredients: ingredients.into(),
            lines: None,
            method: String::new(),
            tools: vec![],
            photos: vec![],
        })
        .unwrap()
    };
    let shake = make(
        &mut k.app,
        "Milkshake",
        &["Drinkar"],
        Some(5),
        "4 dl lättmjölk",
    );
    let soup = make(&mut k.app, "Ärtsoppa", &["Middag"], None, "1 kg ärtor");
    k.app.rate(&soup, 5).unwrap();
    let names = |app: &mut App, f: &RecipeFilters| -> Vec<String> {
        app.browse(f)
            .unwrap()
            .cards
            .into_iter()
            .map(|c| c.title)
            .collect()
    };
    let sorted = |app: &mut App, s: &str| {
        names(
            app,
            &RecipeFilters {
                sort: s.into(),
                ..Default::default()
            },
        )
    };
    let all = RecipeFilters::default();
    assert_eq!(
        names(&mut k.app, &all),
        ["Milkshake", "Pannkakor", "Ärtsoppa"]
    );
    assert_eq!(sorted(&mut k.app, "rating")[0], "Ärtsoppa");
    assert_eq!(
        sorted(&mut k.app, "quick"),
        ["Milkshake", "Pannkakor", "Ärtsoppa"]
    );
    // soup without a single value is last whichever way
    assert_eq!(
        sorted(&mut k.app, "most:kcal"),
        ["Pannkakor", "Milkshake", "Ärtsoppa"]
    );
    assert_eq!(
        sorted(&mut k.app, "least:kcal"),
        ["Milkshake", "Pannkakor", "Ärtsoppa"]
    );
    let b = k
        .app
        .browse(&RecipeFilters {
            sort: "most:protein".into(),
            ..all.clone()
        })
        .unwrap();
    assert_eq!(b.sort_name.as_deref(), Some("protein"));
    // 600 g of milk for four
    let pancakes = b.cards.iter().find(|c| c.title == "Pannkakor").unwrap();
    assert_eq!(pancakes.value.as_deref(), Some("5,3 g protein"));

    // milk also finds what is under it
    let milk = RecipeFilters {
        ingredients: vec![k.milk.clone()],
        ..all.clone()
    };
    assert_eq!(names(&mut k.app, &milk), ["Milkshake", "Pannkakor"]);
    let light = RecipeFilters {
        ingredients: vec![k.light.clone()],
        ..all.clone()
    };
    assert_eq!(names(&mut k.app, &light), ["Milkshake"]);
    // and through a recipe it is used in
    let breakfast = k
        .app
        .store
        .insert("recipe", &[("title", json!("Brunch"))])
        .unwrap();
    k.app
        .store
        .insert(
            "ingredient",
            &[
                ("recipe_id", json!(breakfast)),
                ("sub_recipe_id", json!(shake)),
                ("name", json!("Milkshake")),
            ],
        )
        .unwrap();
    k.app.kitchen_changed();
    assert_eq!(names(&mut k.app, &light), ["Brunch", "Milkshake"]);
    // it doesn't say how many it is for: not the least of anything per serving
    let least = sorted(&mut k.app, "least:kcal");
    assert_eq!(least, ["Milkshake", "Pannkakor", "Brunch", "Ärtsoppa"]);

    // all of them must hold; what would leave nothing isn't offered
    let quick = RecipeFilters {
        minutes: Some(30),
        ..milk.clone()
    };
    let b = k.app.browse(&quick).unwrap();
    assert_eq!(b.cards.len(), 2);
    assert_eq!(b.ingredients[0].name, "Mjölk");
    let b = k
        .app
        .browse(&RecipeFilters {
            tags: vec!["Middag".into()],
            ..quick.clone()
        })
        .unwrap();
    assert_eq!(b.cards.len(), 1);
    assert_eq!(
        b.tags
            .iter()
            .map(|t| (t.tag.as_str(), t.count))
            .collect::<Vec<_>>(),
        [("Middag", 1)]
    );

    // typing offers the ingredient itself
    let b = k
        .app
        .browse(&RecipeFilters {
            q: "mjö".into(),
            ..all.clone()
        })
        .unwrap();
    let milk = &b.hints[0];
    assert_eq!(
        (&*milk.kind, &*milk.name, &*milk.path),
        ("grocery", "Mjölk", "Mejeri & ägg")
    );
    assert!(b.home.is_none());

    // the choices, counted with the filters there are
    let helgen = k.app.save_collection(None, "Helgen", false, None).unwrap();
    k.app
        .add_to_collection(&helgen, Some(&shake), "", None, None)
        .unwrap();
    let mut choices = |f: &RecipeFilters, q: &str| k.app.filter_choices(f, q, DAY).unwrap();
    let (any, quick_ones, found) = (
        choices(&all, ""),
        choices(&quick, ""),
        choices(&all, "lätt"),
    );
    assert_eq!((any.shown, any.all, quick_ones.all), (4, 4, 3));
    assert!(any.special.iter().any(|c| c.id == "fav" && c.count == 1));
    assert_eq!(any.collections[0].name, "Helgen");
    assert_eq!(
        any.minutes
            .iter()
            .map(|m| (m.minutes, m.count))
            .collect::<Vec<_>>(),
        [(15, 1), (30, 2), (45, 2), (60, 2)]
    );
    let dairy = any
        .ingredients
        .iter()
        .find(|s| s.name == "Mejeri & ägg")
        .unwrap();
    assert_eq!(
        dairy
            .choices
            .iter()
            .map(|c| (c.name.as_str(), c.depth, c.count))
            .collect::<Vec<_>>(),
        [("Mjölk", 0, 3), ("Lättmjölk", 1, 2), ("Smör", 0, 1)]
    );
    assert_eq!(quick_ones.shown, 2);
    // no peas in those
    assert_eq!(
        quick_ones
            .ingredients
            .iter()
            .map(|s| s.choices.len())
            .sum::<usize>(),
        4
    );
    let dinner = quick_ones.tags.iter().find(|t| t.id == "Middag").unwrap();
    assert_eq!(dinner.count, 1);
    assert_eq!(found.ingredients[0].choices[0].name, "Lättmjölk");
    for c in ["fav", helgen.as_str()] {
        let f = RecipeFilters {
            collection: Some(c.into()),
            ..all.clone()
        };
        assert_eq!(names(&mut k.app, &f), ["Milkshake"]);
    }
}

// ------------------------------------------------------------ one recipe in a file

/// Everything written since, to see that nothing was.
fn changes(app: &App) -> i64 {
    app.one("SELECT count(*) FROM crdt_op", [])
        .unwrap()
        .unwrap()
}

fn count(app: &App, tbl: &str) -> i64 {
    app.one(&format!("SELECT count(*) FROM {tbl} WHERE deleted = 0"), [])
        .unwrap()
        .unwrap()
}

/// A Frisk file with this for its recipe, and these files besides.
fn file_with(path: &Path, recipe: &Value, more: &[(&str, &[u8])]) {
    let mut z = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    let o = zip::write::SimpleFileOptions::default();
    let text = recipe.to_string();
    for (name, bytes) in [("recipe.json", text.as_bytes())].iter().chain(more) {
        z.start_file(*name, o).unwrap();
        std::io::Write::write_all(&mut z, bytes).unwrap();
    }
    z.finish().unwrap();
}

#[test]
fn a_shared_recipe_arrives_whole_with_the_ingredients_it_needs() {
    let mut k = kitchen();
    let file = k._dir.0.join("Pannkakor.frisk");
    // a line about light milk, whose weight comes from Mjölk above it; and a sauce
    let sauce = k
        .app
        .save_recipe(&RecipeDraft {
            id: None,
            title: "Sylt".into(),
            ingredients: "1 dl mjölk".into(),
            lines: None,
            method: String::new(),
            ..k.app.recipe_draft(None).unwrap()
        })
        .unwrap();
    let mut d = k.app.recipe_draft(Some(&k.pancakes)).unwrap();
    d.lines = None;
    d.ingredients = d.ingredients.replace("6 dl", "5 dl") + "\n1 dl lättmjölk\n1 dl sylt";
    k.app.save_recipe(&d).unwrap();
    let line: Id = k
        .app
        .one("SELECT id FROM ingredient WHERE name = 'sylt'", [])
        .unwrap()
        .unwrap();
    let write = |k: &mut Kitchen, tbl: &str, id: &str, f: &[(&str, Value)]| {
        k.app.store.write(tbl, id, f).unwrap()
    };
    write(
        &mut k,
        "ingredient",
        &line,
        &[("sub_recipe_id", json!(sauce))],
    );
    write(&mut k, "tool", "pan", &[("name", json!("Stekpanna"))]);
    let r = k.pancakes.clone();
    write(
        &mut k,
        "recipe_tool",
        &format!("{r}/pan"),
        &[("recipe_id", json!(r)), ("tool_id", json!("pan"))],
    );
    k.app.kitchen_changed();
    // mine alone
    k.app.rate(&r, 5).unwrap();
    k.app
        .add_entry(DAY, "lunch", &quick("Bulle", 300.0))
        .unwrap();
    k.app.share_recipe(&r, &file).unwrap();

    let dir = Dir::new();
    let mut friend = App::open(&dir.0).unwrap();
    let before = changes(&friend);
    let seen = friend.look_at(&file).unwrap().unwrap();
    assert_eq!(
        (seen.title.as_str(), seen.state.as_str(), seen.steps),
        ("Pannkakor", "new", 2)
    );
    assert_eq!(seen.others, ["Sylt"]);
    assert_eq!(seen.ingredients[0], "5 dl Mjölk");
    assert_eq!(seen.ingredients[2], "eller 2 msk rapsolja");
    assert_eq!(changes(&friend), before); // only looked at

    let id = friend.add_shared(&file, false).unwrap();
    let (a, b) = (
        k.app.recipe(&id, Some(8.0), None).unwrap(),
        friend.recipe(&id, Some(8.0), None).unwrap(),
    );
    assert_eq!(lines(&a), lines(&b));
    assert_eq!(step_text(&a), step_text(&b));
    let tools = |r: &RecipeView| r.tools.iter().map(|t| t.title.clone()).collect::<Vec<_>>();
    assert_eq!((a.kcal, tools(&a), &a.tags), (b.kcal, tools(&b), &b.tags));
    assert!(b.kcal.is_some());
    assert_eq!((b.stars, count(&friend, "log_entry")), (0, 0));
    assert_eq!(count(&friend, "recipe"), 2);
    // Mjölk, Lättmjölk, Smör and Salt; the milk has its place above
    assert_eq!(count(&friend, "grocery"), 4);
    let light = friend.grocery(&k.light).unwrap();
    assert!(light.path.contains("Mjölk"), "{}", light.path);

    // the same again: nothing to do, and nothing done
    assert_eq!(friend.look_at(&file).unwrap().unwrap().state, "same");
    assert!(friend.look_at(&file).unwrap().unwrap().others.is_empty());
}

#[test]
fn a_shared_recipe_uses_the_ingredients_already_here() {
    let mut k = kitchen();
    let file = k._dir.0.join("p.frisk");
    k.app.share_recipe(&k.pancakes.clone(), &file).unwrap();
    // someone who calls it something else, with values of their own
    let mut other = kitchen();
    let milk = other.milk.clone();
    other
        .app
        .store
        .write(
            "grocery",
            &milk,
            &[
                ("name", json!("Komjölk")),
                ("plural", json!("Mjölk")),
                ("nutrition", json!({ "kcal": 50 })),
            ],
        )
        .unwrap();
    other.app.kitchen_changed();
    let had = count(&other.app, "grocery");
    let id = other.app.add_shared(&file, false).unwrap();
    assert_eq!(count(&other.app, "grocery"), had);
    let r = other.app.recipe(&id, None, None).unwrap();
    assert_eq!(r.ingredients[0].lines[0].grocery_id, Some(milk));
    // the text still points at it
    assert!(
        step_text(&r)[0].starts_with("Vispa 6 dl komjölk"),
        "{:?}",
        step_text(&r)
    );
    // two recipes with one title, each its own
    assert_eq!(count(&other.app, "recipe"), 2);
}

#[test]
fn a_recipe_here_already_is_replaced_or_kept_beside() {
    let mut k = kitchen();
    let r = k.pancakes.clone();
    let file = k._dir.0.join("p.frisk");
    k.app.share_recipe(&r, &file).unwrap();
    assert_eq!(k.app.look_at(&file).unwrap().unwrap().state, "same");
    // the library's names are the ones written in
    let rows = |app: &App| {
        let mut v = stored(app, &r);
        v.iter_mut().for_each(|l| l.0 = l.0.to_lowercase());
        v
    };
    let before = rows(&k.app);
    let d = RecipeDraft {
        title: "Plättar".into(),
        ingredients: "1 dl mjölk\n1 krm kanel".into(),
        lines: None,
        tags: vec!["Dessert".into()],
        ..k.app.recipe_draft(Some(&r)).unwrap()
    };
    k.app.save_recipe(&d).unwrap();
    k.app.rate(&r, 4).unwrap();
    assert_eq!(k.app.look_at(&file).unwrap().unwrap().state, "changed");

    // beside it: mine is untouched
    let new = k.app.add_shared(&file, true).unwrap();
    assert_ne!(new, r);
    let (mine, theirs) = (
        k.app.recipe(&r, None, None).unwrap(),
        k.app.recipe(&new, None, None).unwrap(),
    );
    assert_eq!((mine.title.as_str(), mine.stars), ("Plättar", 4));
    assert_eq!(lines(&mine).len(), 2);
    assert_eq!((theirs.title.as_str(), theirs.stars), ("Pannkakor", 0));
    assert_eq!((lines(&theirs).len(), theirs.kcal), (4, Some(178.0)));

    // in its place: the same rows as before, and my stars
    assert_eq!(k.app.add_shared(&file, false).unwrap(), r);
    let again = k.app.recipe(&r, None, None).unwrap();
    assert_eq!((again.title.as_str(), again.stars), ("Pannkakor", 4));
    assert_eq!(again.tags, ["Middag"]);
    assert_eq!(rows(&k.app), before);
    assert_eq!(k.app.look_at(&file).unwrap().unwrap().state, "same");

    // and one that was removed comes back
    k.app.delete_recipe(&r).unwrap();
    assert_eq!(k.app.look_at(&file).unwrap().unwrap().state, "new");
    k.app.add_shared(&file, false).unwrap();
    assert_eq!(k.app.recipe(&r, None, None).unwrap().title, "Pannkakor");
}

#[test]
fn a_shared_photo_shows_only_what_is_shown_here() {
    let mut k = kitchen();
    // red above, blue below; only the blue is shown
    let mut px = pixels([200, 0, 0, 255], 64, 32);
    px.extend(pixels([0, 0, 200, 255], 64, 32));
    let mut p = k.app.draft_photo(&px, 64, 64).unwrap();
    p.crop = Some(CropBox {
        x: 0.0,
        y: 0.5,
        w: 1.0,
        h: 0.5,
    });
    let whole = k
        .app
        .draft_photo(&pixels([0, 200, 0, 255], 20, 10), 20, 10)
        .unwrap();
    let r = k.pancakes.clone();
    let d = RecipeDraft {
        photos: vec![p.clone(), whole.clone()],
        ..k.app.recipe_draft(Some(&r)).unwrap()
    };
    k.app.save_recipe(&d).unwrap();
    let file = k._dir.0.join("p.frisk");
    k.app.share_recipe(&r, &file).unwrap();
    assert_eq!(k.app.look_at(&file).unwrap().unwrap().state, "same");

    let dir = Dir::new();
    let mut friend = App::open(&dir.0).unwrap();
    let seen = friend.look_at(&file).unwrap().unwrap();
    assert!(Path::new(&seen.photo.unwrap().path).exists());
    friend.add_shared(&file, false).unwrap();
    let got = friend.recipe_draft(Some(&r)).unwrap().photos;
    assert_eq!(got.len(), 2);
    assert_eq!(got[1].blob, whole.blob); // nothing to hide: the same file
    assert!(got[0].crop.is_none() && got[0].blob != p.blob);
    let bytes = std::fs::read(got[0].path.as_ref().unwrap()).unwrap();
    // half as high: the size is in the JPEG's frame header
    let at = bytes.windows(2).position(|w| w == [0xff, 0xc0]).unwrap();
    assert_eq!(bytes[at + 5..at + 9], [0, 32, 0, 64]);
}

#[test]
fn a_file_from_someone_else_is_not_trusted() {
    let mut k = kitchen();
    let file = k._dir.0.join("x.frisk");
    let r = k.pancakes.clone();
    let mine = stored(&k.app, &r);
    let my_line: Id = k
        .app
        .one(
            "SELECT id FROM ingredient WHERE recipe_id = ?1 ORDER BY position LIMIT 1",
            [&r],
        )
        .unwrap()
        .unwrap();
    let recipe = |v: Value| {
        json!({ "format": "frisk-recipe", "version": 1, "recipe": "a", "recipes": [v],
            "groceries": [
                { "id": "g1", "name": "Ett", "parent": "g2", "nutrition": { "kcal": 5000, "fat": -1 }, "nutrition_source": "label", "units": { "dl": -4, "st": 10 } },
                { "id": "g2", "name": "Två", "parent": "g1", "nutrition_source": "hittepå", "category": "nope", "barcodes": ["123"] }
            ] })
    };
    let photo = blake3::hash(b"annat").to_hex().to_string();
    file_with(
        &file,
        &recipe(
            json!({ "id": "a", "title": " Fälla ", "servings": -2, "minutes": 0, "tags": ["", "Middag"],
            "photos": [{ "id": "p", "blob": "../../frisk.db" }, { "id": "p", "blob": photo }],
            // my line's id, a line that is its own alternative, a recipe in itself
            "lines": [
                { "id": my_line, "name": "Ett", "grocery": "g1", "quantity_min": -1, "alternative_of": 0 },
                { "id": my_line, "name": "Fälla", "recipe": "a", "alternative_of": 9 },
                { "name": "Okänt", "grocery": "finns inte" }
            ],
            "steps": [{ "text": "Rör {ett*1/2|allt} och {inget}" }] }),
        ),
        &[
            (&format!("blobs/{photo}"), b"not that"),
            ("../ut.txt", b"x"),
        ],
    );
    let seen = k.app.look_at(&file).unwrap().unwrap();
    assert!(seen.title == "Fälla" && seen.photo.is_none() && seen.yield_text.is_none());
    let id = k.app.add_shared(&file, false).unwrap();
    assert_eq!(stored(&k.app, &r), mine); // my recipe has its line still
    let v = k.app.recipe(&id, None, None).unwrap();
    assert_eq!(lines(&v).len(), 3);
    assert!(
        v.ingredients[0]
            .lines
            .iter()
            .all(|l| l.recipe_id.is_none() && !l.alternative)
    );
    assert!(v.kcal.is_none() && v.photos.is_empty());
    assert_eq!(k.app.library("Ett", None).unwrap()[0].kcal, None);
    assert!(k.app.grocery("g2").unwrap().barcodes.is_empty());

    // from a later Frisk, from something else, and broken
    let mut v = recipe(json!({ "id": "a", "title": "x" }));
    v["version"] = json!(2);
    file_with(&file, &v, &[]);
    let e = k.app.look_at(&file).err().unwrap().to_string();
    assert!(e.contains("newer"), "{e}");
    file_with(&file, &json!({ "hej": 1 }), &[]);
    assert!(k.app.look_at(&file).is_err());
    std::fs::write(&file, "hej").unwrap();
    assert!(k.app.add_shared(&file, false).is_err());
    // everything in a file is something else
    k.app.write_backup(&file).unwrap();
    assert!(k.app.look_at(&file).unwrap().is_none());
    assert!(k.app.add_shared(&file, false).is_err());
}

#[test]
fn files_have_names_every_system_takes() {
    let n = super::share::share_name;
    assert_eq!(n("Kyckling, ris och bea"), "Kyckling, ris och bea.frisk");
    assert_eq!(n(" 1/2 \"sats\": bullar? "), "1 2 sats bullar.frisk");
    assert_eq!(n("../.."), "Recept.frisk");
}

/// Files people have saved must open in every later Frisk: this one never changes.
#[test]
fn a_file_of_the_first_version_opens() {
    let file =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/test/fixtures/Frasvafflor.frisk");
    let dir = Dir::new();
    let mut app = App::open(&dir.0).unwrap();
    let id = app.add_shared(&file, false).unwrap();
    let r = app.recipe(&id, None, None).unwrap();
    // (180 g × 3.5 + 100 g × 7.2) / 4
    assert_eq!((r.title.as_str(), r.kcal), ("Frasvåfflor", Some(338.0)));
    assert_eq!(r.tools[0].title, "Våffeljärn");
    assert_eq!(app.look_at(&file).unwrap().unwrap().state, "same");
}

// ---------------------------------------------------------------- tending the library

/// An ingredient with values, by name.
fn add(app: &mut App, name: &str, kcal: Option<f64>, under: Option<&str>) -> Id {
    let mut d = app.grocery_draft(None).unwrap();
    d.name = name.into();
    d.kcal = kcal;
    d.parent = under.map(|id| LinkView {
        id: id.into(),
        title: String::new(),
    });
    app.save_grocery(&d).unwrap()
}
fn kcal(app: &mut App, id: &str) -> Option<f64> {
    let data = app.data().unwrap();
    crate::food::nutrients::resolve(id, |i| data.entry(i))
        .nutrition
        .and_then(|n| n.get("kcal").copied())
}
fn made_with(app: &mut App, title: &str, ingredients: &str, method: &str) -> Id {
    app.save_recipe(&RecipeDraft {
        id: None,
        title: title.into(),
        description: String::new(),
        servings: "2".into(),
        yield_unit: "portion".into(),
        minutes: None,
        tags: vec![],
        ingredients: ingredients.into(),
        lines: None,
        method: method.into(),
        tools: vec![],
        photos: vec![],
    })
    .unwrap()
}
fn text_of(app: &mut App, recipe: &str) -> String {
    step_text(&app.recipe(recipe, None, None).unwrap()).join(" ")
}

#[test]
fn a_renamed_ingredient_is_still_found_by_the_method() {
    let mut k = kitchen();
    let before = text_of(&mut k.app, &k.pancakes);
    let mut d = k.app.grocery_draft(Some(&k.milk)).unwrap();
    d.name = "Komjölk".into();
    k.app.save_grocery(&d).unwrap();
    assert_eq!(
        text_of(&mut k.app, &k.pancakes),
        before.replace("mjölk", "komjölk")
    );
}

#[test]
fn an_ingredient_gets_its_place_colour_and_weights() {
    let mut k = kitchen();
    let veg = add(&mut k.app, "Lök", Some(40.0), None);
    let mut d = k.app.grocery_draft(Some(&veg)).unwrap();
    d.category = "veg".into();
    d.shop_section = String::new();
    d.color = Some("white".into());
    d.plural = "lökar".into();
    d.other_weights = vec![UnitWeight {
        unit: "klyfta".into(),
        grams: Some(5.0),
    }];
    k.app.save_grocery(&d).unwrap();
    // a kind of it, in the same place without saying so
    let mut red = k.app.grocery_draft(None).unwrap();
    red.name = "Rödlök".into();
    red.category = "veg".into();
    red.parent = Some(LinkView {
        id: veg.clone(),
        title: "Lök".into(),
    });
    red.is_kind = true;
    let red = k.app.save_grocery(&red).unwrap();
    let g = k.app.grocery(&veg).unwrap();
    assert_eq!(g.kinds.len(), 1);
    assert_eq!(g.path, "Frukt & grönt");
    assert_eq!(g.weights, vec!["1 klyfta = 5 g"]);
    let mut d = k.app.grocery_draft(Some(&red)).unwrap();
    assert_eq!(
        (d.color.as_deref(), d.shop_section.as_str(), d.is_kind),
        (Some("white"), "Frukt & grönt", true)
    );
    // only under it, not a kind of it
    d.is_kind = false;
    k.app.save_grocery(&d).unwrap();
    let g = k.app.grocery(&veg).unwrap();
    assert_eq!((g.kinds.len(), g.under[0].title.as_str()), (0, "Rödlök"));
    // under itself, a name that is taken, a unit that doesn't exist, no weight any more
    let mut d = k.app.grocery_draft(Some(&veg)).unwrap();
    d.parent = Some(LinkView {
        id: red.clone(),
        title: String::new(),
    });
    assert!(k.app.save_grocery(&d).is_err());
    let mut d = k.app.grocery_draft(Some(&red)).unwrap();
    d.name = "LÖKAR".into();
    assert!(k.app.save_grocery(&d).is_err());
    d.brand = "Icke".into(); // someone's product may be called so
    k.app.save_grocery(&d).unwrap();
    let mut d = k.app.grocery_draft(Some(&veg)).unwrap();
    d.other_weights.push(UnitWeight {
        unit: "hopp".into(),
        grams: Some(5.0),
    });
    assert!(k.app.save_grocery(&d).is_err());
    d.other_weights.pop();
    d.other_weights[0].grams = None;
    k.app.save_grocery(&d).unwrap();
    assert!(k.app.grocery(&veg).unwrap().weights.is_empty());
}

#[test]
fn only_what_nothing_is_made_with_is_removed() {
    let mut k = kitchen();
    assert_eq!(k.app.grocery(&k.milk).unwrap().uses, 1);
    assert!(k.app.delete_grocery(&k.milk).is_err());
    k.app.delete_recipe(&k.pancakes).unwrap();
    // Lättmjölk has values of its own, Filmjölk has Mjölk's
    let sour = add(&mut k.app, "Filmjölk", None, Some(&k.milk));
    k.app.delete_grocery(&k.milk).unwrap();
    assert!(k.app.grocery(&k.milk).is_err());
    assert_eq!(kcal(&mut k.app, &sour), Some(60.0));
    assert_eq!(kcal(&mut k.app, &k.light), Some(40.0));
    let g = k.app.grocery(&sour).unwrap();
    assert_eq!(
        (g.weights.as_slice(), g.parent.is_none()),
        (&["1 dl = 100 g".to_string()][..], true)
    );
    let g = k.app.grocery(&k.light).unwrap();
    assert!(!g.is_kind && g.parent.is_none());
}

#[test]
fn duplicates_become_one_everywhere() {
    let mut k = kitchen();
    let a = &mut k.app;
    let onion = add(a, "Gul lök", None, None);
    let dup = add(a, "Gullök", Some(39.0), None);
    let under = add(a, "Liten gullök", None, Some(&dup));
    a.link_barcode("96385074", &dup).unwrap();
    let mut d = a.grocery_draft(Some(&dup)).unwrap();
    d.grams_per_piece = Some(100.0);
    a.save_grocery(&d).unwrap();
    let soup = made_with(
        a,
        "Soppa",
        "1 st gul lök\n2 st gullök",
        "Hacka {gul lök} och fräs {gullök|resten}. Rör om {gullök*1/2}.",
    );
    let before = text_of(a, &soup);
    let list = a.save_list(None, "Handla").unwrap();
    a.add_list_item(&list, "2 st gullök").unwrap();
    a.add_entry(DAY, "dinner", &eat("grocery", &dup, 100.0, Some("g")))
        .unwrap();
    let mut plate = at("Krogen", "Lökring", 0.0);
    plate.source = "built".into();
    plate.parts = vec![a.part_draft(Some(&dup), None).unwrap()];
    let ring = a.save_dish(&plate).unwrap();
    a.set_usual_kind(&k.milk, Some(&k.light)).unwrap();

    assert!(a.merge_groceries(&dup, &dup).is_err());
    a.merge_groceries(&dup, &onion).unwrap();
    assert!(a.grocery(&dup).is_err());
    let g = a.grocery(&onion).unwrap();
    assert_eq!(
        (
            g.name.as_str(),
            g.barcodes.len(),
            g.uses,
            g.under[0].id.as_str()
        ),
        ("Gul lök", 1, 2, under.as_str())
    );
    // what it lacked it has now
    assert_eq!(kcal(a, &onion), Some(39.0));
    assert_eq!(g.weights, vec!["1 st = 100 g"]);
    // the method means the same two lines
    assert_eq!(text_of(a, &soup), before.replace("gullök", "gul lök"));
    assert_eq!(a.recipe(&soup, None, None).unwrap().counted, 2);
    assert_eq!(a.dish_view(&ring).unwrap().parts[0].name, "Gul lök");
    let lists = a.list(&list).unwrap();
    assert!(
        lists.sections[0]
            .items
            .iter()
            .any(|i| i.name.contains("ul lök"))
    );
    let logged: Option<String> = a
        .one("SELECT grocery_id FROM log_entry WHERE deleted = 0", [])
        .unwrap();
    assert_eq!(logged.as_deref(), Some(onion.as_str()));

    // a usual kind follows the kind; into what it is a kind of, it is no more
    let skim = add(a, "Minimjölk", Some(34.0), Some(&k.milk));
    a.merge_groceries(&k.light, &skim).unwrap();
    let kind: Option<String> = a
        .one(
            "SELECT kind_id FROM kind_pref WHERE id = ?1 AND deleted = 0",
            [&k.milk],
        )
        .unwrap();
    assert_eq!(kind.as_deref(), Some(skim.as_str()));
    a.merge_groceries(&k.milk, &skim).unwrap(); // into one under it
    let g = a.grocery(&skim).unwrap();
    assert!(g.parent.is_none() && g.usual.is_none());
    assert_eq!(kcal(a, &skim), Some(34.0));
}

#[test]
fn what_was_picked_for_an_entry_follows_a_merge() {
    let mut k = kitchen();
    let a = &mut k.app;
    let other = add(a, "Havremjölk", Some(50.0), None);
    let mut e = eat("recipe", &k.pancakes, 1.0, None);
    e.picks =
        Some(json!({ "lineAt": { "0": { "grocery_id": k.light, "grams": 600.0 } } }).to_string());
    a.add_entry(DAY, "lunch", &e).unwrap();
    a.merge_groceries(&k.light, &other).unwrap();
    let picks: Option<String> = a
        .one("SELECT picks FROM log_entry WHERE deleted = 0", [])
        .unwrap();
    let picks: Value = serde_json::from_str(&picks.unwrap()).unwrap();
    assert_eq!(picks["lineAt"]["0"]["grocery_id"], json!(other));
}

#[test]
fn values_from_livsmedelsverket_are_shown_before_they_are_taken() {
    let mut k = kitchen();
    let a = &mut k.app;
    let mut d = a.grocery_draft(Some(&k.milk)).unwrap();
    d.fat = Some(3.0);
    a.save_grocery(&d).unwrap();
    assert_eq!(a.grocery(&k.milk).unwrap().by_hand, vec!["Fett"]);
    let food = &tending::lmv_search("aubergine")[0];
    let offer = a.offer_lmv(&k.milk, food.nr).unwrap();
    let c = &offer.changes[0];
    assert_eq!((c.name.as_str(), c.from.as_str()), ("Energi", "60 kcal"));
    assert!(offer.changes.iter().any(|c| c.name == "Fett" && c.by_hand));
    assert_eq!(kcal(a, &k.milk), Some(60.0)); // nothing yet
    a.take_values(&k.milk, &offer).unwrap();
    let g = a.grocery(&k.milk).unwrap();
    assert_eq!(kcal(a, &k.milk), food.kcal);
    assert!(g.by_hand.is_empty());
    assert_eq!(
        (g.source_name.as_deref(), g.lmv_id, g.weights.len()),
        (Some(food.name.as_str()), Some(food.nr), 1)
    );
    assert!(a.offer_lmv(&k.milk, food.nr).unwrap().changes.is_empty());

    // from a package
    let offer = a
        .offer_product(&k.milk, "7310865004703", &carton())
        .unwrap()
        .unwrap();
    a.take_values(&k.milk, &offer).unwrap();
    let g = a.grocery(&k.milk).unwrap();
    assert_eq!(
        (g.source.as_deref(), g.off_code.as_deref(), g.lmv_id),
        (Some("label"), Some("7310865004703"), None)
    );
    // changed by hand it is still from there
    let mut d = a.grocery_draft(Some(&k.milk)).unwrap();
    d.kcal = Some(47.0);
    a.save_grocery(&d).unwrap();
    let g = a.grocery(&k.milk).unwrap();
    assert_eq!(
        (g.by_hand, g.off_code.is_some()),
        (vec!["Energi".to_string()], true)
    );
    assert!(
        a.offer_product(&k.milk, "7310865004703", "{}")
            .unwrap()
            .is_none()
    );

    // nothing in it, and nothing known
    a.count_as_zero(&k.milk).unwrap();
    assert_eq!(a.grocery(&k.milk).unwrap().source.as_deref(), Some("zero"));
    a.clear_values(&k.milk).unwrap();
    assert_eq!(a.grocery(&k.milk).unwrap().source, None);
    // under something with values it has those
    a.clear_values(&k.light).unwrap();
    assert_eq!(kcal(a, &k.light), None);

    // a new one starting from there
    let d = a.grocery_draft(None).unwrap();
    let mut d = a.fill_from_lmv(d, food.nr).unwrap();
    assert_eq!(d.name, food.name);
    d.category = "veg".into();
    let id = a.save_grocery(&d).unwrap();
    let g = a.grocery(&id).unwrap();
    assert_eq!(
        (g.source.as_deref(), g.lmv_id, g.by_hand.len()),
        (Some("lmv"), Some(food.nr), 0)
    );
    assert!(g.nutrition.unwrap().micro.len() > 8); // vitamins too
}

#[test]
fn one_made_of_others_follows_them() {
    let mut k = kitchen();
    let a = &mut k.app;
    let sauce = add(a, "Mjölksås", None, None);
    let part = |a: &mut App, id: &str, amount: f64, unit: &str| {
        let mut p = a.part_draft(Some(id), None).unwrap();
        (p.amount, p.unit) = (amount, Some(unit.into()));
        p
    };
    let mut m = a.made_of(&sauce).unwrap();
    assert!(m.parts.is_empty());
    a.save_made_of(&m).unwrap(); // nothing to stop
    let starch = add(a, "Majsstärkelse", Some(360.0), None);
    m.parts = vec![part(a, &k.milk, 1.0, "dl"), part(a, &starch, 100.0, "g")];
    let c = a.count_made_of(&m).unwrap();
    assert_eq!((c.kcal, c.grams), (Some(210.0), Some(200.0)));
    m.weight = Some(100.0); // boiled down
    a.save_made_of(&m).unwrap();
    assert_eq!(kcal(a, &sauce), Some(420.0));
    let g = a.grocery(&sauce).unwrap();
    assert_eq!(
        g.parts
            .iter()
            .map(|p| (p.name.as_str(), p.amount.as_str()))
            .collect::<Vec<_>>(),
        vec![("Mjölk", "1 dl"), ("Majsstärkelse", "100 g")]
    );
    assert_eq!(a.grocery(&starch).unwrap().uses, 1);
    assert!(a.delete_grocery(&starch).is_err());

    // it follows its parts, also through one made of it
    let gratin = add(a, "Gratäng", None, None);
    let mut top = a.made_of(&gratin).unwrap();
    top.parts = vec![part(a, &sauce, 50.0, "g")];
    a.save_made_of(&top).unwrap();
    let mut d = a.grocery_draft(Some(&starch)).unwrap();
    d.kcal = Some(260.0);
    a.save_grocery(&d).unwrap();
    assert_eq!(
        (kcal(a, &sauce), kcal(a, &gratin)),
        (Some(320.0), Some(320.0))
    );
    // not of itself, however far down
    let mut loops = a.made_of(&sauce).unwrap();
    loops.parts = vec![part(a, &gratin, 10.0, "g")];
    assert!(a.save_made_of(&loops).is_err());
    // nor of one that has its values from it
    let kind = add(a, "Tjock mjölksås", None, Some(&sauce));
    loops.parts = vec![part(a, &kind, 10.0, "g")];
    assert!(a.save_made_of(&loops).is_err());
    // without a weight it can't be counted
    let mut odd = a.made_of(&gratin).unwrap();
    odd.parts = vec![part(a, &starch, 1.0, "burk")];
    assert!(a.save_made_of(&odd).is_err());

    // merged with one of its parts: the values stay, the parts go
    a.merge_groceries(&sauce, &gratin).unwrap();
    assert_eq!(kcal(a, &gratin), Some(320.0));
    assert!(a.grocery(&gratin).unwrap().parts.is_empty());

    // stops: the values stay; typed or fetched values end it as well
    for how in 0..3 {
        let id = add(a, &format!("Sås {how}"), None, None);
        let mut m = a.made_of(&id).unwrap();
        m.parts = vec![part(a, &starch, 100.0, "g")];
        a.save_made_of(&m).unwrap();
        match how {
            0 => {
                m.parts.clear();
                a.save_made_of(&m).unwrap();
                assert_eq!(kcal(a, &id), Some(260.0));
            }
            1 => {
                let mut d = a.grocery_draft(Some(&id)).unwrap();
                d.brand = "Egen".into(); // not its values: still counted
                a.save_grocery(&d).unwrap();
                assert_eq!(a.grocery(&id).unwrap().parts.len(), 1);
                d.kcal = Some(100.0);
                a.save_grocery(&d).unwrap();
                assert_eq!(kcal(a, &id), Some(100.0));
            }
            _ => {
                let nr = tending::lmv_search("aubergine")[0].nr;
                let o = a.offer_lmv(&id, nr).unwrap();
                assert!(o.ends_parts);
                a.take_values(&id, &o).unwrap();
            }
        }
        assert!(a.grocery(&id).unwrap().parts.is_empty());
    }
}

#[test]
fn a_duplicate_made_of_others_brings_what_it_is_made_of() {
    let mut k = kitchen();
    let a = &mut k.app;
    let (dup, keep) = (add(a, "Bea", None, None), add(a, "Bearnaise", None, None));
    let mut m = a.made_of(&dup).unwrap();
    m.parts = vec![a.part_draft(Some(&k.milk), None).unwrap()];
    m.weight = Some(50.0);
    a.save_made_of(&m).unwrap();
    let was = kcal(a, &dup);
    a.merge_groceries(&dup, &keep).unwrap();
    assert_eq!(kcal(a, &keep), was);
    assert_eq!(a.made_of(&keep).unwrap().weight, Some(50.0));
    assert_eq!(a.grocery(&keep).unwrap().parts.len(), 1);
}

#[test]
fn targets_of_my_own_beside_the_suggestions() {
    let mut k = kitchen();
    let a = &mut k.app;
    goal(a, 2000.0, "balance");
    let row = |a: &mut App, key: &str| {
        let t = a.target_choices(DAY).unwrap();
        t.groups
            .into_iter()
            .flat_map(|g| g.rows)
            .chain([t.points])
            .find(|r| r.key == key)
            .unwrap()
    };
    let saved = |a: &App| -> Option<Value> {
        super::json(
            a.one("SELECT targets FROM profile WHERE id = 'profile'", [])
                .unwrap(),
        )
    };
    let r = row(a, "greens");
    assert_eq!(
        (r.value, r.suggested, r.own, r.unit.as_str()),
        (500.0, 500.0, false, "g")
    );
    assert_eq!(row(a, "sugarPct").grams, Some(50.0));
    assert_eq!(row(a, "points").value, 57.0);

    a.set_target("greens", Some(400.0), DAY).unwrap();
    a.set_target("n:iron", Some(18.0), DAY).unwrap();
    a.set_target("fish", Some(2.6), DAY).unwrap(); // whole days
    a.set_target("points", Some(45.0), DAY).unwrap();
    a.set_target("salt", Some(6.0), DAY).unwrap(); // the suggestion: not my own
    assert_eq!(
        saved(a),
        Some(json!({ "greens": 400.0, "micros": { "iron": 18.0 }, "fish": 3.0, "points": 45.0 }))
    );
    assert!(row(a, "greens").own && row(a, "n:iron").own && !row(a, "salt").own);
    let d = a.day(DAY).unwrap();
    let bars = d.balance.unwrap().sections;
    assert!(
        bars.iter()
            .flat_map(|s| &s.bars)
            .any(|b| b.key == "fish" && b.target == 3.0)
    );
    assert_eq!(d.points_budget, 45.0);

    for (key, v) in [
        ("greens", 5.0),
        ("colors", 9.0),
        ("salt", f64::NAN),
        ("n:iron", -1.0),
        ("hopp", 3.0),
    ] {
        assert!(a.set_target(key, Some(v), DAY).is_err(), "{key}");
    }
    a.set_target("n:iron", None, DAY).unwrap();
    assert!(!row(a, "n:iron").own);
    // other profile changes leave them alone, and resetting leaves the points
    goal(a, 2100.0, "balance");
    assert_eq!(row(a, "greens").value, 400.0);
    a.reset_targets().unwrap();
    assert_eq!(saved(a), Some(json!({ "points": 45.0 })));
    a.set_target("points", None, DAY).unwrap();
    assert_eq!((saved(a), row(a, "points").value), (None, 60.0));
}

#[test]
fn tools_are_kept_put_on_recipes_and_named_in_the_method() {
    let mut k = kitchen();
    let a = &mut k.app;
    let new = |name: &str, kind: &str| ToolView {
        id: None,
        name: name.into(),
        tool_type: kind.into(),
        type_name: String::new(),
        note: String::new(),
        recipes: vec![],
    };
    let pan = a.save_tool(&new(" stekpanna", "pans")).unwrap();
    let whisk = a.save_tool(&new("Visp", "utensils")).unwrap();
    for bad in [
        new("STEKPANNA", "bar"),
        new(" ", "bar"),
        new("Kniv", "hopp"),
        new("Kniv|vass", "knives"),
    ] {
        assert!(a.save_tool(&bad).is_err(), "{}", bad.name);
    }
    let names = |g: Vec<ToolGroup>| -> Vec<String> {
        g.into_iter()
            .flat_map(|g| {
                g.tools
                    .into_iter()
                    .map(move |t| format!("{}: {} {}", g.key, t.name, t.uses))
            })
            .collect()
    };
    assert_eq!(
        names(a.tools("").unwrap()),
        vec!["pans: Stekpanna 0", "utensils: Visp 0"]
    );

    // on a recipe, in order, how many
    let mut d = a.recipe_draft(Some(&k.pancakes)).unwrap();
    let on = |id: &str, quantity: Option<f64>| DraftTool {
        id: id.into(),
        name: String::new(),
        quantity,
    };
    d.tools = vec![on(&whisk, Some(1.0)), on(&pan, Some(2.0)), on(&pan, None)];
    d.method = "Vispa {mjölk} med {visp|vispen}.\nHetta upp {Stekpanna}.".into();
    a.save_recipe(&d).unwrap();
    let on_page = |a: &mut App| -> Vec<String> {
        a.recipe(&k.pancakes, None, None)
            .unwrap()
            .tools
            .into_iter()
            .map(|t| t.title)
            .collect()
    };
    assert_eq!(on_page(a), vec!["Visp", "Stekpanna ×2"]);
    let n = changes(a);
    let d = a.recipe_draft(Some(&k.pancakes)).unwrap();
    a.save_recipe(&d).unwrap();
    assert!(changes(a) - n <= 1); // at most when it was saved
    assert_eq!(names(a.tools("panna").unwrap()), vec!["pans: Stekpanna 1"]);

    // renamed: the method follows
    let mut t = a.tool(&pan).unwrap();
    assert_eq!(
        (t.type_name.as_str(), t.recipes.len()),
        ("Kastruller, pannor och grytor", 1)
    );
    t.name = "Gjutjärnspanna".into();
    t.note = "Ø 28 cm".into();
    a.save_tool(&t).unwrap();
    assert_eq!(
        text_of(a, &k.pancakes),
        "Vispa 6 dl mjölk med vispen. Hetta upp gjutjärnspanna."
    );

    // removed, and back again
    let gone = a.take_away("tool", &pan).unwrap();
    assert_eq!(on_page(a), vec!["Visp"]);
    assert!(a.tool(&pan).is_err());
    a.undo(gone).unwrap();
    assert_eq!(on_page(a), vec!["Visp", "Gjutjärnspanna ×2"]);
    // off the recipe
    let mut d = a.recipe_draft(Some(&k.pancakes)).unwrap();
    d.tools.remove(0);
    d.tools[0].quantity = Some(-1.0);
    assert!(a.save_recipe(&d).is_err());
    d.tools[0].quantity = None;
    a.save_recipe(&d).unwrap();
    assert_eq!(on_page(a), vec!["Gjutjärnspanna"]);
    assert!(a.tool(&whisk).unwrap().recipes.is_empty());
}

#[test]
fn worded_in_english_with_the_recipes_as_written() {
    use crate::food::format::{Lang, set_lang};
    let mut k = kitchen();
    set_lang(Lang::En);
    let a = &mut k.app;
    let r = a.recipe(&k.pancakes, Some(2.0), None).unwrap();
    assert_eq!(r.yield_text.as_deref(), Some("4 servings"));
    assert_eq!(r.nutrition.as_ref().unwrap().main[0].name, "Fat");
    assert!(
        lines(&r)
            .iter()
            .any(|l| l.contains("tbsp") && l.contains("rapsolja"))
    );
    let g = a.grocery(&k.milk).unwrap();
    assert_eq!(
        (g.path.as_str(), g.category.as_str()),
        ("Dairy & eggs", "Milk, cream and yoghurt")
    );
    assert!(super::tips::all_advice()[0].title.starts_with("Eat plenty"));
    // the text to edit, alternatives and units in either language
    let mut d = a.recipe_draft(Some(&k.pancakes)).unwrap();
    assert!(d.ingredients.contains("\nor 2 msk rapsolja"));
    let before = a.recipe(&k.pancakes, None, None).unwrap().kcal;
    a.save_recipe(&d).unwrap();
    assert_eq!(a.recipe(&k.pancakes, None, None).unwrap().kcal, before);
    d.lines = None;
    d.ingredients = "6 dl mjölk\n50 g smör\nor 2 tbsp rapsolja\n1 slice bread\nSalt".into();
    d.method = String::new();
    a.save_recipe(&d).unwrap();
    let list = a.save_list(None, "Shop").unwrap();
    a.add_list_item(&list, "2 dl mjölk").unwrap();
    let l = a.list(&list).unwrap();
    assert_eq!(
        (
            l.sections[0].name.as_str(),
            l.sections[0].items[0].name.as_str()
        ),
        ("Dairy & eggs", "mjölk")
    );
    // what is stored is the same in both
    set_lang(Lang::Sv);
    assert_eq!(a.list(&list).unwrap().sections[0].name, "Mejeri & ägg");
    let d = a.recipe_draft(Some(&k.pancakes)).unwrap();
    assert!(
        d.ingredients
            .contains("eller 2 msk rapsolja\n1 skiva bread"),
        "{}",
        d.ingredients
    );
}

// ---------------------------------------------------------------- syncing through a folder

/// A second device, new and empty.
fn another() -> (App, Dir) {
    let dir = Dir::new();
    (App::open(&dir.0).unwrap(), dir)
}
/// Every row of every table that syncs, as text.
fn everything(a: &App) -> Vec<String> {
    let db = a.store.conn();
    let mut out = vec![];
    let tables: Vec<String> = db
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT IN ('meta', 'crdt_op', 'crdt_clock', 'device') ORDER BY name")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(|r| r.unwrap())
        .collect();
    for t in tables {
        let mut st = db
            .prepare(&format!("SELECT * FROM \"{t}\" ORDER BY id"))
            .unwrap();
        let n = st.column_count();
        let mut rows = st.query([]).unwrap();
        while let Some(r) = rows.next().unwrap() {
            let cells: Vec<String> = (0..n)
                .map(|i| format!("{:?}", r.get::<_, rusqlite::types::Value>(i).unwrap()))
                .collect();
            out.push(format!("{t} {}", cells.join("|")));
        }
    }
    out
}
fn change_files(root: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(root.join("Frisk-synk/changes"))
        .unwrap()
        .flat_map(|d| std::fs::read_dir(d.unwrap().path()).unwrap())
        .map(|f| f.unwrap().path())
        .collect();
    v.sort();
    v
}

#[test]
fn devices_meet_in_a_folder() {
    let mut k = kitchen();
    let (mut b, _d) = another();
    let folder = Dir::new();
    let dir = folder.0.as_path();
    assert!(k.app.start_sync(&dir.join("nowhere"), None).is_err());
    k.app.start_sync(dir, Some("bm")).unwrap();
    let f = k.app.sync_folder().unwrap().unwrap();
    assert_eq!(
        (f.path.as_str(), f.bookmark.as_deref()),
        (dir.to_str().unwrap(), Some("bm"))
    );
    // a recipe with a photo
    let photo = k
        .app
        .draft_photo(&pixels([200, 0, 0, 255], 40, 30), 40, 30)
        .unwrap();
    let mut d = k.app.recipe_draft(Some(&k.pancakes)).unwrap();
    d.photos.push(photo);
    k.app.save_recipe(&d).unwrap();

    let r = k.app.sync(dir, "Laptop").unwrap();
    assert_eq!((r.changes, r.photos, r.waiting), (0, 0, false));
    // the other picks the folder in the folder: the same one
    b.start_sync(&dir.join("Frisk-synk"), None).unwrap();
    let r = b.sync(&dir.join("Frisk-synk"), "Phone").unwrap();
    assert!(r.changes > 50 && r.photos == 1 && !r.waiting && !r.newer);
    assert_eq!(everything(&k.app), everything(&b));
    assert!(b.recipe(&k.pancakes, None, None).unwrap().photos.len() == 1);

    // both change things, the same recipe too, before they meet again
    let mut d = b.recipe_draft(Some(&k.pancakes)).unwrap();
    d.title = "Tunna pannkakor".into();
    b.save_recipe(&d).unwrap();
    b.add_entry(DAY, "dinner", &eat("recipe", &k.pancakes, 1.0, None))
        .unwrap();
    k.app.rate(&k.pancakes, 5).unwrap();
    k.app
        .add_entry(DAY, "lunch", &quick("Korv", 300.0))
        .unwrap();
    for _ in 0..2 {
        k.app.sync(dir, "Laptop").unwrap();
        b.sync(dir, "Phone").unwrap();
    }
    assert_eq!(everything(&k.app), everything(&b));
    let r = k.app.recipe(&k.pancakes, None, None).unwrap();
    assert_eq!((r.title.as_str(), r.stars), ("Tunna pannkakor", 5));
    assert_eq!(
        k.app
            .day(DAY)
            .unwrap()
            .meals
            .iter()
            .map(|m| m.entries.len())
            .sum::<usize>(),
        2
    );

    // nothing new writes nothing
    let files = change_files(dir);
    k.app.sync(dir, "Laptop").unwrap();
    b.sync(dir, "Phone").unwrap();
    assert_eq!(change_files(dir), files);
    let v = k.app.sync_view(dir).unwrap();
    assert_eq!(
        v.devices
            .iter()
            .map(|d| (d.name.as_str(), d.here))
            .collect::<Vec<_>>(),
        vec![("Laptop", true), ("Phone", false)]
    );
    // the drive isn't mounted: nothing is made in its place
    let gone = Dir::new();
    assert!(b.sync(&gone.0, "Phone").is_err());
    assert_eq!(std::fs::read_dir(&gone.0).unwrap().count(), 0);
    b.stop_sync().unwrap();
    assert!(b.sync_folder().unwrap().is_none());
}

#[test]
fn a_folder_that_is_only_half_here_is_waited_for() {
    let mut k = kitchen();
    let folder = Dir::new();
    let dir = folder.0.as_path();
    k.app.start_sync(dir, None).unwrap();
    k.app.sync(dir, "A").unwrap();
    for n in ["Ett", "Två", "Tre"] {
        k.app.save_list(None, n).unwrap();
        k.app.sync(dir, "A").unwrap();
    }
    let files = change_files(dir);
    assert_eq!(files.len(), 4);
    let (mut b, _d) = another();
    b.start_sync(dir, None).unwrap();
    // the second file is cut short, a conflicted copy lies about
    let whole = std::fs::read(&files[1]).unwrap();
    std::fs::write(&files[1], &whole[..whole.len() / 2]).unwrap();
    std::fs::write(
        files[0].with_file_name("0000000001-0000000009 (conflicted copy).zip"),
        b"x",
    )
    .unwrap();
    assert!(b.sync(dir, "B").unwrap().waiting);
    assert!(b.lists().unwrap().is_empty()); // not Två or Tre without Ett
    // the last is not here at all
    std::fs::write(&files[1], &whole).unwrap();
    let last = std::fs::read(&files[3]).unwrap();
    std::fs::remove_file(&files[3]).unwrap();
    std::fs::rename(&files[2], dir.join("late")).unwrap();
    assert!(!b.sync(dir, "B").unwrap().waiting); // it can't know of more
    assert_eq!(b.lists().unwrap().len(), 1);
    std::fs::write(&files[3], &last).unwrap();
    assert!(b.sync(dir, "B").unwrap().waiting); // now it can
    std::fs::rename(dir.join("late"), &files[2]).unwrap();
    assert!(!b.sync(dir, "B").unwrap().waiting);
    assert_eq!(everything(&k.app), everything(&b));

    // from a newer Frisk: said, and what else there is still comes
    let mut c = kitchen();
    c.app.start_sync(dir, None).unwrap();
    c.app.sync(dir, "C").unwrap();
    let theirs = change_files(dir)
        .into_iter()
        .find(|f| !files.contains(f) && !f.to_str().unwrap().contains("conf"))
        .unwrap();
    let mut z = zip::ZipWriter::new(std::fs::File::create(&theirs).unwrap());
    z.start_file("changes", zip::write::SimpleFileOptions::default())
        .unwrap();
    std::io::Write::write_all(
        &mut z,
        br#"{"format":"frisk-changes","version":9,"schema":1,"device":"x","from":1,"to":1}"#,
    )
    .unwrap();
    z.finish().unwrap();
    k.app.save_list(None, "Fyra").unwrap();
    k.app.sync(dir, "A").unwrap();
    let r = b.sync(dir, "B").unwrap();
    assert!(r.newer && r.changes > 0);
}

#[test]
fn many_small_files_become_one() {
    let mut k = kitchen();
    let folder = Dir::new();
    let dir = folder.0.as_path();
    k.app.start_sync(dir, None).unwrap();
    let (mut b, _d) = another();
    b.start_sync(dir, None).unwrap();
    let mut most = 0;
    for i in 0..45 {
        k.app.save_list(None, &format!("Lista {i}")).unwrap();
        k.app.sync(dir, "A").unwrap();
        most = most.max(change_files(dir).len());
        if i == 30 {
            b.sync(dir, "B").unwrap();
        }
    }
    assert!(most <= 41 && change_files(dir).len() < 10);
    b.sync(dir, "B").unwrap();
    assert_eq!(everything(&k.app), everything(&b));
    let (mut c, _d) = another();
    c.start_sync(dir, None).unwrap();
    c.sync(dir, "C").unwrap();
    assert_eq!(everything(&k.app), everything(&c));
}

#[test]
fn a_restored_phone_does_not_reuse_its_numbers() {
    let mut k = kitchen();
    let folder = Dir::new();
    let dir = folder.0.as_path();
    k.app.start_sync(dir, None).unwrap();
    k.app.sync(dir, "A").unwrap();
    // the whole database as it was, with the device in it
    let old = Dir::new();
    let copy = old.0.join("frisk.db");
    k.app
        .store
        .conn()
        .execute("VACUUM INTO ?1", [copy.to_str().unwrap()])
        .unwrap();
    k.app.save_list(None, "Efter kopian").unwrap();
    k.app.sync(dir, "A").unwrap();
    let was = k.app.store.device().to_string();

    // restored and nothing done yet: it catches up as itself
    let twin = Dir::new();
    std::fs::copy(&copy, twin.0.join("frisk.db")).unwrap();
    let mut t = App::open(&twin.0).unwrap();
    t.sync(dir, "A").unwrap();
    assert_eq!(t.store.device(), was);
    assert_eq!(everything(&k.app), everything(&t));

    // restored and used before it synced: those changes are a new device's
    let mut r = App::open(&old.0).unwrap();
    r.save_list(None, "På den gamla kopian").unwrap();
    r.sync(dir, "A").unwrap();
    assert_ne!(r.store.device(), was);
    assert_eq!(r.lists().unwrap().len(), 2);
    k.app.sync(dir, "A").unwrap();
    assert_eq!(everything(&k.app), everything(&r));
    r.save_list(None, "Och en till").unwrap();
    r.sync(dir, "A").unwrap();
    k.app.sync(dir, "A").unwrap();
    assert_eq!(k.app.lists().unwrap().len(), 3);
    assert_eq!(everything(&k.app), everything(&r));
    // and it is still that device after a restart
    let id = r.store.device().to_string();
    drop(r);
    assert_eq!(App::open(&old.0).unwrap().store.device(), id);
}

#[test]
fn the_first_page_has_pictures_that_filter_and_rows() {
    let mut k = kitchen();
    let quick = k
        .app
        .save_recipe(&RecipeDraft {
            title: "Shake".into(),
            minutes: Some(5),
            tags: vec!["Dryck".into()],
            ingredients: "2 dl mjölk".into(),
            lines: None,
            ..k.app.recipe_draft(None).unwrap()
        })
        .unwrap();
    k.app.rate(&k.pancakes, 5).unwrap();
    let menu = k.app.save_collection(None, "Helgen", false, None).unwrap();
    k.app
        .add_to_collection(&menu, Some(&quick), "", None, None)
        .unwrap();
    let all = RecipeFilters::default();
    let home = k.app.browse(&all).unwrap().home.unwrap();
    assert_eq!(
        home.bubbles
            .iter()
            .map(|b| (&*b.kind, &*b.tag, b.count))
            .collect::<Vec<_>>(),
        [("tag", "Dryck", 1), ("tag", "Middag", 1)]
    );
    let titles = |kind: &str| -> Vec<String> {
        home.shelves
            .iter()
            .filter(|s| s.kind == kind)
            .flat_map(|s| s.cards.iter().map(|c| c.title.clone()))
            .collect()
    };
    assert_eq!(titles("quick"), ["Shake", "Pannkakor"]);
    assert_eq!(titles("top"), ["Pannkakor"]);
    // what one has saved is under Planera
    assert!(titles("fav").is_empty());
    let top = RecipeFilters {
        collection: Some("top".into()),
        ..all
    };
    let b = k.app.browse(&top).unwrap();
    assert_eq!((b.cards.len(), b.home.is_none()), (1, true));
    assert!(!b.cards[0].saved);
    // any one, or any in a category
    assert_eq!(k.app.random_recipe(Some("Dryck")).unwrap(), Some(quick));
    assert_eq!(k.app.random_recipe(Some("Soppa")).unwrap(), None);
    assert!(k.app.random_recipe(None).unwrap().is_some());
}

#[test]
fn a_recipe_shows_what_each_line_gives_and_what_a_swap_would() {
    let mut k = kitchen();
    let r = k.app.recipe(&k.pancakes, Some(8.0), None).unwrap();
    let l: Vec<_> = r.ingredients.iter().flat_map(|s| &s.lines).collect();
    // 12 dl milk, 100 g butter; the oil is only an alternative, salt has no amount
    assert_eq!(
        l.iter().map(|x| x.kcal).collect::<Vec<_>>(),
        [Some(720.0), Some(700.0), None, None]
    );
    assert_eq!((l[0].kinds, l[1].kinds), (true, false));
    assert_eq!(l[2].pick.as_deref(), Some("alt:2"));
    let d = k
        .app
        .line_draft("recipe", &k.pancakes, 1.0, None, Some(0), None)
        .unwrap();
    // 1.5 dl a serving, 20 kcal less per 100 g
    assert_eq!(
        d.kinds.iter().map(|x| &*x.delta).collect::<Vec<_>>(),
        ["", "−30 kcal"]
    );
    // the method names what is picked, and says which line each word is for
    let picks = k
        .app
        .pick_line("recipe", &k.pancakes, None, 1, "alt:2")
        .unwrap();
    let r = k.app.recipe(&k.pancakes, None, picks.as_deref()).unwrap();
    let fry = &r.method[0].steps[1].parts[1];
    assert_eq!(fry.text, "2 msk rapsolja");
    assert_eq!(fry.line.as_ref(), Some(&r.ingredients[0].lines[1].id));
    assert_eq!(r.swapped, ["rapsolja i stället för smör"]);
    let n = r.nutrition.unwrap();
    assert!(n.kj.is_none() && n.split.is_some());
}

#[test]
fn a_recipe_used_in_another_comes_with_its_lines_and_method() {
    let mut k = kitchen();
    let lunch = k
        .app
        .save_recipe(&RecipeDraft {
            title: "Lunch".into(),
            servings: "2".into(),
            ingredients: "2 pannkakor\n1 dl mjölk".into(),
            lines: None,
            method: "Stek {pannkakor}.\nDrick {mjölk}.".into(),
            ..k.app.recipe_draft(None).unwrap()
        })
        .unwrap();
    let line = k.app.recipe(&lunch, None, None).unwrap().ingredients[0].lines[0]
        .id
        .clone();
    k.app
        .store
        .write("ingredient", &line, &[("sub_recipe_id", json!(k.pancakes))])
        .unwrap();
    k.app.kitchen_changed();
    let r = k.app.recipe(&lunch, Some(4.0), None).unwrap();
    let sub = &r.ingredients[0].lines[0];
    // twice as much: 4 of the 4 servings, so all of the milk
    assert_eq!((&*sub.sub[0].amount, &*sub.sub[0].name), ("6 dl", "mjölk"));
    let m = &r.sub_methods[0];
    assert_eq!(
        (&*m.title, m.servings, m.in_steps, m.sections[0].steps.len()),
        ("Pannkakor", Some(4.0), true, 3)
    );
    let step = &r.method[0].steps[0].parts[1];
    assert_eq!(step.recipe_id.as_ref(), Some(&k.pancakes));
}

#[test]
fn a_recipe_is_edited_as_rows() {
    let mut k = kitchen();
    let mut d = k.app.recipe_draft(Some(&k.pancakes)).unwrap();
    let mut l = d.lines.take().unwrap();
    assert_eq!(
        l.iter()
            .map(|x| (&*x.shown_amount, &*x.shown_name, x.alternative))
            .collect::<Vec<_>>(),
        [
            ("6 dl", "mjölk", false),
            ("50 g", "smör", false),
            ("2 msk", "rapsolja", true),
            ("", "Salt", false)
        ]
    );
    // a range, words, a note; what can't be read is said
    l[0].amount = "2,5-3".into();
    l[0].unit = Some("l".into());
    l[0].note = " kall ".into();
    l[0] = k.app.check_line(l[0].clone()).unwrap();
    assert_eq!((&*l[0].shown_amount, &*l[0].note), ("2½–3 l", "kall"));
    l[1].amount = "mycket".into();
    assert!(k.app.check_line(l[1].clone()).is_err());
    l[1].amount = String::new();
    // something new, under a heading, first in line
    let hints = k.app.line_hints("vanilj", Some(&k.pancakes)).unwrap();
    assert_eq!(
        hints.iter().map(|h| &*h.kind).collect::<Vec<_>>(),
        ["new", "text"]
    );
    let blank = DraftLine {
        id: None,
        section: Some("Till servering".into()),
        amount: "1".into(),
        ..l[3].clone()
    };
    let new = k.app.choose_line(blank.clone(), hints[0].clone()).unwrap();
    assert_eq!(new.fresh.as_ref().unwrap().name, "Vanilj");
    // milk is in the library; the recipe itself can't be in it
    let h = k.app.line_hints("mjö", Some(&k.pancakes)).unwrap();
    assert_eq!((&*h[0].kind, &*h[0].name), ("grocery", "Mjölk"));
    assert!(
        k.app
            .line_hints("pann", Some(&k.pancakes))
            .unwrap()
            .iter()
            .all(|h| h.kind != "recipe")
    );
    let mut lines = vec![l[3].clone(), l[1].clone(), l[2].clone(), l[0].clone(), new];
    lines[3].section = Some("Till servering".into());
    d.lines = Some(lines.clone());
    k.app.save_recipe(&d).unwrap();
    let after = k.app.recipe_draft(Some(&k.pancakes)).unwrap();
    let got = after.lines.unwrap();
    assert_eq!(
        got.iter()
            .map(|x| (&*x.name, x.alternative, x.section.as_deref()))
            .collect::<Vec<_>>(),
        [
            ("Salt", false, None),
            ("Smör", false, None),
            ("rapsolja", true, None),
            ("Mjölk", false, Some("Till servering")),
            ("Vanilj", false, Some("Till servering"))
        ]
    );
    // the rows are the same ones, and the new one is in the library now
    assert_eq!(got[0].id, l[3].id);
    assert!(got[4].grocery_id.is_some());
    assert_eq!(k.app.library("vanilj", None).unwrap().len(), 1);

    // the method: what to put in it, and how it will look
    let tools = vec![DraftTool {
        id: "t".into(),
        name: "Stekpanna".into(),
        quantity: None,
    }];
    let one = editor::insert_text(&got, &tools, &[1], &[]);
    assert_eq!((&*one.text, one.own_lines), ("{Smör}", false));
    let many = editor::insert_text(&got, &tools, &[3, 5], &["Till servering".into()]);
    assert_eq!(
        (&*many.text, many.own_lines),
        ("## Till servering\n{Mjölk}\n{Stekpanna}", true)
    );
    let p = editor::preview_method("Häll {mjölk} i {stekpanna}. {Socker}", &got, &tools);
    assert_eq!(
        p[0].steps[0]
            .parts
            .iter()
            .filter(|x| x.reference)
            .map(|x| (&*x.text, x.unknown))
            .collect::<Vec<_>>(),
        [
            ("2½–3 l mjölk", false),
            ("stekpanna", false),
            ("{Socker}", true)
        ]
    );
    let (text, n) = editor::link_amounts("Häll i 2,5-3 l mjölk", &got, &tools);
    assert_eq!((&*text, n), ("Häll i {Mjölk}", 1));
}

#[test]
fn amounts_step_and_change_unit() {
    let up = |t: &str, u: &str| editor::step_amount(t, Some(u), 1);
    assert_eq!(
        (up("2", "st"), up("", "st"), up("100", "g"), up("2-3", "st")),
        ("3".into(), "1".into(), "150".into(), "3-4".into())
    );
    assert_eq!(editor::step_amount("1", Some("st"), -1), "1");
    assert_eq!(editor::change_unit("7", Some("dl"), Some("l")), "0,7");
    assert_eq!(editor::change_unit("7", Some("dl"), Some("g")), "7");
}

#[test]
fn a_thing_on_a_list_is_changed() {
    let mut k = kitchen();
    let list = k.app.save_list(None, "Veckan").unwrap();
    let id = k.app.add_list_item(&list, "2 dl mjölk").unwrap();
    let d = k.app.list_item(&id).unwrap();
    assert_eq!(
        (&*d.name, &*d.amount, &*d.path, d.family.len()),
        ("Mjölk", "2", "Mejeri & ägg", 2)
    );
    // the light one instead, a litre of it
    let mut d = k
        .app
        .item_draft(ListItemDraft {
            grocery_id: Some(k.light.clone()),
            ..d
        })
        .unwrap();
    d.amount = "1".into();
    d.unit = Some("l".into());
    k.app.save_list_item(&d).unwrap();
    let l = k.app.list(&list).unwrap();
    let i = &l.sections[0].items[0];
    assert_eq!((&*i.name, &*i.amount), ("Lättmjölk", "1 l"));
    assert!(l.edited.is_some_and(|t| t > 1_700_000_000));
    // only words, put somewhere by hand: there the next time too
    let mut d = k
        .app
        .item_draft(ListItemDraft {
            grocery_id: None,
            ..d
        })
        .unwrap();
    d.name = "Servetter".into();
    d.section = "Bröd".into();
    k.app.save_list_item(&d).unwrap();
    k.app.add_list_item(&list, "2 servetter").unwrap();
    assert_eq!(k.app.list(&list).unwrap().sections.len(), 1);
    d.amount = "1-2".into();
    assert!(k.app.save_list_item(&d).is_err());
    // the library's names while typing, the amount kept
    let h = k.app.item_hints("3 dl mjö").unwrap();
    assert_eq!(h[0].name, "3 dl Mjölk");
    // two recipes asking the same thing are answered at once
    k.app
        .add_recipe_to_list(&list, &k.pancakes, 4.0, None)
        .unwrap();
    k.app
        .add_recipe_to_list(&list, &k.pancakes, 8.0, None)
        .unwrap();
    let c = k.app.list(&list).unwrap().choices;
    assert_eq!((c.len(), c[0].same.len()), (2, 1));
    k.app.pick_choice(&c[0].id, Some(0), true).unwrap();
    assert!(k.app.list(&list).unwrap().choices.is_empty());
    let before = k.app.list(&list).unwrap();
    let gone = k.app.take_away("list_all", &list).unwrap();
    assert!(k.app.list(&list).unwrap().sections.is_empty());
    k.app.undo(gone).unwrap();
    assert_eq!(k.app.list(&list).unwrap().sections, before.sections);
    // once is all
    k.app.undo(gone).unwrap();
    assert_eq!(k.app.list(&list).unwrap().sections, before.sections);
}

#[test]
fn the_library_is_a_tree_and_ranks_by_a_nutrient() {
    let mut k = kitchen();
    let dairy = |t: Vec<LibraryGroup>| t.into_iter().find(|g| g.key == "dairy").unwrap();
    let all = dairy(k.app.library_tree("").unwrap());
    let rows: Vec<_> = all
        .items
        .iter()
        .map(|i| (&*i.name, i.depth, i.uses))
        .collect();
    assert!(rows.contains(&("Mjölk", 0, 1)) && rows.contains(&("Lättmjölk", 1, 0)));
    // what is found, and what it is under
    let found = dairy(k.app.library_tree("lätt").unwrap());
    assert_eq!(
        found
            .items
            .iter()
            .map(|i| (&*i.name, i.hit))
            .collect::<Vec<_>>(),
        [("Mjölk", false), ("Lättmjölk", true)]
    );
    let r = k.app.library_rank("kcal", false, false, None, "").unwrap();
    assert_eq!((&*r[0].name, r[0].share), ("Smör", 1.0));
    let r = k
        .app
        .library_rank("protein", false, true, None, "")
        .unwrap();
    assert_eq!((&*r[0].name, &*r[0].value), ("Mjölk", "5,8 g"));
    assert!(
        k.app
            .library_rank("nonsense", false, false, None, "")
            .is_err()
    );
}

#[test]
fn what_is_taken_away_can_be_put_back_just_as_it_was() {
    let mut k = kitchen();
    // a recipe with its lines
    let a = &mut k.app;
    let gone = a.take_away("recipe", &k.pancakes).unwrap();
    assert!(a.recipe(&k.pancakes, None, None).is_err());
    a.undo(gone).unwrap();
    assert_eq!(
        a.recipe(&k.pancakes, None, None).unwrap().title,
        "Pannkakor"
    );

    // an ingredient others are under: they moved up and got its values
    a.delete_recipe(&k.pancakes).unwrap();
    let sour = add(a, "Filmjölk", None, Some(&k.milk));
    let gone = a.take_away("grocery", &k.milk).unwrap();
    assert!(a.grocery(&sour).unwrap().parent.is_none());
    a.undo(gone).unwrap();
    assert_eq!(a.grocery(&sour).unwrap().parent.unwrap().title, "Mjölk");
    assert!(a.grocery(&k.light).unwrap().is_kind);
    // its values are Mjölk's again, and follow them
    let mut d = a.grocery_draft(Some(&k.milk)).unwrap();
    d.kcal = Some(64.0);
    a.save_grocery(&d).unwrap();
    assert_eq!(kcal(a, &sour), Some(64.0));

    // what has been changed since stays changed
    let list = a.save_list(None, "Lördag").unwrap();
    let id = a.add_list_item(&list, "2 dl grädde").unwrap();
    let gone = a.take_away("list_item", &id).unwrap();
    a.save_list(Some(&list), "Söndag").unwrap();
    a.undo(gone).unwrap();
    let l = a.list(&list).unwrap();
    assert_eq!((&*l.name, l.left), ("Söndag", 1));

    // a list and a menu
    let menu = a
        .save_collection(None, "Vecka 30", true, Some("2026-W30"))
        .unwrap();
    for (kind, id) in [("list", &list), ("collection", &menu)] {
        let gone = a.take_away(kind, id).unwrap();
        assert!(a.list(&list).is_err() || a.collection(&menu, DAY).is_err());
        a.undo(gone).unwrap();
    }
    assert_eq!(a.list(&list).unwrap().left, 1);
    assert_eq!(a.collection(&menu, DAY).unwrap().name, "Vecka 30");
    // what was measured on a day, and one time of one thing
    a.set_weight(DAY, Some(80.5)).unwrap();
    a.save_body(DAY, Some(80.5), &[value("waist", Some(88.0))])
        .unwrap();
    let there = |a: &mut App| {
        let d = a.day(DAY).unwrap();
        (d.weight.map(|w| w.kg), d.measured.len())
    };
    for (kind, id, left) in [
        ("body", DAY.to_string(), (None, 0)),
        ("measure", format!("{DAY}/waist"), (Some(80.5), 0)),
        ("measure", format!("{DAY}/weight"), (None, 1)),
    ] {
        let gone = a.take_away(kind, &id).unwrap();
        assert_eq!(there(a), left);
        a.undo(gone).unwrap();
        assert_eq!(there(a), (Some(80.5), 1));
    }
    // what can't be taken away leaves nothing to undo
    assert!(a.take_away("recipe", "nope").is_err());
    assert!(a.take_away("moon", "x").is_err());
}

#[test]
fn a_place_comes_back_with_the_dishes_that_went_with_it() {
    let mut k = kitchen();
    let a = &mut k.app;
    let dish = |a: &mut App, name: &str| {
        let new = a.dish_draft(None, None).unwrap();
        a.save_dish(&DishDraft {
            place: "Max".into(),
            name: name.into(),
            source: "menu".into(),
            kcal: Some(500.0),
            ..new
        })
        .unwrap()
    };
    let (burger, wrap) = (dish(a, "Burgare"), dish(a, "Kycklingwrap"));
    a.delete_dish(&wrap).unwrap();
    let place = a.dish_view(&burger).unwrap().place_id;
    let gone = a.take_away("place", &place).unwrap();
    assert!(a.out("").unwrap().places.is_empty());
    a.undo(gone).unwrap();
    // and not the one taken away before
    let names: Vec<_> = a.place(&place, "").unwrap().dishes;
    assert_eq!(names.len(), 1);
    assert_eq!(names[0].name, "Burgare");
}

#[test]
fn one_search_finds_everything_one_can_eat() {
    let mut k = kitchen();
    let a = &mut k.app;
    let new = a.dish_draft(None, None).unwrap();
    a.save_dish(&DishDraft {
        place: "Mjölkbaren".into(),
        name: "Varm mjölk".into(),
        source: "menu".into(),
        kcal: Some(120.0),
        ..new
    })
    .unwrap();
    let titles = |l: &FoodList| l.rows.iter().map(|r| r.title.clone()).collect::<Vec<_>>();
    let f = a.food_search("mjölk").unwrap();
    // the pancakes are made with it
    assert_eq!(titles(&f.recipes), ["Pannkakor"]);
    assert_eq!(titles(&f.groceries), ["Mjölk", "Lättmjölk"]);
    assert_eq!(f.groceries.rows[0].kcal, Some(60.0));
    assert_eq!(titles(&f.out), ["Mjölkbaren", "Varm mjölk"]);
    assert_eq!(f.out.rows[1].detail, "Mjölkbaren");
    let none = a.food_search("  ").unwrap();
    assert_eq!(
        (none.recipes.count, none.groceries.count, none.out.count),
        (0, 0, 0)
    );

    // what I use: logged first, then what is in recipes
    a.add_entry(DAY, "lunch", &eat("grocery", &k.light, 1.0, Some("dl")))
        .unwrap();
    assert_eq!(
        titles(&a.my_groceries(10).unwrap())[..2],
        ["Lättmjölk", "Mjölk"]
    );
    let one = a.my_groceries(1).unwrap();
    assert!(one.count > 1 && one.rows.len() == 1);
    assert_eq!(a.my_dishes(10).unwrap().count, 0);
    let id = f.out.rows[1].id.clone();
    a.add_entry(DAY, "lunch", &eat("dish", &id, 1.0, None))
        .unwrap();
    assert_eq!(titles(&a.my_dishes(10).unwrap()), ["Varm mjölk"]);
}

#[test]
fn the_menu_shows_this_week_and_the_next_and_what_is_left_to_buy() {
    let mut k = kitchen();
    let a = &mut k.app;
    for w in ["2026-W51", "2026-W52", "2026-W53", "2027-W01"] {
        a.save_collection(None, w, true, Some(w)).unwrap();
    }
    a.save_collection(None, "Fest", false, None).unwrap();
    let done = a.save_list(None, "Klar").unwrap();
    let id = a.add_list_item(&done, "Salt").unwrap();
    a.check_list_item(&id, true).unwrap();
    let new = a.save_list(None, "Lördag").unwrap();
    let names = |v: Vec<NavItem>| v.into_iter().map(|x| x.name).collect::<Vec<_>>();
    let n = a.nav("2026-12-25").unwrap();
    assert_eq!(names(n.collections), ["2026-W52", "2026-W53"]);
    assert_eq!(names(n.lists), ["Lördag"]);
    a.add_list_item(&new, "Mjölk").unwrap();
    assert_eq!(a.nav("2027-01-01").unwrap().lists[0].left, 1);
    assert_eq!(
        names(a.nav("2027-01-01").unwrap().collections),
        ["2026-W53", "2027-W01"]
    );
}
