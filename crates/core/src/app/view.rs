//! View models: what the app shows, already worded, counted and rounded where
//! that takes rules. Plain fields only, since they become Dart classes.
//! Keys ("breakfast", "protein") are named by the app in its own language.

// ---------------------------------------------------------------- the log

#[derive(Clone, Debug, PartialEq)]
pub struct DayView {
    pub day: String,
    pub meals: Vec<MealView>,
    pub kcal: f64,
    pub goal_kcal: Option<f64>,
    /// protein, carbs, fat
    pub macros: Vec<MacroView>,
    /// kcal | points | balance
    pub tracking: String,
    /// Whether kcal are shown too when tracking points or balance.
    pub show_kcal: bool,
    pub points: f64,
    pub points_budget: f64,
    /// Only when tracking balance.
    pub balance: Option<BalanceView>,
    /// The latest weighing on or before the day.
    pub weight: Option<WeightView>,
    /// What was measured with a tape on the day itself.
    pub measured: Vec<BodyValue>,
    /// What was trained.
    pub training: Vec<SessionRow>,
    /// How its week goes; none when one hasn't trained for a while.
    pub training_week: Option<TrainingWeek>,
    /// Some entry couldn't be fully counted.
    pub partly: bool,
    pub nutrition: Option<NutritionView>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MealView {
    /// breakfast | lunch | dinner | snack
    pub key: String,
    pub kcal: f64,
    pub points: f64,
    pub entries: Vec<EntryView>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EntryView {
    pub id: String,
    pub meal: String,
    /// recipe | grocery | dish | quick
    pub kind: String,
    /// The recipe, ingredient or dish it was, if any.
    pub of: Option<String>,
    pub title: String,
    pub amount: Option<f64>,
    pub unit: Option<String>,
    /// "1½ dl"; empty for quick entries. Portions are worded by the app.
    pub amount_text: String,
    pub kcal: Option<f64>,
    pub protein: Option<f64>,
    pub carbs: Option<f64>,
    pub fat: Option<f64>,
    pub points: f64,
    pub complete: bool,
    pub treat: bool,
    /// Colours of the plants in it.
    pub colors: Vec<String>,
    /// Ingredients were changed for this entry.
    pub changed: bool,
    /// What it was made with, as `NewEntry::picks`.
    pub picks: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MacroView {
    pub key: String,
    pub grams: f64,
    pub goal: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WeightView {
    pub day: String,
    pub kg: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BalanceView {
    pub score: f64,
    pub sections: Vec<BalanceSection>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BalanceSection {
    /// more | less | nutrients
    pub key: String,
    pub score: f64,
    pub max: f64,
    pub bars: Vec<BalanceBar>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BalanceBar {
    /// greens, wholegrain, sugar …, or "n:<nutrient>"
    pub key: String,
    /// The nutrient's name for "n:" bars; else empty (the app names the rest).
    pub name: String,
    /// more: fill it; less: stay under it.
    pub limit: bool,
    pub value: f64,
    pub target: f64,
    pub over: bool,
    /// Has something to try.
    pub more: bool,
    /// What is counted over the week: its days.
    pub days: Vec<BarDay>,
    pub colors: Vec<ColorView>,
    pub plants: Option<i64>,
    pub plants_of: Option<i64>,
    /// Grams of it that are processed meat.
    pub processed: Option<f64>,
    /// g | mg | µg
    pub unit: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NutrientRow {
    pub key: String,
    pub name: String,
    pub amount: String,
    /// Shown indented under the one above ("varav mättat fett").
    pub sub: bool,
    /// Of what an adult needs in a day ("12 %"); empty when that isn't said.
    pub ri: String,
}

/// Nutrition values as a package shows them, and what they are good for.
#[derive(Clone, Debug, PartialEq)]
pub struct NutritionView {
    pub kcal: f64,
    pub kj: Option<f64>,
    pub split: Option<EnergyShares>,
    pub main: Vec<NutrientRow>,
    pub more: Vec<NutrientRow>,
    /// Vitamins and minerals.
    pub micro: Vec<NutrientRow>,
    /// How nourishing for its energy: rich | good | fair | poor
    pub grade: Option<String>,
    pub treat: bool,
    pub rich_in: Vec<String>,
    pub much: Vec<String>,
}

/// Where the energy comes from, in %.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EnergyShares {
    pub protein: f64,
    pub fat: f64,
    pub carbs: f64,
    pub alcohol: f64,
}

/// Something that can be logged, in a search or among the recent.
#[derive(Clone, Debug, PartialEq)]
pub struct LogHit {
    /// recipe | grocery | dish | quick
    pub kind: String,
    pub id: Option<String>,
    pub title: String,
    /// Where it is ("Skafferi › Bönor", a restaurant).
    pub detail: String,
    pub kcal: Option<f64>,
    /// What `kcal` is for: portion | 100g | entry
    pub per: String,
    /// Recent ones: the amount last time.
    pub amount: Option<f64>,
    pub unit: Option<String>,
    pub protein: Option<f64>,
    pub carbs: Option<f64>,
    pub fat: Option<f64>,
}

/// What the amount sheet starts with.
#[derive(Clone, Debug, PartialEq)]
pub struct LogOptions {
    pub title: String,
    pub amount: f64,
    /// None: portions.
    pub unit: Option<String>,
    /// The units it can be logged in; empty for portions.
    pub units: Vec<String>,
    /// False: its values aren't known, so it can't be logged by amount.
    pub has_values: bool,
    /// Its ingredients can be changed for one entry (`entry_lines`).
    pub has_lines: bool,
    /// The kinds beside it (Mjölk, Lättmjölk …), itself among them; empty when there
    /// is only one.
    pub family: Vec<LinkView>,
}

/// What a recipe or a dish was made of, for the servings eaten.
#[derive(Clone, Debug, PartialEq)]
pub struct EntryLines {
    pub lines: Vec<EntryLine>,
    /// Something differs from the recipe.
    pub changed: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EntryLine {
    /// Which line it is (`line_draft`, `drop_line` …).
    pub at: i64,
    pub name: String,
    /// "1 st · 83 g"
    pub amount: String,
    pub kcal: Option<f64>,
    pub changed: bool,
    /// removed | not_counted | no_amount, or empty
    pub status: String,
}

/// A line being changed, or an ingredient being added (`at` None).
#[derive(Clone, Debug, PartialEq)]
pub struct LineDraft {
    pub at: Option<i64>,
    /// None: only words, or another recipe.
    pub grocery_id: Option<String>,
    pub name: String,
    /// For the servings eaten; None when it can't be said in the units.
    pub amount: Option<f64>,
    pub unit: String,
    pub units: Vec<String>,
    pub changed: bool,
    pub removed: bool,
    /// The recipe's "eller"; empty when there are none.
    pub alternatives: Vec<LineChoice>,
    /// Mjölk, Lättmjölk …; empty when there is only one.
    pub kinds: Vec<LineChoice>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LineChoice {
    /// For `pick_line`.
    pub key: String,
    pub name: String,
    pub selected: bool,
    /// What a serving changes by with it ("−120 kcal"); empty when nothing to speak of.
    pub delta: String,
}

/// Something to log: a recipe, an ingredient or a dish by amount, or a quick entry.
#[derive(Clone, Debug, PartialEq)]
pub struct NewEntry {
    /// recipe | grocery | dish | quick
    pub kind: String,
    pub id: Option<String>,
    pub amount: f64,
    pub unit: Option<String>,
    /// Quick entries:
    pub title: String,
    pub kcal: Option<f64>,
    pub protein: Option<f64>,
    pub carbs: Option<f64>,
    pub fat: Option<f64>,
    /// home | out | sweet
    pub tag: Option<String>,
    /// Recipes and built dishes: what it was made with (`pick_line`, `set_line` …).
    pub picks: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EntryPreview {
    pub kcal: Option<f64>,
    pub protein: f64,
    pub carbs: f64,
    pub fat: f64,
    pub complete: bool,
}

// ---------------------------------------------------------------- recipes

#[derive(Clone, Debug, PartialEq)]
pub struct RecipeCard {
    pub id: String,
    pub title: String,
    pub tags: Vec<String>,
    pub minutes: Option<i64>,
    pub kcal: Option<f64>,
    pub stars: Option<i64>,
    /// What the recipes are sorted by, per serving ("12,4 mg järn").
    pub value: Option<String>,
    /// For those who count points.
    pub points: Option<f64>,
    /// Colours of the plants in it, for those who count Balans.
    pub colors: Vec<String>,
    pub treat: bool,
    /// Nourishing for its energy: rich | good; else empty.
    pub grade: String,
    /// In any collection.
    pub saved: bool,
    /// The cover.
    pub photo: Option<PhotoView>,
}

/// What Recept shows: all of it must hold.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RecipeFilters {
    pub q: String,
    pub tags: Vec<String>,
    /// Library ids; each also finds what is under it (Bönor: Kidneybönor).
    pub ingredients: Vec<String>,
    /// At most.
    pub minutes: Option<i64>,
    /// A collection's id, or "fav" for any of them, "new" (the ten latest), "top" (the ten
    /// best).
    pub collection: Option<String>,
    /// az | rating | new | quick | most:iron | least:salt; "" is az.
    pub sort: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Browse {
    pub cards: Vec<RecipeCard>,
    /// Those picked, and those that still leave some recipe.
    pub tags: Vec<TagCount>,
    /// What is called what is typed: categories, ingredients, recipes.
    pub hints: Vec<SearchHint>,
    /// The ingredients picked.
    pub ingredients: Vec<FilterChoice>,
    /// The name of the collection picked; None for "fav".
    pub collection: Option<String>,
    /// The nutrient sorted by ("järn").
    pub sort_name: Option<String>,
    /// The first page's pictures and rows; none while something is searched or filtered.
    pub home: Option<Home>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SearchHint {
    /// tag | grocery | recipe
    pub kind: String,
    pub id: String,
    pub name: String,
    /// Where an ingredient is in the library.
    pub path: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Home {
    pub bubbles: Vec<Bubble>,
    pub shelves: Vec<Shelf>,
}

/// A round picture that filters.
#[derive(Clone, Debug, PartialEq)]
pub struct Bubble {
    /// quick | new | fav | tag
    pub kind: String,
    /// The category.
    pub tag: String,
    pub count: i64,
    pub photo: Option<PhotoView>,
}

/// A row of recipes.
#[derive(Clone, Debug, PartialEq)]
pub struct Shelf {
    /// fav | quick | top | new
    pub kind: String,
    pub cards: Vec<RecipeCard>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FilterChoice {
    pub id: String,
    pub name: String,
    /// How many recipes it would show.
    pub count: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TimeChoice {
    pub minutes: i64,
    pub count: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct IngredientChoice {
    pub id: String,
    pub name: String,
    pub count: i64,
    /// How far down in the library's tree.
    pub depth: i64,
}

/// A store section; without a name when searched.
#[derive(Clone, Debug, PartialEq)]
pub struct ChoiceSection {
    pub name: String,
    pub choices: Vec<IngredientChoice>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FilterChoices {
    /// With the filters as they are.
    pub shown: i64,
    pub tags: Vec<FilterChoice>,
    pub minutes: Vec<TimeChoice>,
    /// Whatever the time and collection.
    pub all: i64,
    /// new | top | fav
    pub special: Vec<FilterChoice>,
    pub collections: Vec<FilterChoice>,
    pub ingredients: Vec<ChoiceSection>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SortChoice {
    /// A nutrient: "most:" or "least:" goes before it.
    pub key: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SortChoices {
    pub most: Vec<SortChoice>,
    pub least: Vec<SortChoice>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PhotoView {
    pub path: String,
    /// Clockwise.
    pub quarter_turns: i64,
    pub crop: Option<CropBox>,
}

/// The part shown of a photo, as fractions of it once turned.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CropBox {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// A photo in the recipe editor. `id` None: picked now (`draft_photo`), kept only if
/// the recipe is saved.
#[derive(Clone, Debug, PartialEq)]
pub struct DraftPhoto {
    pub id: Option<String>,
    /// The file's hash.
    pub blob: String,
    /// None: the file isn't on this device.
    pub path: Option<String>,
    pub quarter_turns: i64,
    pub crop: Option<CropBox>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RecipeView {
    pub id: String,
    pub title: String,
    pub description: String,
    pub tags: Vec<String>,
    pub minutes: Option<i64>,
    /// "4 portioner" as written.
    pub yield_text: Option<String>,
    /// How many are shown now; 0 = it doesn't scale.
    pub servings: f64,
    pub step: f64,
    /// "portioner", for the servings shown.
    pub servings_label: String,
    pub stars: i64,
    pub photos: Vec<PhotoView>,
    pub ingredients: Vec<IngredientSection>,
    pub method: Vec<MethodSection>,
    /// "Grillplanka ×2"
    pub tools: Vec<LinkView>,
    /// Per serving.
    pub kcal: Option<f64>,
    pub nutrition: Option<NutritionView>,
    /// For those who count points.
    pub points: Option<f64>,
    /// What a serving brings to Balans, for those who count that.
    pub brings: Option<BringsView>,
    pub treat: bool,
    /// Grams of alcohol in a serving, of a drink.
    pub alcohol: Option<f64>,
    /// The whole recipe's kcal, when it is for several.
    pub total_kcal: Option<f64>,
    /// Lines that should count and couldn't.
    pub missing: Vec<MissingLine>,
    /// "kokosmjölk i stället för grädde"
    pub swapped: Vec<String>,
    /// The method of the recipes used in it.
    pub sub_methods: Vec<SubMethod>,
    /// How many of the lines could be counted.
    pub counted: i64,
    pub countable: i64,
    pub used_in: Vec<LinkView>,
    /// In any collection.
    pub saved: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LinkView {
    pub id: String,
    pub title: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct IngredientSection {
    pub name: Option<String>,
    pub lines: Vec<IngredientLine>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct IngredientLine {
    pub id: String,
    pub amount: String,
    pub name: String,
    pub note: Option<String>,
    /// An alternative to the line before it ("eller …").
    pub alternative: bool,
    /// Another recipe used here.
    pub recipe_id: Option<String>,
    pub grocery_id: Option<String>,
    /// The main line's place, for picking (`line_draft`).
    pub at: i64,
    /// There are alternatives or kinds to pick between (said on the main line).
    pub choices: bool,
    /// Counted: false for the alternatives not picked.
    pub used: bool,
    /// The kind it is counted as, when that isn't what the recipe says ("Lättmjölk").
    pub kind: Option<String>,
    /// There are kinds to choose between.
    pub kinds: bool,
    /// For the servings shown.
    pub kcal: Option<f64>,
    /// An alternative not used: `pick_line`'s word for using it, and what a serving
    /// changes by ("−120 kcal").
    pub pick: Option<String>,
    pub delta: String,
    /// What the recipe used here is made of.
    pub sub: Vec<IngredientLine>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MethodSection {
    pub name: Option<String>,
    pub steps: Vec<MethodStep>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MethodStep {
    /// None = a tip.
    pub number: Option<i64>,
    pub parts: Vec<MethodPart>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MethodPart {
    pub text: String,
    /// Stands for an ingredient or a tool: shown emphasised.
    pub reference: bool,
    /// The ingredient's line.
    pub line: Option<String>,
    /// A recipe used here, whose method there is (`sub_methods`).
    pub recipe_id: Option<String>,
    /// Points at nothing there is (only while editing).
    pub unknown: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TagCount {
    pub tag: String,
    pub count: i64,
}

/// A recipe as text, for the editor. `id` None = a new one.
#[derive(Clone, Debug, PartialEq)]
pub struct RecipeDraft {
    pub id: Option<String>,
    pub title: String,
    pub description: String,
    /// "4" or "3-4"
    pub servings: String,
    /// food::yields key
    pub yield_unit: String,
    pub minutes: Option<i64>,
    pub tags: Vec<String>,
    /// As text, one a line; or as `lines`, which then are what is saved.
    pub ingredients: String,
    pub lines: Option<Vec<DraftLine>>,
    pub method: String,
    pub tools: Vec<DraftTool>,
    /// All of them, the cover first: one left out is taken away when saved.
    pub photos: Vec<DraftPhoto>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DraftTool {
    pub id: String,
    pub name: String,
    /// None: one.
    pub quantity: Option<f64>,
}

// ---------------------------------------------------------------- tools

#[derive(Clone, Debug, PartialEq)]
pub struct ToolGroup {
    /// food::tools::TOOL_TYPES key
    pub key: String,
    pub name: String,
    pub tools: Vec<ToolRow>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ToolRow {
    pub id: String,
    pub name: String,
    /// How many recipes use it.
    pub uses: i64,
}

/// A tool, for its page and its form.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolView {
    /// None: a new one.
    pub id: Option<String>,
    pub name: String,
    pub tool_type: String,
    pub type_name: String,
    pub note: String,
    pub recipes: Vec<LinkView>,
}

// ---------------------------------------------------------------- the library

#[derive(Clone, Debug, PartialEq)]
pub struct GroceryRow {
    pub id: String,
    pub name: String,
    pub detail: String,
    pub kcal: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CategoryView {
    pub key: String,
    pub name: String,
    pub count: i64,
    /// The store section things in it usually are in.
    pub section: String,
    /// A plant: has a colour (Balans).
    pub color: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GroceryView {
    pub id: String,
    pub name: String,
    pub plural: Option<String>,
    pub path: String,
    /// What it is under, from the top.
    pub above: Vec<LinkView>,
    pub category: String,
    /// food::categories key
    pub category_key: String,
    /// In Balans: veg | fruit | … ; none when it isn't counted.
    pub color: Option<String>,
    pub treat: bool,
    pub brand: Option<String>,
    /// Per 100 g.
    pub nutrition: Option<NutritionView>,
    /// lmv | label | zero, or none
    pub source: Option<String>,
    /// The entry its values come from, when they aren't its own.
    pub inherited_from: Option<String>,
    /// The food in Livsmedelsverket's database, or the barcode, its values come from.
    pub source_name: Option<String>,
    /// What was changed by hand since ("Energi, Fett").
    pub by_hand: Vec<String>,
    /// "Ungefär: mozzarella"
    pub values_note: Option<String>,
    /// It has values of its own.
    pub own_values: bool,
    /// Where its own values can be taken from again.
    pub lmv_id: Option<i64>,
    pub off_code: Option<String>,
    /// "1 dl = 100 g"
    pub weights: Vec<String>,
    pub barcodes: Vec<String>,
    /// What it is under, and whether it is a kind of it.
    pub parent: Option<LinkView>,
    pub is_kind: bool,
    /// Right under it without being kinds of it (Vaniljsocker under Socker).
    pub under: Vec<LinkView>,
    /// What it is made of, when its values are counted from that.
    pub parts: Vec<PartLine>,
    /// How many recipes, dishes and other ingredients use it.
    pub uses: i64,
    pub kinds: Vec<LinkView>,
    /// The kind I usually use, of `kinds`.
    pub usual: Option<String>,
    pub recipes: Vec<LinkView>,
}

/// An ingredient's own values, for its editor. `id` None = a new one.
#[derive(Clone, Debug, PartialEq)]
pub struct GroceryDraft {
    pub id: Option<String>,
    pub name: String,
    /// "Gula lökar"
    pub plural: String,
    pub brand: String,
    /// food::categories key
    pub category: String,
    /// What it is under in the library, whose values it has when it has none itself.
    pub parent: Option<LinkView>,
    /// A kind of it: can be used where a recipe says the parent.
    pub is_kind: bool,
    /// red | orange | green | purple | white
    pub color: Option<String>,
    /// The store section; empty = the category's.
    pub shop_section: String,
    /// Label values per 100 g; all empty = keep what it has.
    pub kcal: Option<f64>,
    pub fat: Option<f64>,
    pub satfat: Option<f64>,
    pub carbs: Option<f64>,
    pub sugars: Option<f64>,
    pub fiber: Option<f64>,
    pub protein: Option<f64>,
    pub salt: Option<f64>,
    /// Alcohol in % vol; with it the energy may be left out and is worked out.
    pub alcohol_vol: Option<f64>,
    pub grams_per_dl: Option<f64>,
    pub grams_per_piece: Option<f64>,
    /// What a whole pack weighs.
    pub grams_per_pack: Option<f64>,
    /// "1 klyfta": other units; no grams = not known (any more).
    pub other_weights: Vec<UnitWeight>,
    // ---- a new one only:
    /// The barcode that leads to it.
    pub barcode: Option<String>,
    /// "1 l", as printed on it.
    pub printed_size: Option<String>,
    /// Everything its source knows of it (JSON), vitamins too: kept for what isn't changed
    /// by hand. From Livsmedelsverket with `lmv_id`, else from Open Food Facts.
    pub known_values: Option<String>,
    pub lmv_id: Option<i64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct UnitWeight {
    pub unit: String,
    pub grams: Option<f64>,
}

/// A food in Livsmedelsverket's database.
#[derive(Clone, Debug, PartialEq)]
pub struct LmvFood {
    pub nr: i64,
    pub name: String,
    /// Per 100 g.
    pub kcal: Option<f64>,
}

/// Values for an ingredient from elsewhere, to look at before they are taken.
#[derive(Clone, Debug, PartialEq)]
pub struct ValuesOffer {
    /// Livsmedelsverket's food and its name, or the barcode the values are found by.
    pub lmv_id: Option<i64>,
    pub name: String,
    /// JSON, everything.
    pub values: String,
    pub changes: Vec<ValueChange>,
    /// It would no longer be counted from what it is made of.
    pub ends_parts: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ValueChange {
    pub name: String,
    /// "–" when there is none.
    pub from: String,
    pub to: String,
    /// What is replaced was changed by hand.
    pub by_hand: bool,
}

/// What an ingredient is made of ("Gjord av").
#[derive(Clone, Debug, PartialEq)]
pub struct MadeOf {
    pub id: String,
    pub name: String,
    pub parts: Vec<PartDraft>,
    /// What it weighs when done, if it boils down.
    pub weight: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MadeOfCount {
    /// Per 100 g. None: it can't be counted.
    pub kcal: Option<f64>,
    pub protein: f64,
    pub carbs: f64,
    pub fat: f64,
    /// What the parts weigh together, when all have a weight.
    pub grams: Option<f64>,
    pub parts: Vec<PartCount>,
}

/// A barcode read or typed, and the library entry it leads to.
#[derive(Clone, Debug, PartialEq)]
pub struct BarcodeHit {
    pub code: String,
    pub grocery_id: Option<String>,
}

/// A product found by name in Open Food Facts.
#[derive(Clone, Debug, PartialEq)]
pub struct ProductHit {
    pub code: String,
    pub name: String,
    pub size: String,
    /// Per 100 g.
    pub kcal: Option<f64>,
}

// ---------------------------------------------------------------- eating out

#[derive(Clone, Debug, PartialEq)]
pub struct OutView {
    /// Where I ate last; empty while searching.
    pub lately: Vec<PlaceRow>,
    pub places: Vec<PlaceRow>,
    /// Only while searching.
    pub dishes: Vec<DishRow>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlaceRow {
    pub id: String,
    pub name: String,
    pub dishes: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DishRow {
    pub id: String,
    pub name: String,
    pub place: String,
    /// Per portion.
    pub kcal: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlaceView {
    pub id: String,
    pub name: String,
    pub note: String,
    /// All its dishes, also those not matching what is searched.
    pub count: i64,
    pub dishes: Vec<DishRow>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DishView {
    pub id: String,
    pub name: String,
    pub place_id: String,
    pub place: String,
    /// menu (the place says so) | built (from ingredients) | guess
    pub source: String,
    pub note: String,
    pub kcal: Option<f64>,
    /// Per portion.
    pub nutrition: Option<NutritionView>,
    /// Built: with what a restaurant adds.
    pub restaurant_extra: bool,
    pub parts: Vec<PartLine>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PartLine {
    pub name: String,
    pub amount: String,
    pub grocery_id: Option<String>,
    pub recipe_id: Option<String>,
    pub kcal: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DishDraft {
    pub id: Option<String>,
    /// The place's name; made if there is none.
    pub place: String,
    pub name: String,
    /// menu | built | guess
    pub source: String,
    pub note: String,
    /// Per portion, for menu and guess.
    pub kcal: Option<f64>,
    pub protein: Option<f64>,
    pub fat: Option<f64>,
    pub satfat: Option<f64>,
    pub carbs: Option<f64>,
    pub sugars: Option<f64>,
    pub fiber: Option<f64>,
    pub salt: Option<f64>,
    /// For built: more fat and salt, as restaurants cook.
    pub restaurant_extra: bool,
    pub parts: Vec<PartDraft>,
}

/// Something on the plate: an ingredient, or one of our recipes in portions.
#[derive(Clone, Debug, PartialEq)]
pub struct PartDraft {
    pub grocery_id: Option<String>,
    pub recipe_id: Option<String>,
    pub name: String,
    pub amount: f64,
    /// None: portions.
    pub unit: Option<String>,
    pub units: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DishCount {
    /// None: nothing on the plate counts yet.
    pub kcal: Option<f64>,
    pub protein: f64,
    pub carbs: f64,
    pub fat: f64,
    /// As the draft's parts.
    pub parts: Vec<PartCount>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PartCount {
    pub amount: String,
    pub kcal: Option<f64>,
    pub counted: bool,
}

// ---------------------------------------------------------------- collections

#[derive(Clone, Debug, PartialEq)]
pub struct CollectionSummary {
    pub id: String,
    pub name: String,
    /// menu (this week's and those to come) | other | past
    pub group: String,
    pub by_day: bool,
    /// The ISO week of a menu, if it is for one.
    pub week: Option<String>,
    pub week_number: Option<i64>,
    pub this_week: bool,
    pub count: i64,
    /// Up to four of its recipes' photos.
    pub photos: Vec<PhotoView>,
    /// How often the recipe asked about is in it.
    pub has: i64,
    /// The names of those it is shared with.
    pub shared: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CollectionView {
    pub id: String,
    pub name: String,
    pub by_day: bool,
    pub week: Option<String>,
    pub week_number: Option<i64>,
    /// Planned by day: "no day yet" and Monday–Sunday; else one with everything.
    pub days: Vec<CollectionDay>,
    /// Days left without a dish.
    pub empty_days: i64,
    /// Where a new dish goes unless told otherwise.
    pub next_day: Option<i64>,
    /// The friends it is shared with.
    pub shared: Vec<LinkView>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CollectionDay {
    /// 1 = Monday; null = no day.
    pub weekday: Option<i64>,
    pub date: Option<String>,
    pub today: bool,
    pub past: bool,
    pub items: Vec<CollectionItemView>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CollectionItemView {
    pub id: String,
    /// Null for a line of text ("Takeaway").
    pub recipe_id: Option<String>,
    pub title: String,
    pub minutes: Option<i64>,
    /// Per serving.
    pub kcal: Option<f64>,
    pub photo: Option<PhotoView>,
    pub weekday: Option<i64>,
    /// How many it is for; 0 = it doesn't scale.
    pub servings: f64,
    /// Set when it isn't as the recipe is written.
    pub own_servings: Option<f64>,
    pub step: f64,
    pub servings_label: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WeekChoice {
    pub week: String,
    pub number: i64,
    pub from: String,
    pub to: String,
    pub this_week: bool,
    /// The first one without a menu.
    pub suggested: bool,
}

// ---------------------------------------------------------------- shopping lists

#[derive(Clone, Debug, PartialEq)]
pub struct ListSummary {
    pub id: String,
    pub name: String,
    pub left: i64,
    pub total: i64,
    /// When it was changed last, in seconds since 1970.
    pub edited: Option<i64>,
    /// The names of those it is shared with.
    pub shared: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ShoppingList {
    pub id: String,
    pub name: String,
    /// By store section in walking order, what is ticked among the rest.
    pub sections: Vec<ListSection>,
    pub left: i64,
    pub ticked: i64,
    /// When it was changed last, in seconds since 1970.
    pub edited: Option<i64>,
    pub choices: Vec<ListChoiceView>,
    /// The friends it is shared with.
    pub shared: Vec<LinkView>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ListSection {
    pub name: String,
    pub items: Vec<ListItemView>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ListItemView {
    pub id: String,
    pub name: String,
    pub amount: String,
    pub checked: bool,
}

/// A recipe line with alternatives, waiting for one to be picked.
#[derive(Clone, Debug, PartialEq)]
pub struct ListChoiceView {
    pub id: String,
    pub recipe: String,
    pub options: Vec<String>,
    /// Other recipes waiting for the same choice.
    pub same: Vec<String>,
}

// ---------------------------------------------------------------- profile

#[derive(Clone, Debug, PartialEq)]
pub struct ProfileView {
    /// female | male
    pub sex: Option<String>,
    pub height: Option<f64>,
    pub birth_date: Option<String>,
    /// On the day asked for.
    pub age: Option<i32>,
    /// sedentary | light | moderate | active | very
    pub activity: String,
    /// kg a week
    pub pace: f64,
    pub protein_per_kg: f64,
    pub fat_pct: f64,
    /// The goals are worked out from the rest.
    pub auto: bool,
    /// Use the measured burn when there is one.
    pub adaptive: bool,
    /// kcal | points | balance
    pub tracking: String,
    pub show_kcal: bool,
    /// The goals in use (worked out or typed).
    pub kcal: Option<f64>,
    pub protein: Option<f64>,
    pub carbs: Option<f64>,
    pub fat: Option<f64>,
    pub goal_weight: Option<f64>,
    /// %
    pub goal_body_fat: Option<f64>,
    /// cm
    pub goal_waist: Option<f64>,
    pub weight: Option<WeightView>,
    /// Over the month up to the last weighing.
    pub weight_change: Option<WeightChange>,
    /// What's missing before goals can be worked out: sex, height, birth_date, weight.
    pub missing: Vec<String>,
    /// kcal a day by the formula, and moved towards what the log and weight say, when
    /// there is enough of them.
    pub burn: Option<f64>,
    pub measured_burn: Option<f64>,
    /// kcal a day at rest.
    pub resting: Option<f64>,
    /// The measurements followed (`food::body::Measure`), in the order they are shown.
    pub measures: Vec<String>,
    /// The lowest sensible goal was used instead of the pace asked for.
    pub floored: bool,
}

/// What Balans counts against, in its sections, and the points budget.
#[derive(Clone, Debug, PartialEq)]
pub struct TargetChoices {
    pub groups: Vec<TargetGroup>,
    pub points: TargetRow,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TargetGroup {
    /// more | less | nutrients
    pub key: String,
    pub rows: Vec<TargetRow>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TargetRow {
    /// greens, fish, sugarPct …, "n:iron", points
    pub key: String,
    /// A nutrient's; the app names the others.
    pub name: String,
    /// "g", "%", "mg", or empty for a number of something.
    pub unit: String,
    pub value: f64,
    pub suggested: f64,
    /// Not the suggestion.
    pub own: bool,
    pub min: f64,
    pub max: f64,
    /// A share of the energy goal, in grams a day.
    pub grams: Option<f64>,
}

// ---------------------------------------------------------------- the data

#[derive(Clone, Debug, PartialEq)]
pub struct DataCounts {
    pub recipes: i64,
    pub groceries: i64,
    pub log_entries: i64,
    pub photos: i64,
}

/// What a sync brought here.
#[derive(Clone, Debug, PartialEq)]
pub struct SyncReport {
    pub changes: i64,
    pub photos: i64,
    /// Something is still on its way to the folder.
    pub waiting: bool,
    /// Another device has a newer Frisk, whose changes this one can't read.
    pub newer: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SyncView {
    pub folder: String,
    /// When it last went well, UTC: "2026-12-23 14:05:00".
    pub at: Option<String>,
    /// This one first, then those last here most recently.
    pub devices: Vec<SyncDevice>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SyncDevice {
    pub name: String,
    /// When it was last here, about; UTC.
    pub at: String,
    /// This device.
    pub here: bool,
}

/// A device to talk to directly.
#[derive(Clone, Debug, PartialEq)]
pub struct Contact {
    /// Its key.
    pub node: String,
    pub name: String,
    /// Mine; else someone else's.
    pub own: bool,
    /// Where it was last (iroh's address, JSON).
    pub addr: Option<String>,
    /// When it was last talked to, UTC.
    pub met: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PeersView {
    /// What friends see me as.
    pub my_name: String,
    /// Another of my devices has removed this one.
    pub removed: bool,
    pub devices: Vec<Contact>,
    pub friends: Vec<FriendView>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FriendView {
    pub id: String,
    pub name: String,
    pub met: Option<String>,
    /// The names of what is shared with them.
    pub shares: Vec<String>,
}

/// The folder synced through, and on Apple's systems the leave to open it.
#[derive(Clone, Debug, PartialEq)]
pub struct SyncFolder {
    pub path: String,
    pub bookmark: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MergeReport {
    pub changes: i64,
    pub photos: i64,
}

/// A recipe in a file someone sent, before it is added.
#[derive(Clone, Debug, PartialEq)]
pub struct SharedRecipe {
    pub id: String,
    pub title: String,
    pub description: String,
    pub photo: Option<PhotoView>,
    pub tags: Vec<String>,
    pub minutes: Option<i64>,
    pub yield_text: Option<String>,
    /// As lines of text.
    pub ingredients: Vec<String>,
    pub steps: i64,
    /// Recipes used in it that come along (those not here already).
    pub others: Vec<String>,
    /// "new", "same" (here already, just like this) or "changed" (here, but not like this).
    pub state: String,
}

// ---------------------------------------------------------------- calendar and trends

/// A month's whole weeks, Monday first.
#[derive(Clone, Debug, PartialEq)]
pub struct CalendarView {
    pub tracking: String,
    /// What a day is judged by: the kcal goal, or the points budget.
    pub goal: Option<f64>,
    pub days: Vec<CalendarDay>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CalendarDay {
    pub day: String,
    /// Not a day of the weeks before or after.
    pub in_month: bool,
    /// None: nothing logged.
    pub kcal: Option<f64>,
    /// "within", "mid", "over" or "logged".
    pub dot: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TrendsView {
    /// Days in a row with something logged, up to today, and the best ever.
    pub streak: u32,
    pub best_streak: u32,
    /// Of the days picked.
    pub days: u32,
    pub logged: u32,
    pub longest: u32,
    /// A column is a week (its Monday), averaged over its logged days: over three months.
    pub weekly: bool,
    pub energy: Vec<TrendColumn>,
    /// Per logged day.
    pub kcal: Option<f64>,
    pub goal_kcal: Option<f64>,
    pub within_goal: Option<u32>,
    pub macros: Vec<MacroView>,
    /// Day by day, or week by week as `energy`.
    pub macro_days: Vec<MacroDay>,
    pub burn: Option<BurnView>,
    /// Average kcal Monday to Sunday; empty for less than two weeks.
    pub weekdays: Vec<Option<f64>>,
    /// Average kcal on a weekday and on a weekend day.
    pub workdays: Option<f64>,
    pub weekend_days: Option<f64>,
    /// How much more a weekend day has than a weekday.
    pub weekend: Option<f64>,
}

/// One slot of a chart: what was measured, and what smooths it.
#[derive(Clone, Debug, PartialEq)]
pub struct TrendColumn {
    pub day: String,
    pub value: Option<f64>,
    pub smooth: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WeightTrend {
    /// Every day picked.
    pub days: Vec<TrendColumn>,
    /// The latest weighing, as the scale said, and the trend, which pace and goal follow.
    pub kg: f64,
    pub trend: f64,
    /// kg a week.
    pub rate: Option<f64>,
    pub goal: Option<f64>,
    pub at_goal: bool,
    /// At this pace, when that is within two years, and a day in the month it falls in.
    pub weeks_left: Option<u32>,
    pub goal_day: Option<String>,
    pub average: f64,
    pub lowest: f64,
    pub highest: f64,
    pub way: Option<GoalWay>,
}

/// Kropp: the weight, what is measured, and what that says.
#[derive(Clone, Debug, PartialEq)]
pub struct BodyView {
    pub weight: Option<WeightTrend>,
    /// The latest there was by then, also when it is from before the days shown.
    pub last_weight: Option<WeightView>,
    /// Those followed, whether measured yet or not.
    pub measures: Vec<MeasureView>,
    /// Empty for someone who isn't grown up: the formulas are made from adults.
    pub worked: Vec<WorkedView>,
    /// The first day there is anything for.
    pub since: Option<String>,
}

/// A measurement followed: the latest, and how it has changed.
#[derive(Clone, Debug, PartialEq)]
pub struct MeasureView {
    /// `food::body::Measure`
    pub key: String,
    /// cm | %
    pub unit: String,
    pub value: Option<f64>,
    pub day: Option<String>,
    pub change: Option<MeasureChange>,
    pub goal: Option<f64>,
}

/// Since the first there is of the days shown.
#[derive(Clone, Debug, PartialEq)]
pub struct MeasureChange {
    pub by: f64,
    pub since: String,
}

/// Something worked out from the measurements.
#[derive(Clone, Debug, PartialEq)]
pub struct WorkedView {
    /// waist_height | body_fat | visceral
    pub key: String,
    pub value: Option<f64>,
    /// good | raised | high, where that can be said
    pub level: Option<String>,
    pub change: Option<MeasureChange>,
    pub goal: Option<f64>,
    /// What it takes that isn't there: measurements, or sex | height | birth_date | weight.
    pub needs: Vec<String>,
}

/// One of them over time: the curve, and each time it was measured, the newest first.
#[derive(Clone, Debug, PartialEq)]
pub struct MeasureHistory {
    pub key: String,
    pub unit: String,
    pub days: Vec<TrendColumn>,
    /// A slot is a week and not a day.
    pub weekly: bool,
    pub times: Vec<MeasureTime>,
    pub goal: Option<f64>,
    pub average: Option<f64>,
    pub lowest: Option<f64>,
    pub highest: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MeasureTime {
    pub day: String,
    pub value: f64,
}

/// What can be filled in for a day, with what there is and what there was before.
#[derive(Clone, Debug, PartialEq)]
pub struct BodyForm {
    pub weight: Option<f64>,
    pub weight_last: Option<WeightView>,
    pub fields: Vec<BodyField>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BodyField {
    pub key: String,
    pub unit: String,
    pub value: Option<f64>,
    pub last: Option<MeasureTime>,
}

/// A field as filled in; `None`: left empty.
#[derive(Clone, Debug, PartialEq)]
pub struct BodyValue {
    pub key: String,
    pub value: Option<f64>,
}

/// The way to the goal weight since the days picked began.
#[derive(Clone, Debug, PartialEq)]
pub struct GoalWay {
    pub from: f64,
    pub total: f64,
    /// Negative: further away.
    pub done: f64,
    pub share: f64,
}

/// What was eaten a day against what the scale says was burned.
#[derive(Clone, Debug, PartialEq)]
pub struct BurnView {
    pub eaten: f64,
    pub burned: f64,
    /// Days that look half logged, and don't count.
    pub half: u32,
    /// Week by week, when there is more than one.
    pub weeks: Vec<BurnWeek>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BurnWeek {
    pub day: String,
    pub eaten: f64,
    pub burned: f64,
}

/// What gave the most of something.
#[derive(Clone, Debug, PartialEq)]
pub struct SourcesView {
    pub total: String,
    pub top: Vec<SourceRow>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SourceRow {
    pub kind: String,
    pub id: Option<String>,
    pub title: String,
    pub amount: String,
    pub times: u32,
    pub share: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BalanceTrend {
    pub average: Option<f64>,
    pub days: Vec<TrendColumn>,
}

/// The copies made by themselves on this device.
#[derive(Clone, Debug, PartialEq)]
pub struct CopiesView {
    /// The newest first.
    pub copies: Vec<CopyView>,
    /// When a copy was last saved or sent by hand.
    pub exported: Option<String>,
    /// Time to remind that everything is only here.
    pub remind: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CopyView {
    pub file: String,
    /// None: made just before going back to another.
    pub day: Option<String>,
}

// ---------------------------------------------------------------- tips

#[derive(Clone, Debug, PartialEq)]
pub struct RecipeTip {
    pub id: String,
    pub title: String,
    /// Per serving.
    pub kcal: Option<f64>,
    /// fish | legumes | new_plants | colors | greens | nourishing, the most important first
    pub why: Vec<String>,
    /// Plants in it not eaten this week.
    pub new_plants: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FoodTip {
    pub id: String,
    pub name: String,
    /// red | orange | green | purple | white
    pub color: Option<String>,
    /// fish | legumes | color | plants
    pub why: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LogTips {
    pub recipes: Vec<RecipeTip>,
    pub foods: Vec<FoodTip>,
}

/// More about one of Balans' bars.
#[derive(Clone, Debug, PartialEq)]
pub struct BarTips {
    /// g, mg, µg … or days
    pub unit: String,
    /// Greens: the five colours, and which were eaten today.
    pub colors: Vec<ColorView>,
    /// Greens: different plants in the 7 days, and how many are good.
    pub plants: Option<i64>,
    pub plants_of: Option<i64>,
    /// Counted over the week: each of the 7 days, the oldest first.
    pub days: Vec<BarDay>,
    /// Red meat: how much of it was processed, g.
    pub processed: Option<f64>,
    pub recipes: Vec<LinkView>,
    pub foods: Vec<LinkView>,
    pub advice: Option<AdviceView>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ColorView {
    pub key: String,
    pub eaten: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BarDay {
    pub day: String,
    pub had: bool,
}

/// A piece of Livsmedelsverket's advice.
#[derive(Clone, Debug, PartialEq)]
pub struct AdviceView {
    pub title: String,
    pub text: String,
    /// How Balans follows it.
    pub measure: String,
    pub url: String,
}

/// What the menu shows besides the sections.
#[derive(Clone, Debug, PartialEq)]
pub struct NavView {
    /// Mine, as others see it; empty when not said.
    pub name: String,
    pub lists: Vec<NavItem>,
    pub collections: Vec<NavItem>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NavItem {
    pub id: String,
    pub name: String,
    pub by_day: bool,
    /// Things left to buy.
    pub left: i64,
}

/// What a serving brings to Balans.
#[derive(Clone, Debug, PartialEq)]
pub struct BringsView {
    /// Grams of vegetables and fruit.
    pub greens: f64,
    pub colors: Vec<String>,
    pub plants: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MissingLine {
    pub grocery_id: Option<String>,
    pub name: String,
    /// Values are missing; else a weight for the unit.
    pub values: bool,
}

/// A recipe used in another: how it is made, for the amount used.
#[derive(Clone, Debug, PartialEq)]
pub struct SubMethod {
    pub id: String,
    pub title: String,
    /// How much of it is used, in its own servings.
    pub servings: Option<f64>,
    pub sections: Vec<MethodSection>,
    /// A step of the recipe points at it: it is shown there, not first.
    pub in_steps: bool,
}

/// A recipe's ingredient in the editor.
#[derive(Clone, Debug, PartialEq)]
pub struct DraftLine {
    /// None: a new one.
    pub id: Option<String>,
    /// The heading it is under.
    pub section: Option<String>,
    /// "2", "2,5" or "2-3"; empty is no amount.
    pub amount: String,
    pub unit: Option<String>,
    pub name: String,
    pub plural: String,
    pub note: String,
    /// The library entry it is, or the recipe; neither: just words.
    pub grocery_id: Option<String>,
    pub recipe_id: Option<String>,
    /// A library entry to make when the recipe is saved.
    pub fresh: Option<FreshGrocery>,
    /// Can be used instead of the last line above that isn't an alternative.
    pub alternative: bool,
    pub shop_section: Option<String>,
    // ---- worked out (`check_line`):
    pub shown_amount: String,
    pub shown_name: String,
    /// Where it is in the library.
    pub path: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FreshGrocery {
    pub name: String,
    pub plural: String,
    /// food::categories key
    pub category: String,
    pub parent: Option<LinkView>,
    pub color: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LineHint {
    /// grocery | recipe | new | text
    pub kind: String,
    pub id: String,
    pub name: String,
    pub detail: String,
    /// A recipe that uses this one.
    pub blocked: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct InsertText {
    pub text: String,
    /// Not in the middle of a sentence.
    pub own_lines: bool,
}

/// Something on a shopping list, to change.
#[derive(Clone, Debug, PartialEq)]
pub struct ListItemDraft {
    pub id: String,
    pub name: String,
    pub grocery_id: Option<String>,
    pub path: String,
    pub amount: String,
    pub unit: Option<String>,
    /// Its place in the shop; the library says for what is in it.
    pub section: String,
    /// The kinds it can be instead, itself among them.
    pub family: Vec<LinkView>,
}

/// A kind of food in the library, with what is in it as a tree.
#[derive(Clone, Debug, PartialEq)]
pub struct LibraryGroup {
    pub key: String,
    pub name: String,
    pub count: i64,
    pub items: Vec<LibraryItem>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LibraryItem {
    pub id: String,
    pub name: String,
    pub brand: Option<String>,
    /// How far down in the tree.
    pub depth: i64,
    /// How many recipes use it.
    pub uses: i64,
    /// Per 100 g.
    pub kcal: Option<f64>,
    /// It is what is searched for, and not only on the way there.
    pub hit: bool,
}

/// Something to eat, whatever it is: a recipe, an ingredient, a dish eaten out (or a
/// place that has them).
#[derive(Clone, Debug, PartialEq)]
pub struct FoodRow {
    /// recipe | grocery | dish | place
    pub kind: String,
    pub id: String,
    pub title: String,
    /// Where it is, its brand, or its time.
    pub detail: String,
    /// Per portion, or per 100 g of an ingredient.
    pub kcal: Option<f64>,
    pub photo: Option<PhotoView>,
}

/// The first of something, and how many there are.
#[derive(Clone, Debug, PartialEq)]
pub struct FoodList {
    pub count: i64,
    pub rows: Vec<FoodRow>,
}

/// One search over everything one can eat.
#[derive(Clone, Debug, PartialEq)]
pub struct FoodSearch {
    pub recipes: FoodList,
    pub groceries: FoodList,
    /// Dishes eaten out, and the places called what is typed.
    pub out: FoodList,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RankRow {
    pub id: String,
    pub name: String,
    /// "12,4 mg"
    pub value: String,
    /// Of the most there is, 0-1.
    pub share: f64,
    pub category: String,
    pub kcal: Option<f64>,
}

/// Grams in a day; None when nothing was logged.
#[derive(Clone, Debug, PartialEq)]
pub struct MacroDay {
    pub day: String,
    pub protein: Option<f64>,
    pub fat: Option<f64>,
    pub carbs: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WeightChange {
    pub kg: f64,
    pub days: i64,
}

// ---------------------------------------------------------------------- training

/// Something to choose, by its key: a muscle, a group, an activity.
#[derive(Clone, Debug, PartialEq)]
pub struct KeyName {
    pub key: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ExerciseRow {
    pub id: String,
    pub name: String,
    /// "Rygg, Biceps"
    pub detail: String,
    pub photo: Option<PhotoView>,
    /// The day it was done last.
    pub last_day: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ExerciseGroup {
    pub key: String,
    pub name: String,
    pub rows: Vec<ExerciseRow>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ExerciseList {
    /// Made or changed by me, in a workout of mine, or done.
    pub mine: Vec<ExerciseRow>,
    /// All of them, by group: one can be in several.
    pub groups: Vec<ExerciseGroup>,
    pub count: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WorkoutRow {
    pub id: String,
    pub name: String,
    pub minutes: i64,
    pub exercises: i64,
    pub last_day: Option<String>,
    pub photo: Option<PhotoView>,
}

/// Workouts that go together ("Drag"); one group without a name when none has any.
#[derive(Clone, Debug, PartialEq)]
pub struct WorkoutGroup {
    pub name: String,
    pub rows: Vec<WorkoutRow>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TrainingSearch {
    pub workouts: Vec<WorkoutRow>,
    pub exercises: Vec<ExerciseRow>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ExerciseView {
    pub id: String,
    pub name: String,
    pub how: Vec<String>,
    pub link: Option<String>,
    pub photos: Vec<PhotoView>,
    pub groups: Vec<String>,
    pub main: Vec<KeyName>,
    pub also: Vec<KeyName>,
    pub variants: Vec<String>,
    /// The workouts it is in.
    pub workouts: Vec<LinkView>,
    /// The latest first.
    pub times: Vec<ExerciseTime>,
    /// How it has gone, for each way it has been counted; the latest first.
    pub ways: Vec<ExerciseWay>,
    /// One of Frisk's own.
    pub known: bool,
}

/// How an exercise has gone, counted in one way.
#[derive(Clone, Debug, PartialEq)]
pub struct ExerciseWay {
    /// reps | time | distance
    pub count: String,
    /// "62,5 kg × 6", and when.
    pub best: String,
    pub best_day: Option<String>,
    /// The best of each time, the first first: weight | reps | time | distance.
    pub curve: Vec<CurvePoint>,
    pub curve_of: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CurvePoint {
    pub day: String,
    pub value: f64,
}

/// One time an exercise was done.
#[derive(Clone, Debug, PartialEq)]
pub struct ExerciseTime {
    pub session: String,
    pub day: String,
    /// "60 kg × 8, 8, 7"
    pub text: String,
    /// "Ringar"
    pub variant: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ExerciseDraft {
    pub id: Option<String>,
    pub name: String,
    /// A step per line.
    pub how: String,
    pub link: String,
    /// Their names.
    pub groups: Vec<String>,
    /// Their keys.
    pub main: Vec<String>,
    pub also: Vec<String>,
    pub variants: Vec<String>,
    pub photos: Vec<DraftPhoto>,
}

/// What an exercise can be: to choose from.
#[derive(Clone, Debug, PartialEq)]
pub struct ExerciseChoices {
    /// The names of Frisk's groups and one's own.
    pub groups: Vec<String>,
    pub muscles: Vec<KeyName>,
    /// "1–3", "4–7" …
    pub ranges: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WorkoutView {
    pub id: String,
    pub name: String,
    pub note: String,
    pub photos: Vec<PhotoView>,
    pub groups: Vec<String>,
    /// About how long it takes.
    pub minutes: i64,
    pub exercises: i64,
    pub last_day: Option<String>,
    /// How many times it has been done.
    pub times: i64,
    pub parts: Vec<WorkoutPart>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WorkoutPart {
    pub name: String,
    /// "3 varv", "12 min", "10 varv, ett varje minut"; empty when done set by set.
    pub text: String,
    pub rows: Vec<WorkoutLine>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WorkoutLine {
    /// None: only words, or an exercise that is gone.
    pub exercise: Option<String>,
    pub title: String,
    /// "3 × 8–12 · vila 1:30"
    pub detail: String,
    pub note: String,
    pub photo: Option<PhotoView>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WorkoutDraft {
    pub id: Option<String>,
    pub name: String,
    pub note: String,
    pub groups: Vec<String>,
    pub photos: Vec<DraftPhoto>,
    pub parts: Vec<BlockDraft>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BlockDraft {
    pub id: Option<String>,
    pub name: String,
    /// sets | rounds | amrap | every
    pub mode: String,
    pub rounds: i64,
    pub seconds: i64,
    /// Between rounds.
    pub rest: i64,
    pub flow: bool,
    pub rows: Vec<RowDraft>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RowDraft {
    pub id: Option<String>,
    /// None: only words (`title`), which can have a time (`aim`).
    pub exercise: Option<String>,
    /// An exercise that isn't there yet, called `title`: made when what it is in is saved.
    pub fresh: bool,
    pub title: String,
    pub sets: i64,
    /// As it is written: "8–12", "30 s", "12/10/8".
    pub aim: String,
    /// None: by the reps.
    pub rest: Option<i64>,
    pub note: String,
    pub variant: Option<String>,
    pub sides: bool,
    pub weight: Option<f64>,
    /// reps | time | distance
    pub count: String,
    /// Of the exercise, to choose from.
    pub variants: Vec<String>,
    /// What `rest` is when it goes by the reps.
    pub auto_rest: i64,
    /// "3 × 8–12 · vila 1:30"
    pub detail: String,
}

/// How long to rest after how many reps.
#[derive(Clone, Debug, PartialEq)]
pub struct RestView {
    /// reps | time | distance
    pub count: String,
    /// "4–7", "30–60 s"; nothing for all of them.
    pub range: String,
    pub seconds: i64,
}

// ---------------------------------------------------------------------- while training

#[derive(Clone, Debug, PartialEq)]
pub struct TrainingView {
    pub title: String,
    pub day: String,
    /// None: without a workout.
    pub workout: Option<String>,
    /// Only a clock.
    pub timer: bool,
    /// Milliseconds since 1970, like all times here.
    pub started: i64,
    pub rows: Vec<TrainRow>,
    /// None: everything is done (or there is nothing yet).
    pub now: Option<TrainNow>,
    /// The clock of the set, the rest or the wait before it.
    pub clock: Option<ClockView>,
    /// The part's own clock: what is left of it, or of this round.
    pub part_clock: Option<ClockView>,
    /// The clocks stand still since then.
    pub paused: Option<i64>,
    /// The set done last, to correct while resting.
    pub last: Option<i64>,
    /// When, so one sees how long it has been.
    pub last_at: Option<i64>,
    /// What will happen by itself.
    pub alarms: Vec<AlarmView>,
    /// What a small place says, such as a locked phone: now, and then what comes after by
    /// itself.
    pub glance: Vec<GlanceView>,
}

/// A moment of a workout, in few words.
#[derive(Clone, Debug, PartialEq)]
pub struct GlanceView {
    /// "Bänkpress", "Vila"
    pub title: String,
    /// "Set 2 av 4 · 60 kg × 8"
    pub detail: String,
    pub clock: Option<ClockView>,
    /// When the next one comes by itself.
    pub ends: Option<i64>,
    /// What can be done with one tap: done | clock | skip | pause | go | stop, or nothing. And which
    /// set it is for, so that a tap that comes late does nothing to another.
    pub act: String,
    pub index: i64,
    /// What else can be: stop, or nothing.
    pub other: String,
}

/// A row of the workout, with its sets.
#[derive(Clone, Debug, PartialEq)]
pub struct TrainRow {
    pub group: i64,
    /// The part of the workout it is in.
    pub section: String,
    pub title: String,
    pub exercise: Option<String>,
    /// Done set by set, so there can be more or fewer.
    pub by_sets: bool,
    /// "Förra gången 60 kg × 8, 8, 7"
    pub last: String,
    /// The weight one had last with the exercise, to begin with when one adds a weight.
    pub weight: Option<f64>,
    pub sets: Vec<TrainSet>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TrainSet {
    pub index: i64,
    pub nr: i64,
    pub done: bool,
    pub skipped: bool,
    pub warm: bool,
    /// "8 × 60 kg"
    pub text: String,
    pub count: String,
    pub sides: bool,
    pub reps: Option<f64>,
    pub seconds: Option<f64>,
    pub meters: Option<f64>,
    pub weight: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TrainNow {
    pub index: i64,
    pub group: i64,
    /// The part of the workout it is in.
    pub section: String,
    pub title: String,
    /// None: only words.
    pub exercise: Option<String>,
    pub note: String,
    pub variant: Option<String>,
    pub photo: Option<PhotoView>,
    /// "4–7"; what to aim for.
    pub aim: String,
    pub nr: i64,
    /// 0: nobody knows how many.
    pub of: i64,
    /// The sets are rounds.
    pub round: bool,
    /// The part has a clock to start first.
    pub starts_part: bool,
    /// "12 min, så många varv du hinner"
    pub part_text: String,
    /// It has a clock.
    pub timed: bool,
    /// The first side is done.
    pub other_side: bool,
    /// "60 kg × 8, 8, 7"
    pub last: String,
    pub last_day: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ClockView {
    /// ready | down | up | rest | part | round
    pub kind: String,
    pub from: i64,
    pub until: Option<i64>,
    /// Enough: the least to aim for.
    pub mark: Option<i64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AlarmView {
    pub at: i64,
    /// go | mark | stop | end
    pub kind: String,
    pub title: String,
    pub body: String,
}

/// What a set says, to change.
#[derive(Clone, Debug, PartialEq)]
pub struct SetValues {
    pub reps: Option<f64>,
    pub seconds: Option<f64>,
    pub meters: Option<f64>,
    pub weight: Option<f64>,
    pub warm: bool,
}

/// How it went, before it is saved.
#[derive(Clone, Debug, PartialEq)]
pub struct TrainingSummary {
    pub title: String,
    pub seconds: f64,
    pub sets: i64,
    /// Lifted in all; none when no weight was.
    pub kg: Option<f64>,
    /// "Bänkpress: 62,5 kg × 6"
    pub bests: Vec<String>,
    /// Another exercise, more sets or fewer: the workout can be changed too.
    pub changed: bool,
    pub workout: bool,
}

/// Something in the log's day that was training.
#[derive(Clone, Debug, PartialEq)]
pub struct SessionRow {
    pub id: String,
    pub title: String,
    /// None: a workout.
    pub activity: Option<String>,
    pub sets: i64,
    pub minutes: i64,
    /// "5 km", as it was written.
    pub distance: Option<String>,
    pub kcal: Option<f64>,
    /// easy | ok | hard
    pub effort: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SessionView {
    pub id: String,
    pub day: String,
    pub title: String,
    pub activity: Option<String>,
    /// The workout it was, if it is there.
    pub workout: Option<String>,
    pub seconds: f64,
    pub distance: Option<String>,
    pub effort: Option<String>,
    pub note: String,
    pub kcal: Option<f64>,
    pub kg: Option<f64>,
    pub sets: i64,
    pub rows: Vec<SessionLine>,
}

/// An exercise as it was done.
#[derive(Clone, Debug, PartialEq)]
pub struct SessionLine {
    /// The part of the workout it was in.
    pub section: String,
    pub title: String,
    pub exercise: Option<String>,
    pub variant: Option<String>,
    /// "60 kg × 8, 8, 7"
    pub text: String,
    pub sets: Vec<SessionSet>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SessionSet {
    pub id: String,
    pub nr: i64,
    pub text: String,
    pub count: String,
    pub sides: bool,
    pub values: SetValues,
}

/// Something done without the app, or what can be changed of what was done with it.
#[derive(Clone, Debug, PartialEq)]
pub struct SessionDraft {
    pub id: Option<String>,
    pub day: String,
    /// None: a workout.
    pub activity: Option<String>,
    pub workout: Option<String>,
    pub title: String,
    pub minutes: i64,
    /// How far, in `unit` (`training::far`).
    pub distance: Option<f64>,
    pub unit: String,
    pub effort: String,
    pub note: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ActivityView {
    pub key: String,
    pub name: String,
    /// One may want to say how far.
    pub far: bool,
}

/// A week against the public advice: minutes that raise the pulse, and days of strength.
#[derive(Clone, Debug, PartialEq)]
pub struct TrainingWeek {
    pub minutes: f64,
    pub minutes_goal: f64,
    pub strength: i64,
    pub strength_goal: i64,
    pub sessions: Vec<WeekSession>,
}

/// What a session gave the week.
#[derive(Clone, Debug, PartialEq)]
pub struct WeekSession {
    pub id: String,
    pub title: String,
    pub day: String,
    /// Hard ones count twice.
    pub minutes: f64,
    pub strength: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TrainingTrends {
    /// How many times one trained.
    pub times: i64,
    pub minutes: f64,
    pub sets: i64,
    pub kg: Option<f64>,
    /// Weeks in the days picked, at least one.
    pub weeks: f64,
    /// A slot is a week, by its Monday.
    pub weekly: bool,
    pub by_minutes: Vec<TrendColumn>,
    pub by_times: Vec<TrendColumn>,
    /// Sets a week, the most first.
    pub muscles: Vec<SetsOf>,
    pub groups: Vec<SetsOf>,
    /// The exercises done more than once, the most often first.
    pub progress: Vec<ProgressRow>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SetsOf {
    pub key: String,
    pub name: String,
    pub sets: f64,
}

/// An exercise at the start of the days picked and at the end.
#[derive(Clone, Debug, PartialEq)]
pub struct ProgressRow {
    pub id: String,
    pub name: String,
    pub times: i64,
    pub from: String,
    pub to: String,
    /// More than it was.
    pub better: bool,
}

/// A workout in a file someone sent, before it is added.
#[derive(Clone, Debug, PartialEq)]
pub struct SharedWorkout {
    pub id: String,
    pub name: String,
    pub note: String,
    pub photo: Option<PhotoView>,
    pub minutes: i64,
    pub parts: Vec<WorkoutPart>,
    /// Exercises that come along, those one doesn't have.
    pub exercises: Vec<String>,
    /// There is one with the same id here: this becomes another beside it.
    pub here: bool,
}
