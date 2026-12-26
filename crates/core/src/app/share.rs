//! One recipe in a file, to give to someone else with Frisk: a zip with `recipe.json`
//! and its photos (`.frisk`, docs/ARCHITECTURE.md "Sharing a recipe").
//!
//! Unlike a backup it isn't merged change by change: it is added to what the person
//! has, as changes made here. Their own library comes first: an ingredient they have
//! is used as it is, and only those they lack come along. What is in the file is
//! someone else's, so nothing in it is taken for granted.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use super::backup::{DB, PHOTOS, zip_error};
use super::giveaway::to_give_away;
use super::photos::{Album, RECIPE, is_hash, read_crop};
use super::recipes::{kind_for, line_text};
use super::view::{PhotoView, SharedRecipe};
use super::{App, now, text};
use crate::Id;
use crate::food::categories::is_category;
use crate::food::editor::IngredientRow;
use crate::food::format::lang;
use crate::food::groceries::{Grocery, names_of};
use crate::food::nutrients::{NutritionSource, clean_json};
use crate::food::products::normalise_barcode;
use crate::food::recipe_nutrition::NData;
use crate::food::refs::rename_refs;
use crate::food::shopping::name_key;
use crate::food::yields::yield_text;
use crate::store::{Error, Fields, Result, new_id};

const FILE: &str = "recipe.json";
const FORMAT: &str = "frisk-recipe";
/// Raised when an older Frisk could no longer read the file rightly.
const VERSION: u32 = 1;
/// No recipe is near this; more is not unpacked.
const MAX_TEXT: u64 = 8 << 20;
const MAX_PHOTO: u64 = 32 << 20;
const MAX_PHOTOS: usize = 100;
const MAX_ITEMS: usize = 5000;
/// How far recipes are followed into each other, and ingredients to those above them.
const MAX_DEPTH: usize = 16;

