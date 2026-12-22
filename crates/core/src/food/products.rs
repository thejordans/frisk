//! Products: things bought from a brand or a store, as library entries with a
//! brand and barcodes. Their values are usually copied from Open Food Facts (open
//! data, CC BY-SA / ODbL); looking them up is the one thing that needs the
//! network. Ported from Food's `src/lib/products.ts` (Food's ARCHITECTURE,
//! "Products and barcodes").

use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::groceries::Grocery;
use super::nutrients::{Nutrition, Units, clean};

// ------------------------------------------------------------------ barcodes

/// GTIN check digit: the last digit makes the weighted sum (3, 1, 3 … from the right) a multiple of 10.
fn check_digit_ok(code: &str) -> bool {
    let d: Vec<u32> = code.chars().filter_map(|c| c.to_digit(10)).collect();
    let (last, body) = d.split_last().unwrap();
    let sum: u32 = body
        .iter()
        .rev()
        .enumerate()
        .map(|(i, x)| x * if i % 2 == 0 { 3 } else { 1 })
        .sum();
    (10 - sum % 10) % 10 == *last
}

/// A barcode as we store it: digits only; EAN-8, EAN-13 or GTIN-14 with a correct
/// check digit; UPC-A (12 digits) as the EAN-13 it is (a leading 0), so either
/// scan finds the product.
pub fn normalise_barcode(v: &str) -> Option<String> {
    let code: String = v
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .collect();
    if !(8..=14).contains(&code.len()) || !code.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    match code.len() {
        12 => check_digit_ok(&code).then(|| format!("0{code}")),
        // a GTIN-14 starting with 0 is an EAN-13 written longer; a camera reads the 13
        14 if code.starts_with('0') => check_digit_ok(&code).then(|| code[1..].to_string()),
        8 | 13 | 14 => check_digit_ok(&code).then_some(code),
        _ => None,
    }
}

// ------------------------------------------------------------------ Open Food Facts

pub const OFF_PRODUCT: &str = "https://world.openfoodfacts.org/api/v2/product";
/// Searching by name: Search-a-licious, their full-text search.
pub const OFF_SEARCH: &str = "https://search.openfoodfacts.org/search";
pub const OFF_FIELDS: &str = "code,product_name,product_name_sv,generic_name_sv,brands,quantity,product_quantity,product_quantity_unit,serving_size,serving_quantity,nutriments,image_front_small_url";

/// JavaScript's `encodeURIComponent`.
pub fn encode_uri_component(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
            out.push(b as char);
        } else {
            out += &format!("%{b:02X}");
        }
    }
    out
}

pub fn off_product_url(code: &str) -> String {
    format!(
        "{OFF_PRODUCT}/{}.json?fields={OFF_FIELDS}",
        encode_uri_component(code)
    )
}

static LUCENE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"[+\-!(){}\[\]^"~*?:\\/&|<>=]"#).unwrap());
static SPACES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").unwrap());

/// Swedish products matching the words, best first (Lucene syntax taken out).
pub fn off_search_url(q: &str) -> String {
    let words = SPACES
        .replace_all(&LUCENE.replace_all(q, " "), " ")
        .trim()
        .to_string();
    let query = format!("{words} countries:\"en:sweden\"");
    format!(
        "{OFF_SEARCH}?q={}&langs=sv,main&page_size=24&fields={OFF_FIELDS}",
        encode_uri_component(&query)
    )
}

pub fn off_page(code: &str) -> String {
    format!(
        "https://se.openfoodfacts.org/product/{}",
        encode_uri_component(code)
    )
}

/// A product as the add sheet shows it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OffProduct {
    pub code: String,
    pub name: String,
    pub brand: Option<String>,
    /// "1 l", "500 g", as printed.
    pub quantity: Option<String>,
    /// What the whole pack weighs (ml counted as g).
    pub pack_grams: Option<f64>,
    /// Sold by volume (ml, cl, l): 1 dl is counted as 100 g.
    pub liquid: bool,
    pub serving_grams: Option<f64>,
    /// Per 100 g, our keys; empty when it has none.
    pub nutrition: Nutrition,
    pub image: Option<String>,
}

