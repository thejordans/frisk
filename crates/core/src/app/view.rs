//! View models: what the app shows, already worded, counted and rounded where
//! that takes rules. Plain fields only, since they become Dart classes.
//! Keys ("breakfast", "protein") are named by the app in its own language.

// ---------------------------------------------------------------- the log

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
    /// Some entry couldn't be fully counted.
    pub partly: bool,
    pub nutrition: Vec<NutrientRow>,
}

pub struct MealView {
    /// breakfast | lunch | dinner | snack
    pub key: String,
    pub kcal: f64,
    pub points: f64,
    pub entries: Vec<EntryView>,
}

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
    /// Ingredients were changed for this entry.
    pub changed: bool,
    /// What it was made with, as `NewEntry::picks`.
    pub picks: Option<String>,
}

pub struct MacroView {
    pub key: String,
    pub grams: f64,
    pub goal: Option<f64>,
}

pub struct WeightView {
    pub day: String,
    pub kg: f64,
}

pub struct BalanceView {
    pub score: f64,
    pub sections: Vec<BalanceSection>,
}

pub struct BalanceSection {
    /// more | less | nutrients
    pub key: String,
    pub score: f64,
    pub max: f64,
    pub bars: Vec<BalanceBar>,
}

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
}

pub struct NutrientRow {
    pub key: String,
    pub name: String,
    pub amount: String,
    /// Shown indented under the one above ("varav mättat fett").
    pub sub: bool,
}

/// Something that can be logged, in a search or among the recent.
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
}

/// What a recipe or a dish was made of, for the servings eaten.
pub struct EntryLines {
    pub lines: Vec<EntryLine>,
    /// Something differs from the recipe.
    pub changed: bool,
}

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

pub struct LineChoice {
    /// For `pick_line`.
    pub key: String,
    pub name: String,
    pub selected: bool,
}

/// Something to log: a recipe, an ingredient or a dish by amount, or a quick entry.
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

pub struct EntryPreview {
    pub kcal: Option<f64>,
    pub protein: f64,
    pub carbs: f64,
    pub fat: f64,
    pub complete: bool,
}

// ---------------------------------------------------------------- recipes

pub struct RecipeCard {
    pub id: String,
    pub title: String,
    pub tags: Vec<String>,
    pub minutes: Option<i64>,
    pub kcal: Option<f64>,
    pub stars: Option<i64>,
    /// What the recipes are sorted by, per serving ("12,4 mg järn").
    pub value: Option<String>,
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
    /// A collection's id, or "fav" for any of them.
    pub collection: Option<String>,
    /// az | rating | new | quick | most:iron | least:salt; "" is az.
    pub sort: String,
}

pub struct Browse {
    pub cards: Vec<RecipeCard>,
    /// Those picked, and those that still leave some recipe.
    pub tags: Vec<TagCount>,
    /// Ingredients called what is typed, to filter on instead.
    pub hints: Vec<FilterChoice>,
    /// The ingredients picked.
    pub ingredients: Vec<FilterChoice>,
    /// The name of the collection picked; None for "fav".
    pub collection: Option<String>,
    /// The nutrient sorted by ("järn").
    pub sort_name: Option<String>,
}

pub struct FilterChoice {
    pub id: String,
    pub name: String,
    /// How many recipes it would show.
    pub count: i64,
}

pub struct TimeChoice {
    pub minutes: i64,
    pub count: i64,
}

pub struct IngredientChoice {
    pub id: String,
    pub name: String,
    pub count: i64,
    /// How far down in the library's tree.
    pub depth: i64,
}

/// A store section; without a name when searched.
pub struct ChoiceSection {
    pub name: String,
    pub choices: Vec<IngredientChoice>,
}

pub struct FilterChoices {
    /// With the filters as they are.
    pub shown: i64,
    pub tags: Vec<FilterChoice>,
    pub minutes: Vec<TimeChoice>,
    /// Recipes in any collection.
    pub saved: i64,
    pub collections: Vec<FilterChoice>,
    pub ingredients: Vec<ChoiceSection>,
}

pub struct SortChoice {
    /// A nutrient: "most:" or "least:" goes before it.
    pub key: String,
    pub name: String,
}