#[derive(Serialize, Deserialize)]
struct Shared {
    format: String,
    version: u32,
    /// The one that was shared; the others are used in it.
    recipe: Id,
    recipes: Vec<Recipe>,
    #[serde(default)]
    groceries: Vec<Entry>,
    #[serde(default)]
    tools: Vec<Tool>,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Recipe {
    id: Id,
    title: String,
    description: Option<String>,
    servings: Option<f64>,
    servings_max: Option<f64>,
    yield_unit: Option<String>,
    minutes: Option<i64>,
    tags: Vec<String>,
    photos: Vec<Shot>,
    lines: Vec<Line>,
    steps: Vec<Step>,
    tools: Vec<Used>,
}

#[derive(Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub(super) struct Shot {
    pub id: Id,
    pub blob: String,
    pub turns: i64,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Line {
    id: Id,
    section: Option<String>,
    quantity_min: Option<f64>,
    quantity_max: Option<f64>,
    unit: Option<String>,
    name: String,
    note: Option<String>,
    shop_section: Option<String>,
    grocery: Option<Id>,
    recipe: Option<Id>,
    /// Which line (0, 1 …) this one can replace.
    alternative_of: Option<usize>,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Step {
    id: Id,
    section: Option<String>,
    text: String,
    numbered: bool,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Used {
    tool: Id,
    quantity: Option<f64>,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Tool {
    id: Id,
    name: String,
    tool_type: Option<String>,
    note: Option<String>,
}

/// An entry of the ingredient library.
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Entry {
    id: Id,
    name: String,
    plural: Option<String>,
    parent: Option<Id>,
    is_kind: bool,
    food_group: Option<String>,
    color: Option<String>,
    category: Option<String>,
    shop_section: Option<String>,
    nutrition: Option<Value>,
    nutrition_source: Option<String>,
    nutrition_note: Option<String>,
    nutrition_edited: Option<Value>,
    lmv_id: Option<i64>,
    lmv_name: Option<String>,
    brand: Option<String>,
    off_code: Option<String>,
    units: BTreeMap<String, f64>,
    barcodes: Vec<String>,
}

impl Line {
    fn row(&self) -> IngredientRow {
        IngredientRow {
            section: self.section.clone(),
            quantity_min: self.quantity_min,
            quantity_max: self.quantity_max,
            unit: self.unit.clone(),
            name: self.name.clone(),
            note: self.note.clone(),
            original: String::new(),
            shop_section: self.shop_section.clone(),
            grocery_id: None,
            new_grocery: None,
            plural: None,
            sub_recipe: None,
            alternative_of: self.alternative_of,
        }
    }
}

impl Recipe {
    /// What a person would call the recipe, for telling whether two are alike: not
    /// which ids its parts have, nor how its ingredients are known here.
    fn looks(&self) -> Value {
        let mut tags = self.tags.clone();
        tags.sort();
        json!([
            self.title,
            self.description,
            self.servings,
            self.servings_max,
            self.yield_unit,
            self.minutes,
            tags,
            self.photos
                .iter()
                .map(|p| json!([p.blob, p.turns]))
                .collect::<Vec<_>>(),
            self.lines
                .iter()
                .map(|l| json!([l.section, line_text(&l.row()).to_lowercase()]))
                .collect::<Vec<_>>(),
            self.steps
                .iter()
                .map(|s| json!([s.section, s.text.to_lowercase(), s.numbered]))
                .collect::<Vec<_>>(),
        ])
    }

    /// Makes sense of what came in a file: what can't be is left out.
    fn tidied(mut self) -> Recipe {
        let amount = |v: Option<f64>| v.filter(|n| n.is_finite() && *n >= 0.0);
        self.title = self.title.trim().to_string();
        self.servings = amount(self.servings).filter(|n| *n > 0.0);
        self.servings_max =
            amount(self.servings_max).filter(|m| self.servings.is_some_and(|s| *m > s));
        self.minutes = self.minutes.filter(|m| *m > 0);
        self.tags = std::mem::take(&mut self.tags)
            .iter()
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty())
            .collect();
        self.photos.retain(|p| is_hash(&p.blob));
        // an alternative is to a line above it that isn't one itself
        for i in 0..self.lines.len() {
            let of = self.lines[i]
                .alternative_of
                .filter(|a| *a < i && self.lines[*a].alternative_of.is_none());
            let l = &mut self.lines[i];
            l.alternative_of = of;
            l.quantity_min = amount(l.quantity_min);
            l.quantity_max = amount(l.quantity_max).filter(|_| l.quantity_min.is_some());
        }
        self
    }
}

/// What a file holds: the text, and each photo by its hash.
struct Opened {
    main: Recipe,
    others: HashMap<Id, Recipe>,
    groceries: HashMap<Id, Entry>,
    tools: HashMap<Id, Tool>,
    photos: HashMap<String, Vec<u8>>,
}

pub(super) fn not_ours(why: &str) -> Error {
    Error::Bad(format!("not a Frisk file: {why}"))
}

/// Writes a file to give away: a text and the photos it speaks of, by their hashes.
pub(super) fn pack(
    to: &Path,
    name: &str,
    text: &Value,
    photos: BTreeMap<String, Vec<u8>>,
) -> Result<()> {
    let mut z = ZipWriter::new(File::create(to)?);
    let put = |z: &mut ZipWriter<File>, name: &str, how, bytes: &[u8]| -> Result<()> {
        let options = SimpleFileOptions::default().compression_method(how);
        z.start_file(name, options).map_err(zip_error)?;
        Ok(z.write_all(bytes)?)
    };
    put(
        &mut z,
        name,
        CompressionMethod::Deflated,
        text.to_string().as_bytes(),
    )?;
    for (hash, bytes) in photos {
        let name = format!("{PHOTOS}{hash}");
        put(&mut z, &name, CompressionMethod::Stored, &bytes)?;
    }
    z.finish().map_err(zip_error)?;
    Ok(())
}

/// A file someone sent, being unpacked: nothing in it is taken for granted.
pub(super) struct Package {
    z: ZipArchive<File>,
    names: HashSet<String>,
    /// How many photos have come out of it.
    photos: usize,
}

impl Package {
    pub fn open(file: &Path) -> Result<Package> {
        let z = ZipArchive::new(File::open(file)?).map_err(zip_error)?;
        Ok(Package {
            names: z.file_names().map(str::to_string).collect(),
            z,
            photos: 0,
        })
    }

    pub fn has(&self, name: &str) -> bool {
        self.names.contains(name)
    }

    fn unpack(&mut self, name: &str, most: u64) -> Result<Vec<u8>> {
        let mut out = vec![];
        self.z
            .by_name(name)
            .map_err(zip_error)?
            .take(most + 1)
            .read_to_end(&mut out)?;
        if out.len() as u64 > most {
            return Err(not_ours("too large"));
        }
        Ok(out)
    }

    /// The text of a file of this format, no newer than this version.
    pub fn text(&mut self, name: &str, format: &str, version: u32) -> Result<Value> {
        let none = || not_ours("nothing to read");
        let raw: Value =
            serde_json::from_slice(&self.unpack(name, MAX_TEXT)?).map_err(|_| none())?;
        if raw["format"] != format {
            return Err(none());
        }
        if raw["version"]
            .as_u64()
            .is_none_or(|v| v > u64::from(version))
        {
            return Err(Error::Bad("newer".into()));
        }
        Ok(raw)
    }

    /// A photo by its hash; none when it isn't there, or isn't one.
    pub fn photo(&mut self, blob: &str) -> Result<Option<Vec<u8>>> {
        let name = format!("{PHOTOS}{blob}");
        if !is_hash(blob) || !self.has(&name) || self.photos >= MAX_PHOTOS {
            return Ok(None);
        }
        self.photos += 1;
        let bytes = self.unpack(&name, MAX_PHOTO)?;
        // its name is its hash, and it is a JPEG: anything else is not a photo of ours
        let good =
            blake3::hash(&bytes).to_hex().as_str() == blob && bytes.starts_with(b"\xff\xd8\xff");
        Ok(good.then_some(bytes))
    }
}

/// `None`: it is a Frisk file, but with everything in it (`merge_backup`).
fn read(file: &Path) -> Result<Option<Opened>> {
    let mut z = Package::open(file)?;
    if z.has(DB) {
        return Ok(None);
    }
    let raw = z.text(FILE, FORMAT, VERSION)?;
    let s: Shared = serde_json::from_value(raw).map_err(|_| not_ours("no recipe"))?;
    if s.recipes.len() + s.groceries.len() + s.tools.len() > MAX_ITEMS {
        return Err(not_ours("too large"));
    }
    let mut others: HashMap<Id, Recipe> = s
        .recipes
        .into_iter()
        .map(Recipe::tidied)
        // the id becomes part of others ("<recipe>/<tag>")
        .filter(|r| is_id(&r.id) && !r.title.is_empty())
        .map(|r| (r.id.clone(), r))
        .collect();
    let mut main = others
        .remove(&s.recipe)
        .ok_or_else(|| not_ours("no recipe"))?;
    let mut photos = HashMap::new();
    for r in std::iter::once(&mut main).chain(others.values_mut()) {
        for p in &r.photos {
            if photos.contains_key(&p.blob) {
                continue;
            }
            if let Some(bytes) = z.photo(&p.blob)? {
                photos.insert(p.blob.clone(), bytes);
            }
        }
        r.photos.retain(|p| photos.contains_key(&p.blob));
    }
    Ok(Some(Opened {
        main,
        others,
        groceries: s
            .groceries
            .into_iter()
            .filter(|g| is_id(&g.id) && !name_key(&g.name).is_empty())
            .map(|g| (g.id.clone(), g))
            .collect(),
        tools: s
            .tools
            .into_iter()
            .filter(|t| is_id(&t.id) && !name_key(&t.name).is_empty())
            .map(|t| (t.id.clone(), t))
            .collect(),
        photos,
    }))
}

pub(super) fn is_id(s: &str) -> bool {
    (1..=64).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

/// A file name for a recipe that every system takes: "Pannkakor.frisk".
pub fn share_name(title: &str) -> String {
    let clean: String = title
        .chars()
        .map(|c| {
            if c.is_control() || r#"/\:*?"<>|"#.contains(c) {
                ' '
            } else {
                c
            }
        })
        .take(60)
        .collect();
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let clean = clean.trim_matches(|c: char| c == '.' || c == ' ');
    format!("{}.frisk", if clean.is_empty() { "Recept" } else { clean })
}

fn too_deep(being_added: &HashMap<Id, Option<Id>>) -> bool {
    being_added.values().filter(|v| v.is_none()).count() > MAX_DEPTH
}

/// What adding a file's recipes has come to.
struct Adding<'a> {
    file: &'a Opened,
    /// The person's own library, with what has been added.
    mine: Vec<Grocery>,
    /// The file's ids -> theirs here. `None` while it is being added (it leads to itself).
    groceries: HashMap<Id, Option<Id>>,
    recipes: HashMap<Id, Option<Id>>,
    tools: HashMap<Id, Id>,
    /// Barcodes and lines' ids given out so far.
    taken: HashSet<Id>,
    out: Vec<Fields<'static>>,
}

impl App {
    // ------------------------------------------------------------ giving

    /// Writes a recipe with all it needs to `to`. Not my stars, nor what I have
    /// logged: only the recipe.
    pub fn share_recipe(&mut self, id: &str, to: impl AsRef<Path>) -> Result<()> {
        self.must_exist("recipe", id)?;
        let data = self.data()?;
        let mut photos = BTreeMap::new();
        let mut recipes = vec![];
        let mut wanted = vec![id.to_string()];
        let mut seen = HashSet::new();
        while let Some(r) = wanted.pop() {
            if !seen.insert(r.clone()) {
                continue;
            }
            let r = self.recipe_to_share(&r, &mut photos)?;
            for l in &r.lines {
                if let Some(sub) = &l.recipe
                    && self.must_exist("recipe", sub).is_ok()
                {
                    wanted.push(sub.clone());
                }
            }
            recipes.push(r);
        }
        let shared = Shared {
            format: FORMAT.into(),
            version: VERSION,
            recipe: id.into(),
            groceries: self.groceries_to_share(&recipes, &data)?,
            tools: self.tools_to_share(&recipes)?,
            recipes,
        };
        pack(to.as_ref(), FILE, &json!(shared), photos)
    }

    /// The photos of something, as they are given away: put in `photos` by their hashes.
    pub(super) fn shots(
        &self,
        album: Album,
        of: &str,
        photos: &mut BTreeMap<String, Vec<u8>>,
    ) -> Result<Vec<Shot>> {
        let mut out = vec![];
        for (image, _, blob, rotation, crop) in self.photo_rows(album, of)? {
            let Some(path) = self.photo(blob) else {
                continue;
            };
            let crop = read_crop(crop.as_deref());
            // one that can't be redrawn stays at home: it may show what was cut away
            let Ok((bytes, turns)) =
                to_give_away(std::fs::read(path)?, rotation.div_euclid(90), crop.as_ref())
            else {
                continue;
            };
            let blob = blake3::hash(&bytes).to_hex().to_string();
            out.push(Shot {
                id: image,
                blob: blob.clone(),
                turns,
            });
            photos.insert(blob, bytes);
        }
        Ok(out)
    }

    fn recipe_to_share(&self, id: &str, photos: &mut BTreeMap<String, Vec<u8>>) -> Result<Recipe> {
        let mut r = self.store.conn().query_row(
            "SELECT title, description, servings, servings_max, yield_unit, minutes FROM recipe WHERE id = ?1",
            [id],
            |r| {
                Ok(Recipe {
                    id: id.into(),
                    title: r.get::<_, Option<String>>(0)?.unwrap_or_default(),
                    description: r.get(1)?,
                    servings: r.get(2)?,
                    servings_max: r.get(3)?,
                    yield_unit: r.get(4)?,
                    minutes: r.get(5)?,
                    ..Recipe::default()
                })
            },
        )?;
        r.tags = self.tags_by_recipe()?.remove(id).unwrap_or_default();
        r.photos = self.shots(RECIPE, id, photos)?;
        r.lines = self
            .lines(id)?
            .into_iter()
            .map(|l| Line {
                id: l.id,
                section: l.row.section,
                quantity_min: l.row.quantity_min,
                quantity_max: l.row.quantity_max,
                unit: l.row.unit,
                name: l.row.name,
                note: l.row.note,
                shop_section: l.row.shop_section,
                grocery: l.row.grocery_id,
                recipe: l.row.sub_recipe,
                alternative_of: l.row.alternative_of,
            })
            .collect();
        r.steps = self
            .steps(id)?
            .into_iter()
            .map(|(id, s)| Step {
                id,
                section: s.section,
                text: s.text,
                numbered: s.numbered,
            })
            .collect();
        let mut st = self.store.conn().prepare_cached(
            "SELECT tool_id, quantity FROM recipe_tool WHERE recipe_id = ?1 AND deleted = 0 AND tool_id IS NOT NULL ORDER BY position",
        )?;
        r.tools = st
            .query_map([id], |t| {
                Ok(Used {
                    tool: t.get(0)?,
                    quantity: t.get(1)?,
                })
            })?
            .collect::<std::result::Result<_, _>>()?;
        Ok(r)
    }

    /// The library entries of the recipes' lines, and those above them, whose values
    /// they may have.
    fn groceries_to_share(&self, recipes: &[Recipe], data: &NData) -> Result<Vec<Entry>> {
        let mut out: Vec<Entry> = vec![];
        let mut wanted: Vec<Id> = recipes
            .iter()
            .flat_map(|r| r.lines.iter().filter_map(|l| l.grocery.clone()))
            .collect();
        let mut seen = HashSet::new();
        let mut st = self.store.conn().prepare_cached(
            "SELECT name, plural, parent_id, is_kind, food_group, color, category, shop_section, nutrition, nutrition_source, nutrition_note, nutrition_edited, lmv_id, lmv_name, brand, off_code
             FROM grocery WHERE id = ?1 AND deleted = 0",
        )?;
        let mut units = self.store.conn().prepare_cached(
            "SELECT unit, grams FROM grocery_unit WHERE grocery_id = ?1 AND deleted = 0 AND unit IS NOT NULL AND grams > 0",
        )?;
        while let Some(id) = wanted.pop() {
            if !seen.insert(id.clone()) {
                continue;
            }
            let mut rows = st.query([&id])?;
            let Some(r) = rows.next()? else { continue };
            let e = Entry {
                name: r.get::<_, Option<String>>(0)?.unwrap_or_default(),
                plural: r.get(1)?,
                parent: r.get(2)?,
                is_kind: r.get::<_, i64>(3)? != 0,
                food_group: r.get(4)?,
                color: r.get(5)?,
                category: r.get(6)?,
                shop_section: r.get(7)?,
                // as counted: one made of others goes with what it comes to
                nutrition: data
                    .entry(&id)
                    .and_then(|e| e.nutrition.as_ref())
                    .map(|n| json!(n)),
                nutrition_source: r.get(9)?,
                nutrition_note: r.get(10)?,
                nutrition_edited: super::json(r.get(11)?),
                lmv_id: r.get(12)?,
                lmv_name: r.get(13)?,
                brand: r.get(14)?,
                off_code: r.get(15)?,
                units: units
                    .query_map([&id], |u| Ok((u.get(0)?, u.get(1)?)))?
                    .collect::<std::result::Result<_, _>>()?,
                barcodes: self.barcodes(&id)?,
                id,
            };
            wanted.extend(e.parent.clone());
            out.push(e);
        }
        Ok(out)
    }

    fn tools_to_share(&self, recipes: &[Recipe]) -> Result<Vec<Tool>> {
        let used: HashSet<&Id> = recipes
            .iter()
            .flat_map(|r| r.tools.iter().map(|t| &t.tool))
            .collect();
        let mut st = self
            .store
            .conn()
            .prepare_cached("SELECT id, name, tool_type, note FROM tool WHERE deleted = 0")?;
        let all: Vec<Tool> = st
            .query_map([], |r| {
                Ok(Tool {
                    id: r.get(0)?,
                    name: r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                    tool_type: r.get(2)?,
                    note: r.get(3)?,
                })
            })?
            .collect::<std::result::Result<_, _>>()?;
        Ok(all.into_iter().filter(|t| used.contains(&t.id)).collect())
    }

    // ------------------------------------------------------------ receiving

    /// The recipe in a file, to look at before adding it. `None`: a Frisk file with
    /// everything in it, for `merge_backup`.
    pub fn look_at(&self, file: impl AsRef<Path>) -> Result<Option<SharedRecipe>> {
        let Some(f) = read(file.as_ref())? else {
            return Ok(None);
        };
        let r = &f.main;
        let state = if self.must_exist("recipe", &r.id).is_err() {
            "new"
        } else if self
            .recipe_to_share(&r.id, &mut BTreeMap::new())?
            .tidied()
            .looks()
            == r.looks()
        {
            "same"
        } else {
            "changed"
        };
        let photo = match r.photos.first() {
            Some(p) => {
                let dir = self.drafts();
                std::fs::create_dir_all(&dir)?;
                let path = dir.join(&p.blob);
                std::fs::write(&path, &f.photos[&p.blob])?;
                Some(PhotoView {
                    path: path.to_string_lossy().into_owned(),
                    quarter_turns: p.turns.rem_euclid(4),
                    crop: None,
                })
            }
            None => None,
        };
        let mut others: Vec<String> = f
            .others
            .values()
            .filter(|o| self.must_exist("recipe", &o.id).is_err())
            .map(|o| o.title.clone())
            .collect();
        others.sort_by(|a, b| crate::food::sv::cmp(a, b));
        Ok(Some(SharedRecipe {
            id: r.id.clone(),
            title: r.title.clone(),
            description: r.description.clone().unwrap_or_default(),
            photo,
            tags: r.tags.clone(),
            minutes: r.minutes,
            yield_text: yield_text(r.servings, r.servings_max, r.yield_unit.as_deref(), lang()),
            ingredients: r.lines.iter().map(|l| line_text(&l.row())).collect(),
            steps: r.steps.iter().filter(|s| s.numbered).count() as i64,
            others,
            state: state.into(),
        }))
    }

    /// Adds the recipe in a file; returns its id here. One that is here already is
    /// made like the file's, or, with `as_new`, left as it is with the file's beside it.
    pub fn add_shared(&mut self, file: impl AsRef<Path>, as_new: bool) -> Result<String> {
        let f = read(file.as_ref())?.ok_or_else(|| not_ours("no recipe"))?;
        let mut a = Adding {
            mine: self.groceries()?.to_vec(),
            file: &f,
            groceries: HashMap::new(),
            recipes: HashMap::new(),
            tools: HashMap::new(),
            taken: HashSet::new(),
            out: vec![],
        };
        let id = if as_new { new_id() } else { f.main.id.clone() };
        let photos_before = self.draft_photos(RECIPE, &id)?;
        self.add_recipe(&mut a, &f.main, &id)?;
        // a row never points at a photo that isn't there
        for (hash, bytes) in &f.photos {
            let to = self.blobs.join(hash);
            if !to.exists() {
                std::fs::write(to, bytes)?;
            }
        }
        self.store.write_changed(&a.out)?;
        self.drop_unused_photos(&photos_before)?;
        self.kitchen_changed();
        Ok(id)
    }

    /// The file's id for a part of `recipe` if it is free here, or that part's
    /// already: the same file added on two devices of mine then makes the same rows.
    fn part_id(&self, a: &mut Adding, tbl: &str, id: &str, recipe: &str) -> Result<Id> {
        let owner: Option<String> =
            self.one(&format!("SELECT recipe_id FROM {tbl} WHERE id = ?1"), [id])?;
        // a new recipe beside the old one shares nothing with it
        let same = a.file.main.id == recipe || a.file.others.contains_key(recipe);
        let free = is_id(id) && same && owner.is_none_or(|o| o == recipe);
        Ok(if free && a.taken.insert(format!("{tbl}/{id}")) {
            id.into()
        } else {
            new_id()
        })
    }

    fn add_recipe(&self, a: &mut Adding, r: &Recipe, id: &str) -> Result<()> {
        a.recipes.insert(r.id.clone(), None);
        let existing: Option<String> = self.one("SELECT slug FROM recipe WHERE id = ?1", [id])?;
        let live = self.must_exist("recipe", id).is_ok();
        let mut fields = vec![
            ("deleted", json!(0)),
            ("title", json!(r.title)),
            ("description", text(r.description.as_deref().unwrap_or(""))),
            ("servings", json!(r.servings)),
            ("servings_max", json!(r.servings_max)),
            ("yield_unit", text(r.yield_unit.as_deref().unwrap_or(""))),
            ("minutes", json!(r.minutes)),
            ("kind", json!(kind_for(&r.tags.iter().collect::<Vec<_>>()))),
            ("updated_at", json!(now())),
        ];
        if existing.is_none() {
            fields.push(("slug", json!(self.new_slug(&r.title)?)));
        }
        if !live {
            fields.push(("created_at", json!(now())));
        }
        a.out.push(("recipe", id.into(), fields));

        let mut kept: HashSet<(&str, Id)> = HashSet::new();
        for t in &r.tags {
            let key = format!("{id}/{t}");
            kept.insert(("recipe_tag", key.clone()));
            a.out.push((
                "recipe_tag",
                key,
                vec![
                    ("deleted", json!(0)),
                    ("recipe_id", json!(id)),
                    ("tag", json!(t)),
                ],
            ));
        }
        for (i, p) in r.photos.iter().enumerate() {
            let pid = self.part_id(a, "recipe_image", &p.id, id)?;
            kept.insert(("recipe_image", pid.clone()));
            a.out.push((
                "recipe_image",
                pid,
                vec![
                    ("deleted", json!(0)),
                    ("recipe_id", json!(id)),
                    ("position", json!(i)),
                    ("blob", json!(p.blob)),
                    ("rotation", json!(p.turns.rem_euclid(4) * 90)),
                    ("crop", Value::Null),
                ],
            ));
        }

        // ---- lines, each with the name it has here
        let mut ids: Vec<Id> = vec![];
        let was: Vec<String> = r.lines.iter().map(|l| l.name.clone()).collect();
        let mut names: Vec<String> = vec![];
        for (i, l) in r.lines.iter().enumerate() {
            let lid = self.part_id(a, "ingredient", &l.id, id)?;
            kept.insert(("ingredient", lid.clone()));
            let sub = match &l.recipe {
                Some(s) => self.add_sub_recipe(a, s)?,
                None => None,
            };
            let grocery = match &l.grocery {
                Some(g) if sub.is_none() => self.add_grocery(a, g)?,
                _ => None,
            };
            let name = grocery
                .as_ref()
                .and_then(|g| a.mine.iter().find(|m| m.id == *g))
                .map_or_else(|| l.name.clone(), |m| m.name.clone());
            let row = IngredientRow {
                name: name.clone(),
                alternative_of: None,
                ..l.row()
            };
            a.out.push((
                "ingredient",
                lid.clone(),
                vec![
                    ("deleted", json!(0)),
                    ("recipe_id", json!(id)),
                    ("position", json!(i)),
                    ("section", json!(l.section)),
                    ("quantity_min", json!(l.quantity_min)),
                    ("quantity_max", json!(l.quantity_max)),
                    ("unit", json!(l.unit)),
                    ("name", json!(name)),
                    ("note", json!(l.note)),
                    ("original", json!(line_text(&row))),
                    ("shop_section", json!(l.shop_section)),
                    ("grocery_id", json!(grocery)),
                    ("sub_recipe_id", json!(sub)),
                    ("alternative_of", json!(l.alternative_of.map(|o| &ids[o]))),
                ],
            ));
            ids.push(lid);
            names.push(name);
        }
        for (i, s) in r.steps.iter().enumerate() {
            let sid = self.part_id(a, "step", &s.id, id)?;
            kept.insert(("step", sid.clone()));
            a.out.push((
                "step",
                sid,
                vec![
                    ("deleted", json!(0)),
                    ("recipe_id", json!(id)),
                    ("position", json!(i)),
                    ("section", json!(s.section)),
                    ("text", json!(rename_refs(&s.text, &was, &names))),
                    ("numbered", json!(i64::from(s.numbered))),
                ],
            ));
        }
        for (i, u) in r.tools.iter().enumerate() {
            let Some(tool) = self.add_tool(a, &u.tool)? else {
                continue;
            };
            let key = format!("{id}/{tool}");
            if !kept.insert(("recipe_tool", key.clone())) {
                continue;
            }
            a.out.push((
                "recipe_tool",
                key,
                vec![
                    ("deleted", json!(0)),
                    ("recipe_id", json!(id)),
                    ("tool_id", json!(tool)),
                    ("position", json!(i)),
                    ("quantity", json!(u.quantity.filter(|q| *q > 0.0))),
                ],
            ));
        }

        // ---- what it had here and hasn't in the file
        for tbl in [
            "recipe_tag",
            "recipe_image",
            "ingredient",
            "step",
            "recipe_tool",
        ] {
            let mut st = self.store.conn().prepare(&format!(
                "SELECT id FROM {tbl} WHERE recipe_id = ?1 AND deleted = 0"
            ))?;
            for old in st.query_map([id], |r| r.get::<_, Id>(0))? {
                let old = old?;
                if !kept.contains(&(tbl, old.clone())) {
                    a.out.push((tbl, old, vec![("deleted", json!(1))]));
                }
            }
        }
        a.recipes.insert(r.id.clone(), Some(id.into()));
        Ok(())
    }

    /// A recipe used in another: mine if I have it, else the file's.
    fn add_sub_recipe(&self, a: &mut Adding, id: &str) -> Result<Option<Id>> {
        if let Some(done) = a.recipes.get(id) {
            return Ok(done.clone());
        }
        if self.must_exist("recipe", id).is_ok() {
            a.recipes.insert(id.into(), Some(id.into()));
            return Ok(Some(id.into()));
        }
        let file = a.file;
        let Some(r) = file.others.get(id).filter(|_| !too_deep(&a.recipes)) else {
            return Ok(None);
        };
        self.add_recipe(a, r, id)?;
        Ok(Some(id.into()))
    }

    /// The person's own entry for an ingredient, or the file's, added with those
    /// above it.
    fn add_grocery(&self, a: &mut Adding, id: &str) -> Result<Option<Id>> {
        if let Some(done) = a.groceries.get(id) {
            return Ok(done.clone());
        }
        let file = a.file;
        let g = file.groceries.get(id);
        let codes: Vec<String> = g
            .iter()
            .flat_map(|g| g.barcodes.iter().filter_map(|c| normalise_barcode(c)))
            .collect();
        let mut mine = a.mine.iter().find(|m| m.id == id).map(|m| m.id.clone());
        for c in &codes {
            if mine.is_none() {
                mine = self.find_barcode(c)?.grocery_id;
            }
        }
        let brand = |b: Option<&str>| b.map(name_key).unwrap_or_default();
        if let Some(g) = g
            && mine.is_none()
        {
            let k = name_key(&g.name);
            mine = a
                .mine
                .iter()
                .find(|m| {
                    names_of(m).iter().any(|n| name_key(n) == k)
                        && brand(m.brand.as_deref()) == brand(g.brand.as_deref())
                })
                .map(|m| m.id.clone());
        }
        if mine.is_some() {
            a.groceries.insert(id.into(), mine.clone());
            return Ok(mine);
        }
        let Some(g) = g else { return Ok(None) };
        a.groceries.insert(id.into(), None);
        let parent = match &g.parent {
            Some(p) if !too_deep(&a.groceries) => self.add_grocery(a, p)?,
            _ => None,
        };
        let nutrition = g.nutrition.as_ref().and_then(clean_json);
        let source = g.nutrition_source.as_ref().filter(|s| {
            match serde_json::from_value::<NutritionSource>(json!(s)) {
                Ok(NutritionSource::Zero) => true,
                Ok(_) => nutrition.is_some(),
                Err(_) => false,
            }
        });
        let name = g.name.trim().to_string();
        let category = g.category.clone().filter(|c| is_category(c));
        a.out.push((
            "grocery",
            id.into(),
            vec![
                ("deleted", json!(0)),
                ("name", json!(name)),
                ("plural", json!(g.plural)),
                ("parent_id", json!(parent)),
                ("is_kind", json!(i64::from(g.is_kind && parent.is_some()))),
                ("food_group", json!(g.food_group)),
                ("color", json!(g.color)),
                ("category", json!(category)),
                ("shop_section", json!(g.shop_section)),
                (
                    "nutrition",
                    json!(nutrition.as_ref().filter(|_| source.is_some())),
                ),
                ("nutrition_source", json!(source)),
                ("nutrition_note", json!(g.nutrition_note)),
                ("nutrition_edited", json!(g.nutrition_edited)),
                ("lmv_id", json!(g.lmv_id)),
                ("lmv_name", json!(g.lmv_name)),
                ("brand", json!(g.brand)),
                ("off_code", json!(g.off_code)),
                ("created_at", json!(now())),
            ],
        ));
        for (unit, grams) in &g.units {
            if unit.trim().is_empty() || !(*grams > 0.0 && *grams < 100_000.0) {
                continue;
            }
            a.out.push((
                "grocery_unit",
                format!("{id}/{unit}"),
                vec![
                    ("deleted", json!(0)),
                    ("grocery_id", json!(id)),
                    ("unit", json!(unit)),
                    ("grams", json!(grams)),
                ],
            ));
        }
        for c in codes {
            if a.taken.insert(format!("barcode/{c}")) {
                a.out.push((
                    "grocery_barcode",
                    c,
                    vec![("deleted", json!(0)), ("grocery_id", json!(id))],
                ));
            }
        }
        a.mine.push(Grocery {
            id: id.into(),
            name,
            plural: g.plural.clone(),
            parent_id: parent,
            is_kind: g.is_kind,
            food_group: g.food_group.clone(),
            color: g.color.clone(),
            category,
            shop_section: g.shop_section.clone().unwrap_or_else(|| "Övrigt".into()),
            brand: g.brand.clone(),
        });
        a.groceries.insert(id.into(), Some(id.into()));
        Ok(Some(id.into()))
    }

    fn add_tool(&self, a: &mut Adding, id: &str) -> Result<Option<Id>> {
        if let Some(done) = a.tools.get(id) {
            return Ok(Some(done.clone()));
        }
        let file = a.file;
        let mut mine = self.must_exist("tool", id).is_ok().then(|| id.to_string());
        let t = file.tools.get(id);
        if let Some(t) = t
            && mine.is_none()
        {
            let k = name_key(&t.name);
            let mut st = self.store.conn().prepare_cached(
                "SELECT id, name FROM tool WHERE deleted = 0 AND name IS NOT NULL ORDER BY id",
            )?;
            let all: Vec<(Id, String)> = st
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<std::result::Result<_, _>>()?;
            mine = all.into_iter().find(|m| name_key(&m.1) == k).map(|m| m.0);
        }
        if mine.is_none() {
            let Some(t) = t else { return Ok(None) };
            a.out.push((
                "tool",
                id.into(),
                vec![
                    ("deleted", json!(0)),
                    ("name", json!(t.name.trim())),
                    ("tool_type", json!(t.tool_type)),
                    ("note", json!(t.note)),
                ],
            ));
            mine = Some(id.into());
        }
        a.tools
            .extend(mine.iter().map(|m| (id.to_string(), m.clone())));
        Ok(mine)
    }
}