/// Open Food Facts keeps every `<nutrient>_100g` in grams (vitamin C 0.006 = 6 mg),
/// energy in kcal and kJ, and alcohol in % vol: (their key, our key, factor).
const OFF_KEYS: &[(&str, &str, f64)] = &[
    ("fat", "fat", 1.0),
    ("saturated-fat", "satfat", 1.0),
    ("monounsaturated-fat", "monofat", 1.0),
    ("polyunsaturated-fat", "polyfat", 1.0),
    ("carbohydrates", "carbs", 1.0),
    ("sugars", "sugars", 1.0),
    ("added-sugars", "addedsugar", 1.0),
    ("fiber", "fiber", 1.0),
    ("proteins", "protein", 1.0),
    ("salt", "salt", 1.0),
    ("sodium", "sodium", 1000.0),
    ("alpha-linolenic-acid", "ala", 1.0),
    ("eicosapentaenoic-acid", "epa", 1.0),
    ("docosahexaenoic-acid", "dha", 1.0),
    ("cholesterol", "cholesterol", 1000.0),
    ("alcohol", "alcohol", 0.789), // % vol -> g per 100 ml
    ("vitamin-a", "vita", 1e6),
    ("vitamin-d", "vitd", 1e6),
    ("vitamin-e", "vite", 1000.0),
    ("vitamin-c", "vitc", 1000.0),
    ("vitamin-b1", "thiamin", 1000.0),
    ("vitamin-b2", "riboflavin", 1000.0),
    ("vitamin-pp", "niacin", 1000.0),
    ("vitamin-b6", "vitb6", 1000.0),
    ("vitamin-b9", "folate", 1e6),
    ("folates", "folate", 1e6),
    ("vitamin-b12", "vitb12", 1e6),
    ("calcium", "calcium", 1000.0),
    ("iron", "iron", 1000.0),
    ("magnesium", "magnesium", 1000.0),
    ("potassium", "potassium", 1000.0),
    ("phosphorus", "phosphorus", 1000.0),
    ("zinc", "zinc", 1000.0),
    ("selenium", "selenium", 1e6),
    ("iodine", "iodine", 1e6),
];

fn to_num(v: Option<&Value>) -> Option<f64> {
    let n = match v? {
        Value::Number(n) => n.as_f64()?,
        Value::String(s) => s.trim().replace(',', ".").parse().ok()?,
        _ => return None,
    };
    (n.is_finite() && n >= 0.0).then_some(n)
}

fn round4(v: f64) -> f64 {
    if v == 0.0 {
        return 0.0;
    }
    let d = 3 - v.abs().log10().floor() as i32;
    let f = 10f64.powi(d);
    (v * f).round() / f
}

fn tidy(s: Option<&Value>) -> String {
    match s {
        Some(Value::String(s)) => SPACES.replace_all(s.trim(), " ").into_owned(),
        _ => String::new(),
    }
}

static LANG_PREFIX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-z]{2}:").unwrap());
static WRITTEN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\sA-ZÅÄÖ]").unwrap());

/// A brand as people write it. Search-a-licious sends taxonomy tags ("xx:Matriket
/// Lidl", or a slug "xx:falkopings-mejeri"); the prefix goes, and a slug gets its
/// spaces and capitals back (not its å, ä and ö).
pub fn brand_name(s: &str) -> String {
    let t = SPACES.replace_all(s.trim(), " ");
    let b = LANG_PREFIX.replace(&t, "");
    if b.is_empty() || WRITTEN.is_match(&b) {
        return b.into_owned();
    }
    b.split('-')
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            c.next()
                .map(|f| f.to_uppercase().chain(c).collect::<String>())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Values per 100 g from Open Food Facts' nutriments (per serving when that's all there is).
pub fn off_nutrition(nm: Option<&Value>, serving_grams: Option<f64>) -> Nutrition {
    let Some(nm) = nm.and_then(Value::as_object) else {
        return Nutrition::new();
    };
    let get = |key: &str| -> Option<f64> {
        to_num(nm.get(&format!("{key}_100g"))).or_else(|| {
            let per = to_num(nm.get(&format!("{key}_serving")))?;
            serving_grams.filter(|s| *s > 0.0).map(|s| per * 100.0 / s)
        })
    };
    let mut raw = Nutrition::new();
    if let Some(kcal) = get("energy-kcal") {
        raw.insert("kcal".into(), round4(kcal));
    } else if let Some(kj) = get("energy-kj").or_else(|| get("energy")) {
        raw.insert("kcal".into(), round4(kj / 4.184));
    }
    for (off, ours, f) in OFF_KEYS {
        if raw.contains_key(*ours) {
            continue;
        }
        if let Some(v) = get(off) {
            raw.insert((*ours).into(), round4(v * f));
        }
    }
    clean(&raw)
}

static PACK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)([0-9]+(?:[.,][0-9]+)?)\s*(kg|g|mg|l|dl|cl|ml)\b").unwrap());