pub struct SortChoices {
    pub most: Vec<SortChoice>,
    pub least: Vec<SortChoice>,
}

#[derive(Clone)]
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
#[derive(Clone)]
pub struct DraftPhoto {
    pub id: Option<String>,
    /// The file's hash.
    pub blob: String,
    /// None: the file isn't on this device.
    pub path: Option<String>,
    pub quarter_turns: i64,
    pub crop: Option<CropBox>,
}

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
    pub nutrition: Vec<NutrientRow>,
    pub rich_in: Vec<String>,
    pub much: Vec<String>,
    /// How many of the lines could be counted.
    pub counted: i64,
    pub countable: i64,
    pub used_in: Vec<LinkView>,
    /// In any collection.
    pub saved: bool,
}

pub struct LinkView {
    pub id: String,
    pub title: String,
}

pub struct IngredientSection {
    pub name: Option<String>,
    pub lines: Vec<IngredientLine>,
}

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
}

pub struct MethodSection {
    pub name: Option<String>,
    pub steps: Vec<MethodStep>,
}

pub struct MethodStep {
    /// None = a tip.
    pub number: Option<i64>,
    pub parts: Vec<MethodPart>,
}

pub struct MethodPart {
    pub text: String,
    /// Stands for an ingredient or a tool: shown emphasised.
    pub reference: bool,
}

pub struct TagCount {
    pub tag: String,
    pub count: i64,
}

/// A recipe as text, for the editor. `id` None = a new one.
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
    pub ingredients: String,
    pub method: String,
    pub tools: Vec<DraftTool>,
    /// All of them, the cover first: one left out is taken away when saved.
    pub photos: Vec<DraftPhoto>,
}

pub struct DraftTool {
    pub id: String,
    pub name: String,
    /// None: one.
    pub quantity: Option<f64>,
}

// ---------------------------------------------------------------- tools

pub struct ToolGroup {
    /// food::tools::TOOL_TYPES key
    pub key: String,
    pub name: String,
    pub tools: Vec<ToolRow>,
}

pub struct ToolRow {
    pub id: String,
    pub name: String,
    /// How many recipes use it.
    pub uses: i64,
}

/// A tool, for its page and its form.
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

pub struct GroceryRow {
    pub id: String,
    pub name: String,
    pub detail: String,
    pub kcal: Option<f64>,
}

pub struct CategoryView {
    pub key: String,
    pub name: String,
    pub count: i64,
    /// The store section things in it usually are in.
    pub section: String,
    /// A plant: has a colour (Balans).
    pub color: bool,
}

pub struct GroceryView {
    pub id: String,
    pub name: String,
    pub path: String,
    pub category: String,
    pub brand: Option<String>,
    /// Per 100 g.
    pub nutrition: Vec<NutrientRow>,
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

pub struct UnitWeight {
    pub unit: String,
    pub grams: Option<f64>,
}

/// A food in Livsmedelsverket's database.
pub struct LmvFood {
    pub nr: i64,
    pub name: String,
    /// Per 100 g.
    pub kcal: Option<f64>,
}

/// Values for an ingredient from elsewhere, to look at before they are taken.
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

pub struct ValueChange {
    pub name: String,
    /// "–" when there is none.
    pub from: String,
    pub to: String,
    /// What is replaced was changed by hand.
    pub by_hand: bool,
}

/// What an ingredient is made of ("Gjord av").
pub struct MadeOf {
    pub id: String,
    pub name: String,
    pub parts: Vec<PartDraft>,
    /// What it weighs when done, if it boils down.
    pub weight: Option<f64>,
}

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
pub struct BarcodeHit {
    pub code: String,
    pub grocery_id: Option<String>,
}

/// A product found by name in Open Food Facts.
pub struct ProductHit {
    pub code: String,
    pub name: String,
    pub size: String,
    /// Per 100 g.
    pub kcal: Option<f64>,
}

// ---------------------------------------------------------------- eating out

pub struct OutView {
    /// Where I ate last; empty while searching.
    pub lately: Vec<PlaceRow>,
    pub places: Vec<PlaceRow>,
    /// Only while searching.
    pub dishes: Vec<DishRow>,
}

pub struct PlaceRow {
    pub id: String,
    pub name: String,
    pub dishes: i64,
}

pub struct DishRow {
    pub id: String,
    pub name: String,
    pub place: String,
    /// Per portion.
    pub kcal: Option<f64>,
}

pub struct PlaceView {
    pub id: String,
    pub name: String,
    pub note: String,
    /// All its dishes, also those not matching what is searched.
    pub count: i64,
    pub dishes: Vec<DishRow>,
}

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
    pub nutrition: Vec<NutrientRow>,
    /// Built: with what a restaurant adds.
    pub restaurant_extra: bool,
    pub parts: Vec<PartLine>,
}

