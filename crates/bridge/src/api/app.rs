//! The app's calls into frisk_core::app: one open database per run, behind a lock.
//! Each call runs on flutter_rust_bridge's worker threads, so the screen never
//! waits for the database. View models come straight from the core.

use std::path::PathBuf;
use std::sync::{Arc, LazyLock, Mutex};

use anyhow::{Context, Result};
pub use frisk_core::app::view::*;
use frisk_core::app::{editor, App};

static APP: LazyLock<Arc<Mutex<Option<App>>>> = LazyLock::new(Default::default);
/// Where the database is; the device's key is beside it.
static DIR: Mutex<Option<PathBuf>> = Mutex::new(None);

pub(crate) fn app() -> Arc<Mutex<Option<App>>> {
    APP.clone()
}
pub(crate) fn dir() -> Option<PathBuf> {
    DIR.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

pub(crate) fn with<T>(f: impl FnOnce(&mut App) -> frisk_core::store::Result<T>) -> Result<T> {
    // a panic in one call must not lock everyone out: the store writes in transactions
    let mut app = APP.lock().unwrap_or_else(|e| e.into_inner());
    Ok(f(app.as_mut().context("the database isn't open")?)?)
}

/// Opens (or makes) the database in `dir`; call once at start.
pub fn open_app(dir: String) -> Result<()> {
    super::peers::stop();
    *APP.lock().unwrap_or_else(|e| e.into_inner()) = Some(App::open(&dir)?);
    *DIR.lock().unwrap_or_else(|e| e.into_inner()) = Some(dir.into());
    Ok(())
}

// ---- the log
pub fn day_view(day: String) -> Result<DayView> {
    with(|a| a.day(&day))
}
/// A month's days ("2026-12"), whole weeks, with a dot for each one logged.
pub fn calendar(month: String, today: String) -> Result<CalendarView> {
    with(|a| a.calendar(&month, &today))
}
pub fn trends(from: String, to: String, today: String) -> Result<TrendsView> {
    with(|a| a.trends(&from, &to, &today))
}
/// What gave the most of a nutrient ("kcal", "sugars" …).
pub fn trend_sources(nutrient: String, from: String, to: String) -> Result<SourcesView> {
    with(|a| a.trend_sources(&nutrient, &from, &to))
}
pub fn balance_trend(from: String, to: String, today: String) -> Result<BalanceTrend> {
    with(|a| a.balance_trend(&from, &to, &today))
}
pub fn search_log(q: String) -> Result<Vec<LogHit>> {
    with(|a| a.search_log(&q))
}
pub fn log_options(kind: String, id: String) -> Result<LogOptions> {
    with(|a| a.log_options(&kind, &id))
}
pub fn preview_entry(entry: NewEntry) -> Result<EntryPreview> {
    with(|a| a.preview_entry(&entry))
}
pub fn add_entry(day: String, meal: String, entry: NewEntry) -> Result<String> {
    with(|a| a.add_entry(&day, &meal, &entry))
}
pub fn update_entry(id: String, meal: String, entry: NewEntry) -> Result<()> {
    with(|a| a.update_entry(&id, &meal, &entry))
}
pub fn delete_entry(id: String) -> Result<()> {
    with(|a| a.delete_entry(&id))
}
pub fn restore_entry(id: String) -> Result<()> {
    with(|a| a.restore_entry(&id))
}
pub fn set_weight(day: String, kg: Option<f64>) -> Result<()> {
    with(|a| a.set_weight(&day, kg))
}

// ---- recipes
pub fn recipes(q: String) -> Result<Vec<RecipeCard>> {
    with(|a| a.recipes(&q))
}
/// Any recipe, or one in a category.
pub fn random_recipe(tag: Option<String>) -> Result<Option<String>> {
    with(|a| a.random_recipe(tag.as_deref()))
}
pub fn browse(filters: RecipeFilters) -> Result<Browse> {
    with(|a| a.browse(&filters))
}
pub fn filter_choices(filters: RecipeFilters, q: String, today: String) -> Result<FilterChoices> {
    with(|a| a.filter_choices(&filters, &q, &today))
}
#[flutter_rust_bridge::frb(sync)]
pub fn sort_choices() -> SortChoices {
    frisk_core::app::browse::sort_choices()
}
pub fn recipe(id: String, servings: Option<f64>, picks: Option<String>) -> Result<RecipeView> {
    with(|a| a.recipe(&id, servings, picks.as_deref()))
}
pub fn rate_recipe(id: String, stars: i64) -> Result<()> {
    with(|a| a.rate(&id, stars))
}
/// `rgba`: a picked photo's pixels, upright and at most `photo_max()` on its longest side.
pub fn draft_photo(rgba: Vec<u8>, width: u32, height: u32) -> Result<DraftPhoto> {
    with(|a| a.draft_photo(&rgba, width, height))
}
#[flutter_rust_bridge::frb(sync)]
pub fn photo_max() -> u32 {
    frisk_core::app::photos::MAX_PX
}
/// The categories in use, most recipes first.
pub fn recipe_tags() -> Result<Vec<TagCount>> {
    with(|a| a.recipe_tags())
}
pub fn recipe_draft(id: Option<String>) -> Result<RecipeDraft> {
    with(|a| a.recipe_draft(id.as_deref()))
}
pub fn save_recipe(draft: RecipeDraft) -> Result<String> {
    with(|a| a.save_recipe(&draft))
}
pub fn delete_recipe(id: String) -> Result<()> {
    with(|a| a.delete_recipe(&id))
}

// ---- the library
pub fn categories() -> Result<Vec<CategoryView>> {
    with(|a| a.categories())
}
pub fn library(q: String, category: Option<String>) -> Result<Vec<GroceryRow>> {
    with(|a| a.library(&q, category.as_deref()))
}
pub fn grocery(id: String) -> Result<GroceryView> {
    with(|a| a.grocery(&id))
}
pub fn grocery_draft(id: Option<String>) -> Result<GroceryDraft> {
    with(|a| a.grocery_draft(id.as_deref()))
}
pub fn save_grocery(draft: GroceryDraft) -> Result<String> {
    with(|a| a.save_grocery(&draft))
}
/// Every kind of food an ingredient can be: (key, name) pairs for the editor.
#[flutter_rust_bridge::frb(sync)]
pub fn all_categories() -> Vec<CategoryView> {
    frisk_core::food::categories::CATEGORIES
        .iter()
        .map(|c| CategoryView {
            key: c.key.into(),
            name: c.shown().into(),
            count: 0,
            section: c.section.into(),
            color: c.color.is_some(),
        })
        .collect()
}

/// What the app is worded in from now on: "en", else Swedish.
#[flutter_rust_bridge::frb(sync)]
pub fn speak(lang: String) {
    use frisk_core::food::format::{set_lang, Lang};
    set_lang(if lang == "en" { Lang::En } else { Lang::Sv });
}
/// The language chosen on this device; none: the device's own.
pub fn language() -> Result<Option<String>> {
    with(|a| a.language())
}
/// What is chosen on this device only (`App::choice`).
pub fn choice(key: String) -> Result<Option<String>> {
    with(|a| a.choice(&key))
}
pub fn set_choice(key: String, value: Option<String>) -> Result<()> {
    with(|a| a.set_choice(&key, value.as_deref()))
}
/// What the menu shows besides the sections.
pub fn nav() -> Result<NavView> {
    with(|a| a.nav())
}
pub fn set_language(lang: Option<String>) -> Result<()> {
    with(|a| a.set_language(lang.as_deref()))
}
/// A unit as shown: "msk", or "tbsp" in English.
#[flutter_rust_bridge::frb(sync)]
pub fn unit_name(unit: String) -> String {
    use frisk_core::food::format::{lang, unit_label};
    unit_label(&unit, lang(), false)
}
/// What a recipe can make: (key, name), "portion" first.
#[flutter_rust_bridge::frb(sync)]
pub fn yield_units() -> Vec<LinkView> {
    use frisk_core::food::{format::lang, yields};
    yields::YIELD_UNITS
        .iter()
        .map(|(k, _)| LinkView {
            id: k.to_string(),
            title: yields::yield_label(Some(k), lang(), true),
        })
        .collect()
}
/// The store's sections as (key, name), in the order they are walked.
#[flutter_rust_bridge::frb(sync)]
pub fn shop_sections() -> Vec<LinkView> {
    use frisk_core::food::shopping::{section_name, SECTIONS};
    SECTIONS
        .iter()
        .map(|(k, _)| LinkView {
            id: k.to_string(),
            title: section_name(k).to_string(),
        })
        .collect()
}
/// Units an ingredient can have a weight for, besides dl, piece and pack.
#[flutter_rust_bridge::frb(sync)]
pub fn other_weight_units() -> Vec<String> {
    frisk_core::food::nutrients::weighed_units()
        .into_iter()
        .filter(|u| !["dl", "st", "förp"].contains(u))
        .map(Into::into)
        .collect()
}

// ---- devices and people talked to directly (`peers`)
pub fn set_my_name(name: String) -> Result<()> {
    with(|a| a.set_my_name(&name))
}
pub fn remove_device(node: String) -> Result<()> {
    with(|a| a.remove_device(&node))
}
pub fn rename_friend(id: String, name: String) -> Result<()> {
    with(|a| a.rename_friend(&id, &name))
}
pub fn remove_friend(id: String) -> Result<()> {
    with(|a| a.remove_friend(&id))
}
/// A list, or else a collection, shared with a friend or not.
pub fn share_with(list: bool, id: String, friend: String, on: bool) -> Result<()> {
    let tbl = if list { "list" } else { "collection" };
    with(|a| a.share(tbl, &id, &friend, on))
}

// ---- syncing one's own devices through a folder
pub fn sync_folder() -> Result<Option<SyncFolder>> {
    with(|a| a.sync_folder())
}
pub fn start_sync(dir: String, bookmark: Option<String>) -> Result<()> {
    with(|a| a.start_sync(dir.as_ref(), bookmark.as_deref()))
}
pub fn stop_sync() -> Result<()> {
    with(|a| a.stop_sync())
}
pub fn sync(dir: String, name: String) -> Result<SyncReport> {
    with(|a| a.sync(dir.as_ref(), &name))
}
pub fn sync_view(dir: String) -> Result<SyncView> {
    with(|a| a.sync_view(dir.as_ref()))
}

// ---- tools
pub fn tools(q: String) -> Result<Vec<ToolGroup>> {
    with(|a| a.tools(&q))
}
pub fn tool(id: String) -> Result<ToolView> {
    with(|a| a.tool(&id))
}
pub fn save_tool(tool: ToolView) -> Result<String> {
    with(|a| a.save_tool(&tool))
}
pub fn delete_tool(id: String) -> Result<()> {
    with(|a| a.delete_tool(&id))
}
pub fn restore_tool(id: String) -> Result<()> {
    with(|a| a.restore_tool(&id))
}
/// The kinds of tools: (key, name) as groups without tools.
#[flutter_rust_bridge::frb(sync)]
pub fn tool_types() -> Vec<ToolGroup> {
    frisk_core::food::tools::TOOL_TYPES
        .iter()
        .map(|(k, _)| ToolGroup {
            key: k.to_string(),
            name: frisk_core::food::tools::tool_type_name(k).into(),
            tools: vec![],
        })
        .collect()
}

// ---- tending the library
pub fn delete_grocery(id: String) -> Result<()> {
    with(|a| a.delete_grocery(&id))
}
/// The first becomes part of the second.
pub fn merge_groceries(from: String, into: String) -> Result<()> {
    with(|a| a.merge_groceries(&from, &into))
}
/// Finds foods in Livsmedelsverket's database (offline: the app carries it).
pub fn lmv_search(q: String) -> Vec<LmvFood> {
    frisk_core::app::tending::lmv_search(&q)
}
pub fn offer_lmv(id: String, nr: i64) -> Result<ValuesOffer> {
    with(|a| a.offer_lmv(&id, nr))
}
/// From Open Food Facts' answer about a code; None when it has nothing useful.
pub fn offer_product(id: String, code: String, answer: String) -> Result<Option<ValuesOffer>> {
    with(|a| a.offer_product(&id, &code, &answer))
}
pub fn take_values(id: String, offer: ValuesOffer) -> Result<()> {
    with(|a| a.take_values(&id, &offer))
}
/// A new ingredient's form with a food's values.
pub fn fill_from_lmv(draft: GroceryDraft, nr: i64) -> Result<GroceryDraft> {
    with(|a| a.fill_from_lmv(draft, nr))
}
/// Water, spices: counts as nothing instead of as unknown.
pub fn count_as_zero(id: String) -> Result<()> {
    with(|a| a.count_as_zero(&id))
}
pub fn clear_values(id: String) -> Result<()> {
    with(|a| a.clear_values(&id))
}
pub fn made_of(id: String) -> Result<MadeOf> {
    with(|a| a.made_of(&id))
}
pub fn count_made_of(made: MadeOf) -> Result<MadeOfCount> {
    with(|a| a.count_made_of(&made))
}
pub fn save_made_of(made: MadeOf) -> Result<()> {
    with(|a| a.save_made_of(&made))
}

// ---- tips
pub fn log_tips(day: String) -> Result<LogTips> {
    with(|a| a.log_tips(&day))
}
pub fn bar_tips(day: String, bar: String, turn: i64) -> Result<BarTips> {
    with(|a| a.bar_tips(&day, &bar, turn))
}
pub fn list_tips(list: String, today: String) -> Result<Vec<FoodTip>> {
    with(|a| a.list_tips(&list, &today))
}
pub fn suggest_recipe(today: String) -> Result<Option<RecipeTip>> {
    with(|a| a.suggest_recipe(&today))
}
pub fn all_advice() -> Vec<AdviceView> {
    frisk_core::app::tips::all_advice()
}

// ---- eating out: places and their dishes
pub fn out(q: String) -> Result<OutView> {
    with(|a| a.out(&q))
}
pub fn place(id: String, q: String) -> Result<PlaceView> {
    with(|a| a.place(&id, &q))
}
pub fn save_place(id: Option<String>, name: String, note: String) -> Result<String> {
    with(|a| a.save_place(id.as_deref(), &name, &note))
}
pub fn delete_place(id: String) -> Result<()> {
    with(|a| a.delete_place(&id))
}
pub fn dish_view(id: String) -> Result<DishView> {
    with(|a| a.dish_view(&id))
}
pub fn dish_draft(id: Option<String>, place: Option<String>) -> Result<DishDraft> {
    with(|a| a.dish_draft(id.as_deref(), place.as_deref()))
}
pub fn part_draft(grocery: Option<String>, recipe: Option<String>) -> Result<PartDraft> {
    with(|a| a.part_draft(grocery.as_deref(), recipe.as_deref()))
}
pub fn count_dish(draft: DishDraft) -> Result<DishCount> {
    with(|a| a.count_dish(&draft))
}
pub fn save_dish(draft: DishDraft) -> Result<String> {
    with(|a| a.save_dish(&draft))
}
pub fn delete_dish(id: String) -> Result<()> {
    with(|a| a.delete_dish(&id))
}
pub fn restore_dish(id: String) -> Result<()> {
    with(|a| a.restore_dish(&id))
}

// ---- what a recipe is made with (picks: text the app only passes on)
pub fn entry_lines(
    kind: String,
    id: String,
    eaten: f64,
    picks: Option<String>,
) -> Result<EntryLines> {
    with(|a| a.entry_lines(&kind, &id, eaten, picks.as_deref()))
}
pub fn line_draft(
    kind: String,
    id: String,
    eaten: f64,
    picks: Option<String>,
    at: Option<i64>,
    grocery: Option<String>,
) -> Result<LineDraft> {
    with(|a| a.line_draft(&kind, &id, eaten, picks.as_deref(), at, grocery.as_deref()))
}
pub fn pick_line(
    kind: String,
    id: String,
    picks: Option<String>,
    at: i64,
    key: String,
) -> Result<Option<String>> {
    with(|a| a.pick_line(&kind, &id, picks.as_deref(), at, &key))
}
#[allow(clippy::too_many_arguments)]
pub fn set_line(
    kind: String,
    id: String,
    eaten: f64,
    picks: Option<String>,
    at: Option<i64>,
    grocery: String,
    amount: f64,
    unit: String,
) -> Result<Option<String>> {
    with(|a| {
        a.set_line(
            &kind,
            &id,
            eaten,
            picks.as_deref(),
            at,
            &grocery,
            amount,
            &unit,
        )
    })
}
pub fn drop_line(
    kind: String,
    id: String,
    picks: Option<String>,
    at: i64,
) -> Result<Option<String>> {
    with(|a| a.drop_line(&kind, &id, picks.as_deref(), at))
}
pub fn reset_line(picks: Option<String>, at: Option<i64>) -> Result<Option<String>> {
    with(|a| a.reset_line(picks.as_deref(), at))
}
pub fn set_usual_kind(grocery: String, kind: Option<String>) -> Result<()> {
    with(|a| a.set_usual_kind(&grocery, kind.as_deref()))
}

// ---- collections and weekly menus
pub fn collections(today: String, recipe: Option<String>) -> Result<Vec<CollectionSummary>> {
    with(|a| a.collections(&today, recipe.as_deref()))
}
pub fn collection_view(id: String, today: String) -> Result<CollectionView> {
    with(|a| a.collection(&id, &today))
}
pub fn save_collection(
    id: Option<String>,
    name: String,
    by_day: bool,
    week: Option<String>,
) -> Result<String> {
    with(|a| a.save_collection(id.as_deref(), &name, by_day, week.as_deref()))
}
pub fn delete_collection(id: String) -> Result<()> {
    with(|a| a.delete_collection(&id))
}
pub fn week_choices(today: String, chosen: Option<String>) -> Result<Vec<WeekChoice>> {
    with(|a| a.week_choices(&today, chosen.as_deref()))
}
pub fn add_to_collection(
    collection: String,
    recipe: Option<String>,
    title: String,
    weekday: Option<i64>,
    servings: Option<f64>,
) -> Result<String> {
    with(|a| a.add_to_collection(&collection, recipe.as_deref(), &title, weekday, servings))
}
pub fn remove_from_collection(collection: String, recipe: String) -> Result<()> {
    with(|a| a.remove_from_collection(&collection, &recipe))
}
pub fn remove_collection_item(id: String) -> Result<()> {
    with(|a| a.remove_collection_item(&id))
}
pub fn restore_collection_item(id: String) -> Result<()> {
    with(|a| a.restore_collection_item(&id))
}
pub fn set_item_servings(id: String, servings: Option<f64>) -> Result<()> {
    with(|a| a.set_item_servings(&id, servings))
}
pub fn move_collection_item(
    id: String,
    weekday: Option<i64>,
    before: Option<String>,
) -> Result<()> {
    with(|a| a.move_collection_item(&id, weekday, before.as_deref()))
}
pub fn suggest_dishes(
    collection: String,
    weekday: Option<i64>,
    today: String,
) -> Result<Vec<String>> {
    with(|a| a.suggest_dishes(&collection, weekday, &today))
}
pub fn add_collection_to_list(list: String, collection: String) -> Result<i64> {
    with(|a| a.add_collection_to_list(&list, &collection))
}

// ---- shopping lists
pub fn lists() -> Result<Vec<ListSummary>> {
    with(|a| a.lists())
}
pub fn list_view(id: String) -> Result<ShoppingList> {
    with(|a| a.list(&id))
}
pub fn save_list(id: Option<String>, name: String) -> Result<String> {
    with(|a| a.save_list(id.as_deref(), &name))
}
pub fn delete_list(id: String) -> Result<()> {
    with(|a| a.delete_list(&id))
}
/// Returns its id.
pub fn add_list_item(list: String, text: String) -> Result<String> {
    with(|a| a.add_list_item(&list, &text))
}
pub fn check_list_item(id: String, checked: bool) -> Result<()> {
    with(|a| a.check_list_item(&id, checked))
}
pub fn remove_list_item(id: String) -> Result<()> {
    with(|a| a.remove_list_item(&id))
}
pub fn clear_done(list: String) -> Result<()> {
    with(|a| a.clear_done(&list))
}
pub fn add_recipe_to_list(
    list: String,
    recipe: String,
    servings: f64,
    picks: Option<String>,
) -> Result<()> {
    with(|a| a.add_recipe_to_list(&list, &recipe, servings, picks.as_deref()))
}
pub fn pick_choice(choice: String, option: Option<i64>, all: bool) -> Result<()> {
    with(|a| a.pick_choice(&choice, option, all))
}

// ---- profile and data
pub fn profile(day: String) -> Result<ProfileView> {
    with(|a| a.profile(&day))
}
pub fn save_profile(profile: ProfileView) -> Result<()> {
    with(|a| a.save_profile(&profile))
}
/// What Balans counts against, and the points budget.
pub fn target_choices(day: String) -> Result<TargetChoices> {
    with(|a| a.target_choices(&day))
}
/// No value: back to the suggestion.
pub fn set_target(key: String, value: Option<f64>, day: String) -> Result<()> {
    with(|a| a.set_target(&key, value, &day))
}
/// Balans' targets; not the points budget.
pub fn reset_targets() -> Result<()> {
    with(|a| a.reset_targets())
}
pub fn counts() -> Result<DataCounts> {
    with(|a| a.counts())
}
pub fn write_backup(path: String) -> Result<()> {
    with(|a| a.write_backup(path))
}
/// Today's copy in the folder, if one is due. True when it was made.
pub fn auto_copy(dir: String, today: String) -> Result<bool> {
    with(|a| a.auto_copy(dir.as_ref(), &today))
}
pub fn copies(dir: String, today: String, chosen: bool) -> Result<CopiesView> {
    with(|a| a.copies(dir.as_ref(), &today, chosen))
}
pub fn go_back(dir: String, file: String) -> Result<()> {
    with(|a| a.go_back(dir.as_ref(), &file))
}
pub fn exported(today: String) -> Result<()> {
    with(|a| a.exported(&today))
}
pub fn remind_later(today: String) -> Result<()> {
    with(|a| a.remind_later(&today))
}
pub fn copy_folder() -> Result<Option<String>> {
    with(|a| a.copy_folder())
}
pub fn set_copy_folder(dir: Option<String>) -> Result<()> {
    with(|a| a.set_copy_folder(dir.as_deref()))
}
pub fn merge_backup(path: String) -> Result<MergeReport> {
    with(|a| a.merge_backup(path))
}

// ---- one recipe in a file
pub fn share_recipe(id: String, path: String) -> Result<()> {
    with(|a| a.share_recipe(&id, path))
}
/// The recipe in a file, before adding it. None: a file with everything in it.
pub fn look_at(path: String) -> Result<Option<SharedRecipe>> {
    with(|a| a.look_at(path))
}
pub fn add_shared(path: String, as_new: bool) -> Result<String> {
    with(|a| a.add_shared(path, as_new))
}
/// What to call the file: "Pannkakor.frisk".
#[flutter_rust_bridge::frb(sync)]
pub fn share_name(title: String) -> String {
    frisk_core::app::share::share_name(&title)
}

// ---- small rules the forms need at once
/// A typed number: "2,5", "1/2", "1½". None when it isn't one.
#[flutter_rust_bridge::frb(sync)]
pub fn read_number(text: String) -> Option<f64> {
    frisk_core::food::parse::parse_number(&text)
}
/// The meal it probably is at this hour.
#[flutter_rust_bridge::frb(sync)]
pub fn meal_at(hour: u32) -> String {
    use frisk_core::food::log::Meal::*;
    match frisk_core::food::log::meal_at(hour) {
        Breakfast => "breakfast",
        Lunch => "lunch",
        Dinner => "dinner",
        Snack => "snack",
    }
    .into()
}

// ---- barcodes and products (the app does the asking: Open Food Facts wants each phone to)
pub fn find_barcode(typed: String) -> Result<BarcodeHit> {
    with(|a| a.find_barcode(&typed))
}
pub fn link_barcode(code: String, grocery: String) -> Result<()> {
    with(|a| a.link_barcode(&code, &grocery))
}
pub fn unlink_barcode(code: String) -> Result<()> {
    with(|a| a.unlink_barcode(&code))
}
/// Where to ask about a code, and where to search by name.
#[flutter_rust_bridge::frb(sync)]
pub fn product_url(code: String) -> String {
    frisk_core::food::products::off_product_url(&code)
}
#[flutter_rust_bridge::frb(sync)]
pub fn product_search_url(q: String) -> String {
    frisk_core::food::products::off_search_url(&q)
}
pub fn product_draft(code: String, answer: String) -> Result<Option<GroceryDraft>> {
    with(|a| a.product_draft(&code, &answer))
}
pub fn own_product_draft(code: String) -> Result<GroceryDraft> {
    with(|a| a.own_product_draft(&code))
}
pub fn product_hits(answer: String) -> Vec<ProductHit> {
    frisk_core::app::library::product_hits(&answer)
}

// ---- one thing on a shopping list
pub fn list_item(id: String) -> Result<ListItemDraft> {
    with(|a| a.list_item(&id))
}
/// The same as another entry of the library, or only a name.
pub fn list_item_as(item: ListItemDraft, grocery: Option<String>) -> Result<ListItemDraft> {
    with(|a| {
        a.item_draft(ListItemDraft {
            grocery_id: grocery,
            ..item
        })
    })
}
pub fn save_list_item(item: ListItemDraft) -> Result<()> {
    with(|a| a.save_list_item(&item))
}
pub fn restore_list_item(id: String) -> Result<()> {
    with(|a| a.restore_list_item(&id))
}
pub fn clear_list(list: String) -> Result<()> {
    with(|a| a.clear_list(&list))
}
/// Names from the library for what is being typed on a list.
pub fn item_hints(typed: String) -> Result<Vec<LineHint>> {
    with(|a| a.item_hints(&typed))
}

// ---- amounts
/// What an amount can be in.
#[flutter_rust_bridge::frb(sync)]
pub fn unit_choices() -> Vec<LinkView> {
    editor::unit_choices()
}
/// The next amount up (1) or down (-1).
#[flutter_rust_bridge::frb(sync)]
pub fn step_amount(text: String, unit: Option<String>, dir: i64) -> String {
    editor::step_amount(&text, unit.as_deref(), dir)
}
#[flutter_rust_bridge::frb(sync)]
pub fn change_unit(text: String, from: Option<String>, to: Option<String>) -> String {
    editor::change_unit(&text, from.as_deref(), to.as_deref())
}

// ---- the recipe editor
pub fn check_line(line: DraftLine) -> Result<DraftLine> {
    with(|a| a.check_line(line))
}
pub fn line_hints(q: String, recipe: Option<String>) -> Result<Vec<LineHint>> {
    with(|a| a.line_hints(&q, recipe.as_deref()))
}
pub fn choose_line(line: DraftLine, hint: LineHint) -> Result<DraftLine> {
    with(|a| a.choose_line(line, hint))
}
/// Where in a kind of food a new entry can go.
pub fn parents_in(category: String) -> Result<Vec<IngredientChoice>> {
    with(|a| a.parents_in(&category))
}
/// The method with its written amounts following the ingredients, and how many.
#[flutter_rust_bridge::frb(sync)]
pub fn link_amounts(method: String, lines: Vec<DraftLine>, tools: Vec<DraftTool>) -> (String, i64) {
    editor::link_amounts(&method, &lines, &tools)
}
#[flutter_rust_bridge::frb(sync)]
pub fn insert_text(
    lines: Vec<DraftLine>,
    tools: Vec<DraftTool>,
    picked: Vec<i32>,
    heads: Vec<String>,
) -> InsertText {
    let picked: Vec<i64> = picked.into_iter().map(i64::from).collect();
    editor::insert_text(&lines, &tools, &picked, &heads)
}
#[flutter_rust_bridge::frb(sync)]
pub fn preview_method(
    method: String,
    lines: Vec<DraftLine>,
    tools: Vec<DraftTool>,
) -> Vec<MethodSection> {
    editor::preview_method(&method, &lines, &tools)
}

// ---- the library as a tree
pub fn library_tree(q: String) -> Result<Vec<LibraryGroup>> {
    with(|a| a.library_tree(&q))
}
pub fn library_rank(
    nutrient: String,
    least: bool,
    per_kcal: bool,
    category: Option<String>,
    q: String,
) -> Result<Vec<RankRow>> {
    with(|a| a.library_rank(&nutrient, least, per_kcal, category.as_deref(), &q))
}