/// "1,5 l" -> (1500 g, liquid) (ml counted as g); `None` when it can't be read.
pub fn pack_size(
    quantity: Option<&str>,
    amount: Option<&Value>,
    unit: Option<&str>,
) -> Option<(f64, bool)> {
    let u = unit.unwrap_or("").to_lowercase();
    if let Some(n) = to_num(amount).filter(|n| *n > 0.0)
        && (u == "g" || u == "ml")
    {
        return Some((n, u == "ml"));
    }
    let c = PACK.captures(quantity?)?;
    let v: f64 = c[1].replace(',', ".").parse().ok()?;
    let (mult, liquid) = match c[2].to_lowercase().as_str() {
        "kg" => (1000.0, false),
        "g" => (1.0, false),
        "mg" => (0.001, false),
        "l" => (1000.0, true),
        "dl" => (100.0, true),
        "cl" => (10.0, true),
        _ => (1.0, true), // ml
    };
    let grams = v * mult;
    (grams > 0.0).then(|| ((grams * 10.0).round() / 10.0, liquid))
}

/// An Open Food Facts product (their JSON) in our terms; `None` when it has no name.
pub fn from_off(raw: &Value, code: Option<&str>) -> Option<OffProduct> {
    let name = [
        tidy(raw.get("product_name_sv")),
        tidy(raw.get("product_name")),
        tidy(raw.get("generic_name_sv")),
    ]
    .into_iter()
    .find(|s| !s.is_empty())?;
    let first_brand = match raw.get("brands") {
        Some(Value::Array(a)) => a.first().and_then(Value::as_str).unwrap_or("").to_string(),
        b => tidy(b).split(',').next().unwrap_or("").to_string(),
    };
    let brand = Some(brand_name(&first_brand)).filter(|b| !b.is_empty());
    let quantity = Some(tidy(raw.get("quantity"))).filter(|q| !q.is_empty());
    let size = pack_size(
        quantity.as_deref(),
        raw.get("product_quantity"),
        raw.get("product_quantity_unit").and_then(Value::as_str),
    );
    let serving = to_num(raw.get("serving_quantity"));
    let code_text = match raw.get("code") {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        _ => code.unwrap_or("").to_string(),
    };
    let image = raw
        .get("image_front_small_url")
        .and_then(Value::as_str)
        .filter(|u| u.starts_with("https://"))
        .map(str::to_string);
    Some(OffProduct {
        code: normalise_barcode(&code_text).unwrap_or(code_text),
        name,
        brand,
        quantity,
        pack_grams: size.map(|s| s.0),
        liquid: size.is_some_and(|s| s.1),
        serving_grams: serving.filter(|s| *s > 0.0 && *s < 5000.0),
        nutrition: off_nutrition(raw.get("nutriments"), serving),
        image,
    })
}

// ------------------------------------------------------------------ naming and placing

/// "Arla" + "Lättmjölk 0,5 %" -> "Arla Lättmjölk 0,5 %"; the brand isn't repeated
/// when the name has it, nor the part of it the name starts with ("Arla Ko" + "Ko
/// Mellanmjölk" -> "Arla Ko Mellanmjölk").
pub fn product_name(name: &str, brand: Option<&str>) -> String {
    let n = SPACES.replace_all(name.trim(), " ").into_owned();
    let b = SPACES
        .replace_all(brand.unwrap_or("").trim(), " ")
        .into_owned();
    let low = |s: &str| s.to_lowercase();
    if b.is_empty() || low(&n).contains(&low(&b)) {
        return n;
    }
    let bw: Vec<&str> = b.split(' ').collect();
    for i in 1..bw.len() {
        let tail = bw[i..].join(" ");
        if low(&n) == low(&tail) || low(&n).starts_with(&(low(&tail) + " ")) {
            return format!("{} {n}", bw[..i].join(" "));
        }
    }
    format!("{b} {n}")
}

fn words(s: &str) -> Vec<String> {
    s.to_lowercase()
        .split(|c: char| !(c.is_alphanumeric() || c == '%'))
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

/// The plain library entry a product most likely is: the longest entry name (or
/// plural) found as whole words in its name ("Arla Ko Lättmjölk 0,5 %" -> Lättmjölk).
/// Other products don't count.
pub fn guess_parent<'a>(name: &str, groceries: &'a [Grocery]) -> Option<&'a Grocery> {
    let text = format!(" {} ", words(name).join(" "));
    let mut best = None;
    let mut best_len = 0;
    for g in groceries.iter().filter(|g| g.brand.is_none()) {
        for n in std::iter::once(g.name.as_str()).chain(g.plural.as_deref()) {
            let nw = words(n).join(" ");
            if nw.len() > best_len && text.contains(&format!(" {nw} ")) {
                best = Some(g);
                best_len = nw.len();
            }
        }
    }
    best
}