pub struct PartLine {
    pub name: String,
    pub amount: String,
    pub grocery_id: Option<String>,
    pub recipe_id: Option<String>,
    pub kcal: Option<f64>,
}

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
pub struct PartDraft {
    pub grocery_id: Option<String>,
    pub recipe_id: Option<String>,
    pub name: String,
    pub amount: f64,
    /// None: portions.
    pub unit: Option<String>,
    pub units: Vec<String>,
}

pub struct DishCount {
    /// None: nothing on the plate counts yet.
    pub kcal: Option<f64>,
    pub protein: f64,
    pub carbs: f64,
    pub fat: f64,
    /// As the draft's parts.
    pub parts: Vec<PartCount>,
}

pub struct PartCount {
    pub amount: String,
    pub kcal: Option<f64>,
    pub counted: bool,
}

// ---------------------------------------------------------------- collections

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

pub struct CollectionDay {
    /// 1 = Monday; null = no day.
    pub weekday: Option<i64>,
    pub date: Option<String>,
    pub today: bool,
    pub past: bool,
    pub items: Vec<CollectionItemView>,
}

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

pub struct ListSummary {
    pub id: String,
    pub name: String,
    pub left: i64,
    pub total: i64,
    /// The names of those it is shared with.
    pub shared: Vec<String>,
}

pub struct ShoppingList {
    pub id: String,
    pub name: String,
    /// What is left to buy, by store section in walking order.
    pub sections: Vec<ListSection>,
    pub done: Vec<ListItemView>,
    pub choices: Vec<ListChoiceView>,
    /// The friends it is shared with.
    pub shared: Vec<LinkView>,
}

pub struct ListSection {
    pub name: String,
    pub items: Vec<ListItemView>,
}

pub struct ListItemView {
    pub id: String,
    pub name: String,
    pub amount: String,
}

/// A recipe line with alternatives, waiting for one to be picked.
pub struct ListChoiceView {
    pub id: String,
    pub recipe: String,
    pub options: Vec<String>,
}

// ---------------------------------------------------------------- profile

pub struct ProfileView {
    /// female | male
    pub sex: Option<String>,
    pub height: Option<f64>,
    pub birth_date: Option<String>,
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
    pub weight: Option<WeightView>,
    /// What's missing before goals can be worked out: sex, height, birth_date, weight.
    pub missing: Vec<String>,
    /// kcal a day by the formula, and measured from the log and weight.
    pub burn: Option<f64>,
    pub measured_burn: Option<f64>,
    /// The lowest sensible goal was used instead of the pace asked for.
    pub floored: bool,
}

/// What Balans counts against, in its sections, and the points budget.
pub struct TargetChoices {
    pub groups: Vec<TargetGroup>,
    pub points: TargetRow,
}

pub struct TargetGroup {
    /// more | less | nutrients
    pub key: String,
    pub rows: Vec<TargetRow>,
}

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

pub struct DataCounts {
    pub recipes: i64,
    pub groceries: i64,
    pub log_entries: i64,
    pub photos: i64,
}

/// What a sync brought here.
pub struct SyncReport {
    pub changes: i64,
    pub photos: i64,
    /// Something is still on its way to the folder.
    pub waiting: bool,
    /// Another device has a newer Frisk, whose changes this one can't read.
    pub newer: bool,
}

pub struct SyncView {
    pub folder: String,
    /// When it last went well, UTC: "2026-12-23 14:05:00".
    pub at: Option<String>,
    /// This one first, then those last here most recently.
    pub devices: Vec<SyncDevice>,
}

pub struct SyncDevice {
    pub name: String,
    /// When it was last here, about; UTC.
    pub at: String,
    /// This device.
    pub here: bool,
}

/// A device to talk to directly.
#[derive(Debug, Clone)]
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

pub struct PeersView {
    /// What friends see me as.
    pub my_name: String,
    /// Another of my devices has removed this one.
    pub removed: bool,
    pub devices: Vec<Contact>,
    pub friends: Vec<FriendView>,
}

pub struct FriendView {
    pub id: String,
    pub name: String,
    pub met: Option<String>,
    /// The names of what is shared with them.
    pub shares: Vec<String>,
}

/// The folder synced through, and on Apple's systems the leave to open it.
pub struct SyncFolder {
    pub path: String,
    pub bookmark: Option<String>,
}

pub struct MergeReport {
    pub changes: i64,
    pub photos: i64,
}

/// A recipe in a file someone sent, before it is added.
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
pub struct CalendarView {
    pub tracking: String,
    /// What a day is judged by: the kcal goal, or the points budget.
    pub goal: Option<f64>,
    pub days: Vec<CalendarDay>,
}

pub struct CalendarDay {
    pub day: String,
    /// Not a day of the weeks before or after.
    pub in_month: bool,
    /// None: nothing logged.
    pub kcal: Option<f64>,
    /// "within", "mid", "over" or "logged".
    pub dot: Option<String>,
}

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
    pub weight: Option<WeightTrend>,
    pub burn: Option<BurnView>,
    /// Average kcal Monday to Sunday; empty for less than two weeks.
    pub weekdays: Vec<Option<f64>>,
    /// How much more a weekend day has than a weekday.
    pub weekend: Option<f64>,
}

/// One slot of a chart: what was measured, and what smooths it.
pub struct TrendColumn {
    pub day: String,
    pub value: Option<f64>,
    pub smooth: Option<f64>,
}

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

/// The way to the goal weight since the days picked began.
pub struct GoalWay {
    pub from: f64,
    pub total: f64,
    /// Negative: further away.
    pub done: f64,
    pub share: f64,
}

/// What was eaten a day against what the scale says was burned.
pub struct BurnView {
    pub eaten: f64,
    pub burned: f64,
    /// Week by week, when there is more than one.
    pub weeks: Vec<BurnWeek>,
}

pub struct BurnWeek {
    pub day: String,
    pub eaten: f64,
    pub burned: f64,
}

/// What gave the most of something.
pub struct SourcesView {
    pub total: String,
    pub top: Vec<SourceRow>,
}

pub struct SourceRow {
    pub kind: String,
    pub id: Option<String>,
    pub title: String,
    pub amount: String,
    pub times: u32,
    pub share: f64,
}

pub struct BalanceTrend {
    pub average: Option<f64>,
    pub days: Vec<TrendColumn>,
}

/// The copies made by themselves on this device.
pub struct CopiesView {
    /// The newest first.
    pub copies: Vec<CopyView>,
    /// When a copy was last saved or sent by hand.
    pub exported: Option<String>,
    /// Time to remind that everything is only here.
    pub remind: bool,
}

pub struct CopyView {
    pub file: String,
    /// None: made just before going back to another.
    pub day: Option<String>,
}

// ---------------------------------------------------------------- tips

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

pub struct FoodTip {
    pub id: String,
    pub name: String,
    /// red | orange | green | purple | white
    pub color: Option<String>,
    /// fish | legumes | color | plants
    pub why: String,
}

pub struct LogTips {
    pub recipes: Vec<RecipeTip>,
    pub foods: Vec<FoodTip>,
}

/// More about one of Balans' bars.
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

pub struct ColorView {
    pub key: String,
    pub eaten: bool,
}

pub struct BarDay {
    pub day: String,
    pub had: bool,
}

/// A piece of Livsmedelsverket's advice.
pub struct AdviceView {
    pub title: String,
    pub text: String,
    /// How Balans follows it.
    pub measure: String,
    pub url: String,
}