/// Grams per unit a new product starts with: the pack ("förp"), and for drinks a dl.
pub fn product_units(pack_grams: Option<f64>, liquid: bool) -> Units {
    let mut out = Units::new();
    if let Some(p) = pack_grams.filter(|p| *p > 0.0 && *p <= 10000.0) {
        out.insert("förp".into(), p);
    }
    if liquid {
        out.insert("dl".into(), 100.0);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::nutrients::nutrition;
    use super::*;
    use pretty_assertions::assert_eq;
    use serde_json::json;

    #[test]
    fn barcodes() {
        assert_eq!(
            normalise_barcode("7310865004703").as_deref(),
            Some("7310865004703")
        );
        assert_eq!(
            normalise_barcode(" 7310 8650 04703 ").as_deref(),
            Some("7310865004703")
        );
        assert_eq!(normalise_barcode("96385074").as_deref(), Some("96385074"));
        assert_eq!(
            normalise_barcode("036000291452").as_deref(),
            Some("0036000291452")
        );
        assert_eq!(
            normalise_barcode("10012345678902").as_deref(),
            Some("10012345678902")
        );
        assert_eq!(
            normalise_barcode("07310865004703").as_deref(),
            Some("7310865004703")
        );
        assert_eq!(normalise_barcode("7310865004704"), None);
        assert_eq!(normalise_barcode("73108650047x3"), None);
        assert_eq!(normalise_barcode("1234567"), None);
        assert_eq!(normalise_barcode("12345678901"), None);
    }

    #[test]
    fn turns_their_grams_into_our_units() {
        let n = off_nutrition(
            Some(
                &json!({ "energy-kcal_100g": 39, "energy-kj_100g": 163, "fat_100g": 0.5, "saturated-fat_100g": 0.3, "carbohydrates_100g": 4.8, "sugars_100g": 4.8, "proteins_100g": 3.5, "salt_100g": 0.1, "vitamin-d_100g": 0.000001, "calcium_100g": 0.12, "vitamin-c_100g": 0.006 }),
            ),
            None,
        );
        for (k, v) in [
            ("kcal", 39.0),
            ("fat", 0.5),
            ("satfat", 0.3),
            ("carbs", 4.8),
            ("sugars", 4.8),
            ("protein", 3.5),
            ("salt", 0.1),
            ("vitd", 1.0),
            ("calcium", 120.0),
            ("vitc", 6.0),
        ] {
            assert_eq!(n[k], v, "{k}");
        }
    }

    #[test]
    fn works_out_kcal_from_kj_and_per_100_g_from_a_serving() {
        assert_eq!(
            off_nutrition(Some(&json!({ "energy-kj_100g": 418.4 })), None)["kcal"],
            100.0
        );
        assert_eq!(
            off_nutrition(Some(&json!({ "energy_100g": 836.8 })), None)["kcal"],
            200.0
        );
        let s = off_nutrition(
            Some(&json!({ "energy-kcal_serving": 60, "proteins_serving": 3 })),
            Some(30.0),
        );
        assert_eq!((s["kcal"], s["protein"]), (200.0, 10.0));
        assert_eq!(
            off_nutrition(Some(&json!({ "energy-kcal_serving": 60 })), None),
            Nutrition::new()
        );
    }

    #[test]
    fn counts_alcohol_and_drops_nonsense() {
        assert!(
            (off_nutrition(
                Some(&json!({ "energy-kcal_100g": 43, "alcohol_100g": 5 })),
                None
            )["alcohol"]
                - 3.945)
                .abs()
                < 0.001
        );
        assert_eq!(
            off_nutrition(
                Some(
                    &json!({ "energy-kcal_100g": 39, "fat_100g": -1, "sugars_100g": "x", "proteins_100g": 150 })
                ),
                None
            ),
            nutrition([("kcal", 39.0), ("kj", 163.0)])
        );
    }

    #[test]
    fn pack_sizes() {
        assert_eq!(
            pack_size(Some("1 l"), Some(&json!(1000)), Some("ml")),
            Some((1000.0, true))
        );
        assert_eq!(pack_size(Some("1,5 l"), None, None), Some((1500.0, true)));
        assert_eq!(pack_size(Some("33 cl"), None, None), Some((330.0, true)));
        assert_eq!(pack_size(Some("500 g"), None, None), Some((500.0, false)));
        assert_eq!(pack_size(Some("0.4kg"), None, None), Some((400.0, false)));
        assert_eq!(pack_size(Some("6 st"), None, None), None);
        assert_eq!(pack_size(None, None, None), None);
        assert_eq!(
            product_units(Some(1000.0), true),
            nutrition([("förp", 1000.0), ("dl", 100.0)])
        );
        assert_eq!(
            product_units(Some(400.0), false),
            nutrition([("förp", 400.0)])
        );
        assert_eq!(product_units(None, false), Units::new());
    }

    #[test]
    fn takes_the_swedish_name_the_first_brand_and_the_pack() {
        let raw = json!({
            "code": "7310865004703", "product_name": "Mellanmjölk", "product_name_sv": "Ko Ekologisk mellanmjölk 1,5 %",
            "brands": "Arla Ko,Arla", "quantity": "1 l", "product_quantity": "1000", "product_quantity_unit": "ml",
            "nutriments": { "energy-kcal_100g": 46, "proteins_100g": 3.5 }, "image_front_small_url": "https://images.openfoodfacts.org/x.jpg"
        });
        assert_eq!(
            from_off(&raw, None),
            Some(OffProduct {
                code: "7310865004703".into(),
                name: "Ko Ekologisk mellanmjölk 1,5 %".into(),
                brand: Some("Arla Ko".into()),
                quantity: Some("1 l".into()),
                pack_grams: Some(1000.0),
                liquid: true,
                serving_grams: None,
                nutrition: nutrition([("kcal", 46.0), ("kj", 192.0), ("protein", 3.5)]),
                image: Some("https://images.openfoodfacts.org/x.jpg".into()),
            })
        );
        assert_eq!(from_off(&json!({ "brands": "Arla" }), None), None);
        assert_eq!(
            from_off(
                &json!({ "product_name": "Mjölk", "brands": ["xx:wapno"] }),
                None
            )
            .unwrap()
            .brand
            .as_deref(),
            Some("Wapno")
        );
    }

    #[test]
    fn names_it_with_the_brand_once() {
        assert_eq!(product_name("Lättmjölk", Some("Arla")), "Arla Lättmjölk");
        assert_eq!(
            product_name("Arla Ko Lättmjölk", Some("Arla")),
            "Arla Ko Lättmjölk"
        );
        assert_eq!(product_name("Krossade tomater", None), "Krossade tomater");
        assert_eq!(
            product_name("Ko Ekologisk mellanmjölk", Some("Arla Ko")),
            "Arla Ko Ekologisk mellanmjölk"
        );
        assert_eq!(
            product_name("Kokosmjölk", Some("Arla Ko")),
            "Arla Ko Kokosmjölk"
        );
    }

    #[test]
    fn guesses_the_plain_entry_by_whole_words_longest_first() {
        let g = |id: &str, name: &str, plural: Option<&str>, brand: Option<&str>| Grocery {
            id: id.into(),
            name: name.into(),
            plural: plural.map(Into::into),
            brand: brand.map(Into::into),
            ..Default::default()
        };
        let lib = vec![
            g("1", "Mjölk", None, None),
            g("2", "Mellanmjölk", None, None),
            g("3", "Tomat", Some("Tomater"), None),
            g("4", "Krossade tomater", None, None),
            g("5", "Sås", None, None),
            g("6", "Arla Mellanmjölk", None, Some("Arla")),
        ];
        let id = |n: &str| guess_parent(n, &lib).map(|x| x.id.clone());
        assert_eq!(
            id("Arla Ko Ekologisk mellanmjölk 1,5 %").as_deref(),
            Some("2")
        );
        assert_eq!(
            id("ICA Krossade tomater med basilika").as_deref(),
            Some("4")
        );
        assert_eq!(id("Tomater i bitar").as_deref(), Some("3"));
        assert_eq!(id("Pastasås"), None);
    }

    #[test]
    fn brand_tags_back_into_names() {
        assert_eq!(brand_name("xx:falkopings-mejeri"), "Falkopings Mejeri");
        assert_eq!(brand_name("xx:Matriket Lidl"), "Matriket Lidl");
        assert_eq!(brand_name("xx:coop"), "Coop");
        assert_eq!(brand_name("Arla Ko"), "Arla Ko");
        assert_eq!(brand_name(""), "");
    }

    #[test]
    fn search_url_takes_lucene_out() {
        let u = off_search_url("mjölk (arla)");
        assert!(u.starts_with("https://search.openfoodfacts.org/search?q=mj%C3%B6lk%20arla%20countries%3A%22en%3Asweden%22&langs=sv,main"), "{u}");
    }
}
