# Frisk — architecture

What has been built and how, a section per feature, dated. The plan and its decisions are in
[PLAN.md](PLAN.md); when building changes a decision, change it there too.

## Groundwork (phase 0, 2026-12-21)

- **Workspace**: a Cargo workspace at the root (`crates/*`, Rust pinned in `rust-toolchain.toml`)
  and the Flutter app in `app/`. The bundle id / application id is `com.brallex.frisk` on every
  platform (created as `app.thejordans.frisk`, changed the same day before anything was registered;
  Android's `MainActivity` lives in the matching Kotlin package). Flutter is pinned by `environment.flutter` in
  `app/pubspec.yaml`, which CI reads. Material comes from the `material_ui` package.
- **frisk_core** (`crates/core`, edition 2024): the library with all the rules. For now `about()`
  opens an in-memory SQLite (rusqlite with `bundled`, so every platform gets the same SQLite,
  compiled from source) and reports the core's and SQLite's versions: proof that the core and its
  database build and run everywhere.
- **frisk_bridge** (`crates/bridge`, edition 2021 because the generated code expects it): the API
  the app calls, made with **flutter_rust_bridge 2.13** (`flutter_rust_bridge_codegen integrate`,
  then moved out of `app/rust`). Each module under `src/api/` becomes Dart in
  `app/lib/src/rust/api/`; `src/frb_generated.rs` and `app/lib/src/rust/frb_generated*.dart` are
  generated (`flutter_rust_bridge_codegen generate` in `app/`, config in
  `app/flutter_rust_bridge.yaml`). Errors are `anyhow::Result` and arrive in Dart as exceptions.
- **Building the Rust code for each platform** is done by the `frisk_bridge` Flutter plugin in
  `app/rust_builder/` with **cargokit**: CMake on Linux and Windows, Gradle on Android, CocoaPods on
  iOS and macOS, each pointing at `crates/bridge` with a path relative to where Flutter places the
  plugin (that's why the Windows path has more `../` than the others).
- **The app** (`app/lib`): `main.dart` initialises the Rust library (`RustLib.init()`), asks the core
  `about()` and shows `HomePage` (`src/ui/`), in Food's green and copper (`src/ui/theme.dart`), light
  and dark following the system.
- **Tests**: `cargo test` for the core; `flutter test` renders the app with a made-up `About`
  (no Rust needed); `integration_test/core_test.dart` runs the real Rust library on a device or
  desktop (in CI on Linux under xvfb).
- **CI** (`.github/workflows/ci.yml`, every push to any branch): rustfmt, clippy with
  warnings as errors, Rust tests; dart format, flutter analyze, widget tests; the Linux integration
  test and release build; an Android debug APK for arm64 (every phone from the last decade), uploaded as an artifact for a week. **Apple**
  (`apple.yml`, every push, free since the repo is public): the integration test on an iOS
  Simulator and on macOS, a screenshot of each, and an unsigned .ipa, kept as artifacts; the newest
  .ipa that passed is also at the `latest-build` release.
- **Versions** (2027-01-02): the number stands in `Cargo.toml`, `Cargo.lock` and `app/pubspec.yaml`, and `scripts/version.py`
  keeps them the same. The build number phones compare is worked out from it and rises also on the way to a version: 0.2.0-alpha.1 is 20001,
  0.2.0-beta.1 20051, 0.2.0 20099 (0.1.0 went out as 100). `pubspec.yaml` has only 0.2.0 and that number, since Apple takes three
  numbers and nothing more; the core has the whole of it, which is what Profil shows. When `main` has a number
  without a tag and the Apple jobs have passed, the job `version` in `apple.yml` makes the tag and the release page, both with what
  stands in `CHANGELOG.md`. So the description is read in the pull request, and nothing is tagged before it works. A push
  without a new number makes none. One with "-alpha." or "-beta." is marked as a prerelease and never as the latest.

Verified 2026-12-21: the integration test against the real Rust library passes on Linux, on
macOS and on an iOS Simulator (CI); Android builds (CI). The app showed "Kärnan 0.1.0 · SQLite
3.50.2" on Linux. Still to see with our own eyes: a real iPhone (a free-Apple-ID sideload of the
.ipa), an Android phone (the APK), Windows (nothing builds it yet).

The first iOS run hung: `flutter test` waited for the app on a freshly booted simulator until the
run was cancelled. Launching the app once with `simctl` first (which the screenshot step does)
and giving the test 15 minutes fixed it. On 2026-12-24 it ran out of those 15 without a word (the run
before had needed five and a half), so the test now gives up by itself after 11 and prints its last steps and
what was on the screen, and the step has 20. `ios-simulator.log` in the artifacts has the app's own log.

## Food's logic in Rust (phase 1, 2026-12-21)

Every pure module of Food's `src/lib/*.ts` is a module of `frisk_core::food` with the same name
(`recipeNutrition.ts` -> `recipe_nutrition.rs`), and its Vitest tests are Rust tests beside it
(189 of them, a few merged). Changed on the way, on purpose:

- **One language per text.** Food's English columns and English-name matching (`name_en`,
  `title_en`, `plural_en`, the second editor box) are gone; content is in the user's language. The
  UI language is still `format::Lang` (sv, en) for amounts, units and labels.
- **Ids are text** (`crate::Id`, a UUIDv7) everywhere Food had numbers.
- **Nutrition** is a `BTreeMap<String, f64>` (`nutrients::Nutrition`) with Food's keys, so stored
  JSON reads unchanged; `nutrients::val` reads a key as 0 when missing.
- **Swedish sorting** (`food::sv`): å, ä, ö after z, accents ignored, where Food used
  `localeCompare(…, 'sv')`.
- **Dates** use `jiff` (with the time zone database built in, for phones without one); days, weeks
  and months stay text ("2026-11-16", "2026-W47") as in Food.
- `chart.rs` gives the monotone curve as Bézier pieces (Flutter draws them) as well as SVG.
- Regexes with a lookbehind (`refs::auto_link`) use `fancy-regex`; the rest `regex`.
- Left out as web-only: photo resizing and R2 keys (`photos.ts`, `pic.ts`), drag and drop, page
  helpers, the UI strings in `i18n.ts` (they go to ARB files with the screens).

## Store and sync (phase 1, 2026-12-21)

`frisk_core::store` is the local SQLite database. Its tables (`store/schema.rs`, migrations by
`PRAGMA user_version`) follow Food's, with the rules that make merging work: text ids (UUIDv7, or
made from the row's own values for pairs and names: "recipe/tag", a barcode, a day), a `deleted`
flag instead of removing rows, every column nullable or defaulted, no foreign keys or unique
constraints, JSON as text, REAL positions. No accounts: personal tables hold the person using
this install; `profile` and `goal` are single rows with fixed ids.

- **Every write is a change per field** (`Op`: device, the device's own counter `seq`, a hybrid
  logical clock `hlc`, table, row, column, JSON value), recorded in `crdt_op`. The winning change
  per field is in `crdt_clock`; the data tables hold the result.
- **Merging** (`Store::apply`): a change is set if its (clock, device) is later than the field's;
  already-seen changes are skipped. So the same set of changes gives the same database in any
  order, any number of times: a property test (`store/tests.rs`) has three devices edit the same
  rows and merges everything in random orders with duplicates.
- **What a peer lacks**: `Store::version` (highest `seq` per device) and `Store::ops_since`. The
  transports (a synced folder, iroh) only move these.
- **Safety**: changes may only touch tables and columns of the schema (checked against SQLite's
  own list), so a change from elsewhere can't run SQL.
- **The clock** (`store/hlc.rs`) is wall milliseconds and a counter, written as text that sorts in
  time order; receiving a change moves it past the sender's.
- `store::kitchen::ndata` reads recipes and the library into the food logic's shapes. A line's
  position there is its place in the recipe, and `alternative_of` (stored as the other line's id)
  becomes a position.

Not yet: compacting old changes, sharing scopes (which rows go to which peers), and pairing with others.

## Importing Food (phase 1, 2026-12-21)

`frisk import-food` (`crates/cli/src/import_food.rs`) reads Food's backup and writes it through the
store, so the import is ordinary changes that sync like any other. Food's ids become UUIDv5 of
"food:<kind>:<id>" (one namespace for all), and ids inside JSON follow (a log entry's facts and
picks, a dish's facts). Photos: the original of each (Food's own copies at 640 and 1600 px are
made again by Frisk when needed) is copied to `blobs/` as its BLAKE3 hash; rotation and crop come
along. The old "fast" tag on quick entries becomes "out". Food's weekly-menu and stage-2 shopping
tables (one row each, unused) are left behind.

`frisk verify` counts every recipe again with the ported code and compares it with the kcal Food
stored: on the backup of 2026-12-17 all 54 recipes agree.

## The app (phase 2, first part, 2026-12-22)

- **`frisk_core::app`** is what the screens show and do. `App` holds the store and the photo folder;
  queries return view models (`app/view.rs`: plain fields, already counted, rounded and worded), and
  commands write through the store. Recipes and the library are read once and kept until a command
  changes them (`kitchen_changed`). Today's date and the hour come from the app.
- **The bridge** (`crates/bridge/src/api/app.rs`) is one open `App` behind a lock and a function per
  call, run off the UI thread. `flutter_rust_bridge.yaml` also reads `frisk_core::app::view`, so
  the view models become Dart classes without being written twice. Avoid names Flutter has
  (`ShoppingList`, not `ListView`).
- **Logging** counts an entry when it is logged and freezes its values and facts on it, as Food did.
  A new amount scales the frozen values; only a new unit counts it again.
- **Editing a recipe**: its ingredients are rows (`app/editor.rs`, see "The recipe editor"). `save_recipe` also
  takes them as text (`app/recipes.rs`): "eller …" is an alternative to the line above. A line that is
  unchanged, or about the same ingredient, keeps its id and what the text doesn't show; new lines are
  linked by name.
- **`Store::write_changed`** writes only fields that differ, so saving a form can't undo a change to
  another field made on another device.
- **One file with everything** (`app/backup.rs`, `.frisk`): a zip with the database and the photos.
  Opening one *merges its changes*, like a sync. The database file is never copied in as it is: two
  devices with the same device id would number their changes alike and lose some. Photos are checked
  against the hash that names them.
- **The screens** (`app/lib/src/`, a folder per section) and what they are made of are described in "Food's
  design". Texts are in `lib/l10n/` (the Dart is made by `flutter pub get`). Figtree is bundled (Open Font
  License).
- **Data** is in the app's support folder (`frisk.db`, `blobs/`), or `FRISK_DIR`.
- **Tests**: the rules in `crates/core/src/app/tests.rs`; `integration_test/core_test.dart` goes
  through the real app with the real database (an ingredient, a recipe, logging, a list, undo, a
  copy) on Linux and macOS (also in the size of a small phone) and on the iOS Simulator. The window is
  1280 × 720 on Linux and 800 × 600 on macOS, where less is in view: what fails only there can be tried on
  Linux with `FRISK_SIZE=small`. `test/recipes_test.dart` shows the recipe page a core that answers late.

## Barcodes and products (phase 2, 2026-12-22)

As in Food, a product is a library entry with a brand, usually a kind of a plain entry, and a barcode
leads to one entry (`grocery_barcode`; a new link moves it).

- **Scanning** (`app/lib/src/products/scanner_page.dart`): the camera through `mobile_scanner` on
  iPhone, Android and Mac; digits can always be typed, which is the way on Linux and Windows (and
  what a USB scanner does). The core checks the check digit, so a half-read code is ignored. Codes are
  stored as EAN-13 where they can be: UPC-A gets its 0, a GTIN-14 loses one in front.
- **What it is**: our library first; else Open Food Facts, asked by the phone itself as they want apps
  to (`products.dart`: the app's name in the User-Agent, no login, a search by name only on submit).
  The core makes the address and reads the answer; Dart only fetches, so tests put in their own answer.
- **The form is the ingredient's**, filled in (`App::product_draft`): the name with the brand once,
  the plain entry it seems to be a kind of, the label's values, pack weight. Everything they know
  (vitamins too) is saved, except what is changed by hand. With % vol, a drink's energy may be left
  out. Nobody knows the code, or there is no network: type it in from the package, or link the code
  to an ingredient there is.
- **Where**: the log's search and the library (scan, and a search among the shops' products), and an
  ingredient's page (its codes, add one).
- Needs: the camera text in both `Info.plist`, camera and network entitlements on macOS, INTERNET
  in Android's main manifest (Flutter's template only has it for debug builds).
- Found by this feature's test: on Linux every refused call crashed the app, as the bridge library got
  half its unwinder from Flutter's engine. It now carries its own (`crates/bridge/build.rs`).
- Not yet: scanning onto a shopping list, and refreshing a product's values.

## Calendar and trends (phase 2, 2026-12-22)

As Food's ("Trends" in its ARCHITECTURE), worked out from the entries' frozen values and the weighings;
nothing is stored. The rules are in `food::trends`, what the screens get in `app/trends.rs`.

- **Calendar** (`log/calendar.dart`): under the day's name in Logg, with a dot for each day logged, judged
  the way the profile counts (kcal, points, Balans); over the goal is a ring, so colour isn't all that
  tells. It drops down from the day; in Trender the same picks a span of days (two taps, a year at most) for the trends.
- **Trender** (from Logg): 7, 30 or 90 days, a year, or the days picked. Streak, energy, intake against burn
  (weighed as the goal is, see "Kropp, and a goal that moves gently"; the weight itself is in Kropp), weekdays, macros, "Var kommer det ifrån?", and Balans
  for those who count that way. One call gives it all; Food's "Räkna ut" buttons are gone, as a year takes
  some tens of milliseconds here. Over 91 days a column is a week.
- **Averages are only drawn on days with something logged** (Food draws them through empty days, where they
  drift: an unlogged week looked like eating more).
- **`ui/trend_chart.dart`** is the one chart. As in Food each card is shown as Snitt (averages against their
  goals), Linje, Staplar or Tabell, remembered on the device (`chart_…`), and the macros can be seen day by day
  on top of each other. A day is read by tap, drag or hover.

## Collections and weekly menus (phase 2, 2026-12-22)

As Food's ("Collections, shopping lists…" in its ARCHITECTURE), reached from Mat › Planera. Rules in
`app/collections.rs`, screens in `lib/src/collections/`.

- **A collection** is a named group of recipes; planned by day it is a weekly menu ("no day yet" and
  Monday–Sunday), with dates when it is for an ISO week. The overview has this week's menu and those to
  come first, then the ones without a week, then the weeks that have been.
- **Items** are recipes (with their own servings, or as written) or a line of text ("Takeaway"). New ones go
  first in a plain collection, last in a menu's day. An item whose recipe is deleted stays as text.
- **Order** is a number per item, and moving one writes only that item's row (halfway between its new
  neighbours), so two devices sorting the same menu both keep their changes. Only when there is no room
  left is the day numbered again.
- **Moving**: drag with a mouse, press and hold then drag with a finger (`ui/movable.dart`; the page scrolls at
  its edges), or without dragging: a right click, or a screen reader's "Flytta".
- **"Spara"** on a recipe opens "Spara i …"; a menu asks for the day, and the servings shown come along. A
  recipe opened from a menu shows the servings planned.
- **Everything on a shopping list** at once: `add_dishes_to_list` merges all recipes before they go on.
- **"Föreslå"** fills a day, or every empty day that hasn't been, with `food::suggest::plan_days`: what is
  planned counts as eaten on top of the last 7 days. Meals only (by category), no treats.
- **A line of text** can become a recipe ("Skapa recept"), with its words as the name.

## What a recipe is made with (phase 2, 2026-12-22)

As Food's ("Alternatives", "Kinds are explicit" and "Changing a recipe's ingredients for one entry" in its
ARCHITECTURE). Rules in `app/picks.rs`, screens in `lib/src/log/line_sheet.dart`.

- **Picks** say how something was made: which of a line's alternatives (`altAt`) and kinds (`kindAt`), and
  for one log entry the lines changed (`lineAt`, 0 g = left out) and added (`extra`). Grams are for the
  whole recipe; the unit typed in is kept beside them only to show it again. They go by the line's place
  in the recipe and are stored as JSON on the entry, in Food's shape.
- **The app holds picks as text it never looks into.** Each change (`pick_line`, `set_line`, `drop_line`,
  `reset_line`) takes the text and gives a new one; nothing is saved until the entry is.
- **On a recipe's page** the arrow on a line picks a kind and "Använd" an alternative (with what it changes in kcal), for this visit: the values follow, what
  isn't used is dimmed, and the pick goes along to the log and to a shopping list (which then has nothing
  to ask about that line). Editing the recipe clears the picks, as its lines may have moved.
- **"Ändra ingredienser"** in the log sheet lists the lines for the portions eaten, to change the amount,
  swap, leave out or add. Swapping keeps the weight, not the number of pieces, unless there is no weight
  to keep. The day marks such an entry "ändrad".
- **A logged entry stays frozen**: a new amount scales it. Only new picks count it again, from the recipe as
  it is now.
- **Dishes built from ingredients** work the same (their parts as a recipe for one, with the restaurant
  adjustment on top), but without my usual kinds: they were made elsewhere.
- **My usual kind** ("Min vanliga sort" on an ingredient with kinds) is `kind_pref`: counted and bought
  wherever a recipe doesn't say which.

## Photos in the editor (phase 2, 2026-12-22)

Rules in `app/photos.rs`, screens in `lib/src/photos/`.

- **Picking** is `image_picker`: the phone's camera or photo library, a file dialog on a computer. Without
  full metadata, so the library needs no permission. The platform decodes the file (`dart:ui`: HEIC on
  Apple's, EXIF turned upright, at most 2048 px), the core makes a JPEG of quality 85 on white and names it
  by its hash. Only the pixels are kept: where and when it was taken is not.
- **Saved with the recipe**: a picked photo waits in `drafts/` beside `blobs/`, emptied when the app opens.
  The editor's photos are the draft's `photos`, all of them, cover first; one left out is taken away, and
  its file too unless another recipe has the same photo.
- **Turn and crop** are kept beside the file, which never changes, as in Food ("x,y,w,h" of the turned
  photo), so "Original" always works. There are no smaller copies: `Photo` (`ui/photo.dart`) decodes to
  the size shown and draws the turned, cropped part. The arithmetic of dragging is `crop.dart`.
- **Order** is `position`; only what has to change is written. A photo whose file isn't on this device is
  kept when the recipe is edited.

## Eating out (phase 2, 2026-12-22)

As Food's ("Restaurant meals" and "Built from ingredients"). Rules in `app/out.rs`, screens in `lib/src/out/`,
a part of Mat, and a step in the log's sheet (there a dish tapped, or just made, is logged).

- **A place** is one per name in any case, however many restaurants it has; a dish's name is its own within its
  place. A dish typed for a new place makes it. Removing a place takes its dishes with it. What was
  logged is frozen and never changes.
- **A dish's numbers** (`source`) are the place's own (`menu`), a guess, or counted from ingredients and our
  recipes in portions (`built`, `dish_part`), with the restaurant adjustment (120 kcal, 1 g salt) unless
  switched off. Going over to numbers of one's own drops the ingredients.
- **Always current**: Food stores what a built dish gives and recounts it in the background when the library
  changes. Here `App::built` counts them all when first needed and forgets them with the rest of the
  kitchen (`kitchen_changed`). What is stored on the dish is only for when nothing in it counts any more.

## Automatic copies (phase 2, 2026-12-22)

Rules in `app/copies.rs`, the app's part in `lib/src/profile/copies.dart`.

- **When**: `makeCopy` runs a few seconds after the app opens and each time it comes back. A copy is made
  at most once a day, and only if something changed since the last one. An empty app makes none, so a fresh
  install doesn't push out the copies of the one before. Kept: the last 7 days there are, and the last
  day of each of 12 months.
- **What**: `Frisk 2026-12-22.frisk`, a file as "Spara en kopia" makes but without photos (about 2 MB), and each
  photo once in `Foton/`, named by its hash. Merging such a file by hand finds the photos beside it.
- **Where**: a folder picked on Linux and Windows, else Documents/Frisk; on iOS the app's Documents, shown in
  Files. That goes with the app when it is removed, hence the reminder on the log after 14 days without
  a copy saved elsewhere by hand, and then every 30 (not with a folder of one's own). What this
  device remembers about it is in `meta` (`Store::note`) and never syncs.
- **Going back** (`Store::become_like`) isn't merging: what is here is newer and would win. The difference is
  written as new changes, deletions too, after a copy of how it is now, so it can be undone and syncs.

## The icon

An F that is a sprout. `app/art/icon.svg` is the only drawing; `app/art/make-icons.py` makes every platform's
sizes from it.

## Tips and suggestions (phase 2, 2026-12-22)

As Food's ("Suggestions" and "Kostråd"). Gathering is in `app/tips.rs`, the scoring in `food/suggest.rs`,
screens in `lib/src/tips/`.

- **"Förslag för dig"** while finding something to log (folded): four recipes that would do the day good, each
  with why, and vegetables and fruit in the colours not eaten that day. No treats.
- **A bar in Balans** opens in the day's window (`log/day_sheet.dart`), and each thing it counts one step further in:
  today's colours and the week's plants, recipes and foods that would fill it, and Livsmedelsverket's advice behind it.
  All the advice is a page of its own, from the small i at Balans.
- **"Bra att ha hemma"** over a shopping list: fish and legumes when the week lacks them, colours it hasn't
  had, then other plants not eaten in it.
- **"Föreslå ett recept"** in Recept: a lunch or dinner among the five best, the best most often; its page says why.
  Beside it is "Slumpa ett recept" (any recipe), both under ⋯ in Mat; the page they open offers "En annan".
- **By lot, but steady**: what is picked among the good ones follows the day (`luck`, a hash), so a page read
  again after every change shows the same. Only "Andra förslag" and "Föreslå ett recept" give others.

## Filtering and sorting recipes (phase 2, 2026-12-22)

As Food's ("Browsing the recipes", "Sorting by nutrition"). The rules are in `food/browse.rs`, `app/browse.rs`
gives them the recipes, the sheets are in `lib/src/recipes/filters.dart`.

- **Filters**: categories, ingredients, at most 15/30/45/60 minutes, one collection (or any of them, "Sparade":
  reached from Planera, not from the filters). All must hold. An ingredient also finds what is under it in the library (Bönor:
  Kidneybönor), and recipes that use a recipe it is in.
- **Only what leads somewhere**: each choice says how many recipes it would show together with the filters
  there are; one that would leave none can't be picked.
- **Words are searched for in all of Mat** (below), a recipe by its title, category and ingredients.
- **Order**: A–Ö, rating, newest, quickest, or most or least of a nutrient per serving, which the cards then
  show. A recipe that doesn't say how many it is for comes last there (Food took all of it as one serving).
- **The first page** (`Browse.home`) is Food's: categories as round pictures, then rows of quick, new and best
  liked recipes, then all of them.

## Sharing a recipe (phase 2, 2026-12-23)

The share button on a recipe makes a file, "Pannkakor.frisk", for someone else with Frisk: the share
sheet on a phone, a file to save on a computer. Rules in `crates/core/src/app/share.rs`, screens in
`app/lib/src/files/`.

- **The file** is a zip: `recipe.json` (`format: "frisk-recipe"`, `version: 1`) and `blobs/<hash>`. It
  has the recipe, recipes used in it, their tools, and the library entries of their lines with those
  above them (whose values they may have). Not stars, collections, my usual kinds or the log. A backup is
  also a `.frisk`, told apart by its `frisk.db`. A file with a higher version is refused with "update
  the app"; `app/test/fixtures/Frasvafflor.frisk` is a version 1 file that must always open.
- **Photos** (`giveaway.rs`): here the whole photo is kept beside its crop, so a cropped one is drawn
  again as only what is shown, and so is one with metadata (Exif, a comment). Others go as they are. One
  that can't be redrawn is left out.
- **Receiving is not a merge** but changes made here. First it is shown; then:
  - an ingredient is matched to one's own by id, barcode, then name and brand, and one's own values are
    kept; only those missing are added. Steps are rewritten to the names used here. Tools likewise.
  - a recipe used in it is added unless it is here already (then one's own is used).
  - recipes and their rows keep their ids, so the file knows its recipe again. "Same" compares what a
    person sees. A changed one is added beside (new ids) or replaces one's own; stars and the log stay.
- **Nothing in the file is trusted**: ids, amounts, nutrition, hashes and sizes are checked, a row
  belonging to another recipe is never taken over, and loops and depth are bounded.
- **Opening with a tap**: iOS and macOS declare the type `com.brallex.frisk.file`; Android only knows
  `application/octet-stream`, so Frisk is offered for any file of unknown type (and the core says no to
  others). `SceneDelegate`/`AppDelegate`/`MainActivity` copy the file to a temporary place and tell Dart
  over the channel `frisk/files`, or keep it until Dart asks (`first`). Flutter's own deep linking is
  off, or it would take the file for a page. On Linux and Windows the file is an argument
  (`frisk recept.frisk`); there is no installer yet to tie the type to the app. A backup opened so asks
  before merging. Otherwise: Profil, "Hämta in från fil".
- **Tested**: the rules in Rust; showing and adding in the integration test (on Apple through the
  channel). `apple.yml` opens the fixture on the simulator and on macOS and takes screenshots
  (`ios-opened*.png`, `macos-opened.png`) to look at. Android's side is only built, not run.

## Tending the library (phase 2, 2026-12-23)

The library is a tree by kind of food (`library_tree`), or sorted by what is in it, per 100 g or 100 kcal
(`library_rank`: only entries with values of their own; "Filtrera", `rank_sheet.dart`). The pencil on an ingredient's
page opens all of it as one form: what it is, its values (typed, from Livsmedelsverket, or counted from what it is
made of) and its weights. Merging and removing are under ⋯. Rules in `crates/core/src/app/library.rs` (the form) and
`tending.rs`, screens in `app/lib/src/library/`.

- **Names**: two entries can't share a name (or plural) unless their brands differ. A recipe's method
  points at its ingredients by name, so renaming and merging rewrite the steps (`refs::rename_refs`, which
  also keeps `#2` right when two lines get the same name). Receiving a shared recipe uses the same.
- **Removing** is refused for what a recipe, dish or composed ingredient uses; merging is offered instead.
  What was under it moves up a level and keeps the values it had from it (Food lets them go).
- **Merging** moves everything that points at the entry: recipe lines, lists (waiting choices too),
  dishes, the log and what was picked in it, barcodes, usual kinds, what is under it. The one left keeps
  its own name and values and gets what it lacks. It can't be undone except by going back to a copy.
- **Livsmedelsverket's database is in the app**, all 2,606 foods with every value we show
  (`crates/core/data/lmv.tsv`, 440 kB, CC BY 4.0, credited where one searches), so it works offline.
  Food asks their API for one food at a time. A newer version: fetch `/livsmedel?sprak=1` and `sprak=2` (as `foods.json`, `foods-en.json`)
  and `/livsmedel/<nr>/naringsvarden?sprak=1` (as `<nr>.json`), a few at a time, then `frisk lmv-data`.
  Entries keep copies of their values: a new file changes nothing until one is taken again.
- **Values from elsewhere are shown before they are taken**, in the form's fields or as a list (`ValuesOffer`): each value that changes, and
  whether one changed by hand is lost. Changing a value by hand keeps the source and remembers which
  (`nutrition_edited`); "Återställ" offers the source's own again.
- **Made of others** (`grocery_part`, `parts_weight` when it boils down): values are counted whenever the
  library is read (`dishes::compose`, inner ones first), not stored again when a part changes as in Food,
  so two devices never disagree about them. What is stored with it is the fallback when a part is gone.
  Any other values (typed, fetched, zero) end it: only an entry with source `label` is counted.
  Something made of itself is refused, also by way of what it inherits from.

## Targets of one's own (phase 2, 2026-12-23)

Profil › Balansmål (or Poängbudget), shown for the chosen way of tracking. Rules in
`crates/core/src/app/targets.rs`, screen in `app/lib/src/profile/targets.dart` (a page of Profil, from "Så räknar du").

- Every target has a **suggestion**: Livsmedelsverket's, NNR's for one's sex and age, the kcal goal / 35 for
  points. `profile.targets` keeps **only what differs** (Food stores them all), so the rest follows a new
  suggestion, another age or another kcal goal. Typing the suggestion is the same as having none.
- `balance::target_range` says what is sensible; the same limits apply when reading what is stored.
- Balans is counted when shown, so a new target counts for earlier days too (the page says so).

## Redskap (phase 2, 2026-12-23)

Mat › ⋯ › Redskap: what we cook with, by type (`food::tools::TOOL_TYPES`), each with a note and the
recipes that need it. Rules in `crates/core/src/app/toolbox.rs`, screens in
`app/lib/src/library/tools_page.dart` (the pages, and the field in the recipe editor).

- A recipe's tools are rows of `recipe_tool`, in order, with how many. In the editor one is written: one
  there is, or a new one.
- Steps point at a tool by name like at an ingredient (`{Springform|formen}`), so renaming one rewrites
  the steps of the recipes that have it. An ingredient with the same name comes first.
- Removing a tool leaves the recipes' rows, which are not shown without it: "Ångra" brings all of it back.

## English (2026-12-23)

Only the app's own words. What people wrote (recipes, ingredient and category names, lists) is as they
wrote it, and what is stored is the same in both languages (units `msk`, store sections `Mejeri & ägg`).

- The choice is this device's (a store note), in Profil; else the device's language, else English.
  `app/lib/src/language.dart` tells Flutter, `intl` (dates, numbers) and the core.
- Flutter's words are in `app_sv.arb` and `app_en.arb`; the core's (nutrients, units, categories, sections,
  tool types, the dietary advice) follow `food::format::lang()`, one setting for the whole core (per thread
  in tests). New words need both: `say(sv, en)`.
- What is written in fields keeps the stored units, but both languages' spellings are read (`2 tbsp`, `or …`).
- Livsmedelsverket's foods are found by either name. Guessing an item's store section only knows Swedish.

## Syncing through a folder (phase 3, 2026-12-23)

One's own devices in step through a folder that something else syncs (Dropbox, Nextcloud, iCloud Drive,
Syncthing): no server or account of ours. Rules in `crates/core/src/app/sync.rs`, the app's part in
`app/lib/src/sync/sync.dart`.

- **The folder** (`Frisk-synk/`) holds every device's changes in files that never change once written:
  `changes/<device>/<from>-<to>.zip`, numbered by the device's own counter. So files can't conflict, any
  device may add what is missing, and the same changes give the same bytes. Photos are there once each, by hash.
- **Taking in** a device's changes is without gaps: a file cut short or not come yet stops there, and the app
  says something is on its way. Names we didn't write ("conflicted copy") are ignored. A file from a later
  database version is left and the app asks to be updated.
- **A folder without `frisk-sync.json`** at sync time is a drive that isn't mounted: nothing is written.
- **A phone restored from a backup** would number new changes like ones it made before. Own files are compared
  first: if they differ, the changes since are a new device's (`Store::become_new_device`).
- More than 40 small files of one device become one; the new file is there before the old go.
- **When**: at start, on coming back and leaving, 4 s after a change, and each minute while open.
- **Leave to use the folder**: Apple's systems give it for one run; a bookmark (`PickedFolder` in the
  AppDelegates, channel `frisk/folder`) gives it again. Android's folders aren't files: not offered there yet.
- The folder is **not encrypted**: whoever can read it can read the log. The app says so when one is chosen.
- Everything syncs, so the folder is for one person's devices. Sharing a list with someone else needs scopes.

## Devices talking directly (phase 7, begun 2026-12-23)

One's own devices sync without a cloud service, and shopping lists are shared with other people, over
**iroh**: encrypted connections to a device's key, straight between devices where the routers allow it, else
by a relay that sees only that they talk. Who may ask what is in `crates/core/src/app/peers.rs` (no network
there), the connections in `crates/net`, the app's part in `app/lib/src/sync/peers.dart`.

- **A device is its key** (`device.key` beside the database, not in it: a copy of the data is not a copy of
  the device). **Pairing**: one shows an invitation (a square, or the same as text) with its address and a
  secret for one use within 15 minutes; the other reads it and says yes. It is for one's own device or for
  someone else, and that is decided by who shows it.
- **One's own** (`own_device`, itself synced, so a device introduced to one is known by all) get everything:
  changes without gaps and photos, as in the folder. Both ways of syncing can be used at once. A device
  removed on one is refused by all. A database restored from a copy finds out where its numbers parted
  (`Node::parted`) before anything is taken from it.
- **Someone else** (`friend`, with their devices, which they keep us told of) gets the lists and collections
  shared with them (`shared_list`, `shared_collection`; what is sent of each: `SORTS`) and nothing more; every other question is refused. A list is sent as it is, each field with
  its clock; a newer one becomes a change of ours **with the clock it had** (`Store::take_fields`), so it
  goes on to our other devices and is never news again to the sender. Not sent: which of my ingredients an
  item is, and that I removed the list. A list I left or never shared can't be written to by naming it; rows
  of other lists neither. A clock more than a day ahead is not believed.
- **Recipes in a shared collection** are fetched by who has never had them, as the file one recipe is shared in
  (above): their own ingredients are kept, everything in it is checked. Once, as they are then: later changes
  don't follow. Until it is here an item shows the recipe's title, which is sent along. One the receiver has
  removed isn't fetched again. A recipe is only given if we put it there: a friend who names one of ours
  (`collection_item.theirs`) doesn't get it for that.
- **Meetings**: each device leads its own, on a change (0.7 s after), every 20 s while open, and when the app
  comes back; one that isn't there is tried more and more seldom and holds up nobody. The database is locked
  for one answer at a time, never while waiting.
- Two phones are seldom awake at once: `frisk serve` (README) is one's own device on a computer that is
  always on. It also passes shared lists on.
- **Whose servers**: n0's public ones, for finding a key's address and as relays. They are free, without
  promises; our own relay can replace them. Tests connect on one machine without them.
- Going back to an old copy (`become_like`) leaves people and devices as they are.
- Android reads its name servers from the system only if told how (`iroh::dns::install_android_jni_context`);
  without it fallbacks are used, which is what we do.

## Food's design (2026-12-24)

Frisk's screens were first made of Flutter's standard parts and never compared with Food's. On 2026-12-24 all of
them were photographed beside Food, on a phone and on a computer, and rebuilt: **Food's screens are the spec**
(`thejordans/food`: `src/lib/ui/README.md`, `app.css`, the pages in `src/routes`). The rules that came of it, for
these screens and new ones, are in [DESIGN.md](DESIGN.md).

**The parts** (`app/lib/src/ui/`):

- **`frame.dart`**: what is around the pages. `Frame` knows the section and the page showing; the pages open in
  a navigator inside it, so the menu stays (`shell.dart`: always at the side on a wide screen and foldable to
  icons, a drawer on a phone). A page is an **`AppPage`**: the way back, title, tools, main action, contents. On
  a phone its tools and action float (`FloatingButtons`), on a wide screen they are buttons at the top. `pushPage`
  opens one, `pushFull` something that takes the screen (the camera). A page with changes to lose sets
  `Frame.guard`, which the menu asks first. Narrow is under 900 (`context.narrow`), as in Food.
- **`form_page.dart`**, **`cmds.dart`**: a long form as a page, and the small menu at a button (next section).
- **`widgets.dart`**: Food's components by what they do. `showAppSheet` is every window (next section).
  `Fold` in three sizes, `Segmented`, `Select`, `AmountRow` (− number + unit), `Counter`, `Pick`, `Hit`, `Tag`,
  `ChoiceRow`, `CheckRow`, `AddField`. `Loader` shows what a query gives and reads again when `Changes` says
  something changed; `change()` runs a command and says what was wrong; `say()` replaces the message showing.
  What is to happen once an answer shows (going to the results of a filter) waits for that answer, never for a
  time: `_toResults` in `recipes_page.dart`.
- **`icons.dart`** (`Ic`): Food's own icons as a font, made from its SVG paths by `app/art/make-font.py`
  (`pip install fonttools skia-pathops`; a new one is a line in `app/art/icons.txt`). A glyph's left bearing must
  be where its drawing begins, or it is drawn beside its place: `test/icons_test.dart` draws some and measures.
- **`theme.dart`**: Food's colours as `context.frisk` and the colour scheme; light, dark or as the device.
  `context.even(style)` for amounts that change or stand in a column: digits of one width (Food's `tabular-nums`).
- What a device remembers of how things are shown (theme, folded menu, shop sections) is `choice`/`set_choice` in the core: a store note, never synced.

**The recipe editor** (`crates/core/src/app/editor.rs`, `lib/src/recipes/`): each ingredient is a row, tapped to
change it in a sheet: an entry of the library, another recipe (not one that uses this), a new entry made when the
recipe is saved, or just words. Rows are dragged, or moved with Alt and the arrows; alternatives follow their
line. "Infoga" writes references into the steps, "Länka mängder" turns written amounts into them, and the
preview marks what points at nothing.

**Shopping lists**: what is ticked stays in its place, struck through. A thing is changed in a sheet (another
entry, amount, unit, its section when it is only words); recipes asking the same question are answered at once.

**Different from Food on purpose**:

- No sign-in, so no e-mail or sign-out: the name in the menu and Profil is only what others see when sharing.
- The first page is Logg, as the app will hold more than food.
- Windows come from the bottom on a phone.
- The menu and Mat: the next section. Which window is used for what: [DESIGN.md](DESIGN.md).
- The profile saves each choice as it is made. Leaving a form with changes asks first.
- Only one's own stars; a button to share a recipe; "Logga" on an ingredient and a dish eaten out.
- Counts on every filter; kcal on a menu's dishes; the menus in groups (this week on, others, weeks gone by).
- Trends draw averages only on days with something logged, and need no "Räkna ut".
- The kcal goal weighs the log against the formula, where Food trusts one of them. The weight is in Kropp, with
  measurements Food doesn't have.
- A recipe without a photo has a green tile: Food's picture isn't known to be free to publish.
- Copies, syncing, people and language, which Food doesn't have, are under "Mer" in Profil.

**Comparing**: run Food (`npx vite dev`, with a copy of the backup in its local D1 and R2) and Frisk with the same
data (`frisk import-food`), photograph the same steps of both with Playwright and an integration test that draws a
`RepaintBoundary` to a file, at 393 × 852 and 1440 × 900, and put them in pairs: at full size too, as small things
(a weight, a gap, an icon beside its place) don't show in a small picture. Never commit the photos or the data.

## The menu, Mat, and what to use when (2026-12-25)

Settled with the user in a design session on 2026-12-24, before workouts, so that they get a place of their own.

**The menu** only goes places: Logg, Mat (Träning comes), Profil, and "Just nu": this week's menu, the next, and the
lists with something left to buy (`App::nav`). On a wide screen the parts of Mat show under it; when it is folded to
icons, or on a phone, the page shows them as tabs (`PageTabs`). One place is marked, the nearest (`PageInfo.food`,
`PageInfo.id`). What can be done is on the page: one green button (`PageAction`), a pencil to change the thing, ⋯ for
the rest (`PageTool.more`).

**Mat** (`lib/src/food/food_page.dart`) has four parts: Recept, Ingredienser, Ute, Planera. Each is a `FoodFrame` with
its own slivers, action and filter; the frame adds what they share:

- **One search** (`FoodQuery`, `App::food_search` in `app/eatable.rs`) over recipes, ingredients, dishes and places.
  What is found takes the part's place, each kind by itself; the tabs say how many there are and show one kind alone.
- **On a phone** the title scrolls away and the search moves up beside the menu button and stays (`_Bar`).
- **One's own first**: ingredients logged or in recipes (`my_groceries`), dishes had (`my_dishes`), then everything.
- **One kind of row** (`FoodTile`): what it is, where, and kcal at the end; what the kcal are per is in the heading.
- **Planera** (`plan_page.dart`): this week's dinners from today on, the shopping lists, collections, older weeks.

The rules for what to use when, the four signs, and how Frisk looks and speaks are in [DESIGN.md](DESIGN.md). How they
are kept:

- **Never a window on a window**: `showAppSheet` called from inside one becomes a step in it (`_Steps`). From a window to
  a page, `leaveFor` closes the windows first, or the page would open under them.
- **Logg's summary** always has the same height. A bar opens `openDay` at its part of Balans; who counts kcal or points
  gets the nutrition of the day from the whole card.
- **Profil** is a short list: a row says what is chosen (`LinkRow.live` when that takes a moment) and opens its own page;
  the language, which is one choice, a window.
- **"Ångra" for anything** (`app/undo.rs`): `App::take_away(kind, id)` writes down what every changed field was
  (`Store::record`) and gives a number; `App::undo` puts back those fields that haven't been changed again since. So it
  covers what a removal does to other things too (an ingredient's children, a place's dishes) and syncs like any change.
- **What something is made of** has one editor (`library/parts_editor.dart`), for a dish and for an ingredient.
- **A recipe on a phone** has its ingredients on the page; once scrolled past, a button at the left brings them up.
  The screen stays on while a recipe is open, for three hours at most (`ui/awake.dart`).
- **A chart's shape** (`Cmd.on` ticks the one there is) is remembered on the device (`chart_<id>`).

## Kropp, and a goal that moves gently (2026-12-25)

**Kropp** (`BodyTrends` in `lib/src/log/body_page.dart`) is beside Mat and Träning in Trender, for the same days (it was a tab of
its own, with other days to pick, until 2026-12-31). The weight with its curve and pace, or the latest there is from before those days, the measurements one follows, and what they come to. "Logga" has Mat and
Kropp; the weight is first there, so weighing takes no more taps than before. Rules in `app/body.rs` and `food/body.rs`.

- **A measurement** is a row in `measure`, id `<day>/<kind>`: one of each a day, a new kind needs no migration. The
  weight stays in `weight`. Kinds (`food::body::Measure`): waist, hips, neck, chest, upper arm, thigh, calf, in cm, and
  the fat percentage a scale says.
- **Goals** (`goal`: weight, body_fat, waist) are typed on Profil's "Mål" and shown at what they are about, as a line in its curve
  too; the one for body fat holds whether a scale says it or it is worked out. What one *is* (height, birth date, sex, how active)
  has its own page, "Om dig"; "Mål" says what it counted on, or what is missing, with the way there.
- **Which to follow** is one's own choice (`profile.measures`, the waist until then): only they are asked for and shown.
  What was measured before stays. The form for a day also has what that day already has.
- **What it comes to** (`food::body::Worked`) is counted when shown, never stored, for each day one of its measurements
  was taken, with the latest there was of the others. Nothing for someone under 18: the formulas are made from adults.

| | Takes | From | How sure |
|---|---|---|---|
| Waist to height | waist, height | NICE NG246: under 0.5 good, 0.5–0.59 raised, from 0.6 high; not with a BMI of 35 or more | a ratio, with limits for adults |
| Body fat | waist, neck, height; women also hips | Hodgdon & Beckett 1984 (US Navy), density to fat by Siri | 3–4 percentage points |
| Visceral fat | waist, thigh, age; women also BMI | Samouda and others 2013, 253 adults in a CT scanner | about 50 cm² |

- **It says no more than it knows**: "ca 18 %", tens of cm², and a level for visceral fat only when it is further from
  the limit than the formula is off. The i says how each is worked out. A scale's fat percentage has a curve of its own.
- The formulas were checked through search in the papers' abstracts, the Navy's own reports and NICE's guideline.

**The kcal goal** ("Mät min förbrukning", `food/goals.rs`) starts from the formula and moves towards what the log and the
weighings say, instead of being one or the other. With Food's rule it could jump by 700 kcal and back within a week,
when single days left the four weeks it looked at.

- `measured_over` weighs the two by how far off each usually is: the formula 12 %, the log 10 %, a day 500 kcal from the
  next, a weighing 0.8 kg. A week of logging counts for a few per cent, six weeks for about half.
- Days under three quarters of the resting burn look half logged and are left out. Never less than 1.2 × the resting burn.
- `measured_tdee` averages that over the last seven days. On a log where Food's rule jumped, no day moved the goal more
  than 20 kcal. On 60 made-up people it was 150 kcal from the truth on average, the formula alone 234.
- Trender's "Intag mot förbrukning" is counted the same way, or it would say something else than the goal.

A device with an older version refuses changes it has no table for, so all of one's devices need this version to sync.

## Träning (phase 4: workouts, 2026-12-26)

Settled with the user in a third design session (2026-12-26): **a workout is a recipe one trains**. An exercise is what an
ingredient is, a workout ("pass") what a recipe is, "Starta" is cooking it, and it ends up in Logg. The rules are in
`crates/core/src/training/`, what is stored and shown in `app/training.rs` (exercises, workouts), `app/train.rs` (doing
one) and `app/sessions.rs` (what has been done); the screens in `app/lib/src/training/`.

**What it takes to fit most ways to train** (from the user's plans and what others do: pull, push and legs, planes of
movement, holds, rep ranges with a rest each, circuits and intervals):

- **An exercise only describes itself** (changed 2026-12-28, after the user had tried it): its name, steps, photos,
  groups, muscles and variations. How it is done belongs to the row of the workout, or to the moment it is started by
  itself: what is counted, how much, how many sets, one side at a time, the rest, a weight.
- **What is counted** is reps, time or distance, and any of them can have a weight (`Count`, `Did`). A weight is there or
  it isn't; no exercise is said to be for one's own body. `sides`: one side at a time, where the clock runs once for each and
  the shorter of the two is noted.
- **It begins as last time** (`App::how_usually`): as it was done last, else as in the workout it is in, else a first guess
  (Frisk's for its own exercises, 8–12 reps for others). Counted in another way, what one usually aims for then.
- **What to aim for** (`aim.rs`) is written as people do: 8, 8–12, 21+, max, 12/10/8 for sets that differ; 30–60 s,
  1:30, 5 min; 400 m, 2 km. Kept as text in reps, seconds or metres.
- **The rest goes by the reps** (`aim::Rests`: 3 min for 1–3, down to 30 s from 21), by the time (2 min for up to 10 s, down to
  30 s from a minute: a hold rests like the reps that take about as long, our own choice), or is one for all distances. Each
  can be changed for all (`profile.rests`: a list of eleven; one of five is from before there were any by time) or for a row.
- **A part of a workout** is done set by set, in rounds (supersets, circuits, intervals), as many rounds as there is time
  for (AMRAP), or a round every so often (EMOM). `flow`: clocks go on by themselves.
- **A row** is an exercise or just words, which can have a time ("Flow 5 min"). It can say which variation ("ringar"), a
  weight to begin with, and something to keep in mind.
- **Groups** are words of one's own beside Frisk's six (`known::GROUPS`): muscles alone say nothing of planes or rotation.

**Frisk's own exercises** (`data/exercises.tsv`, 98, written for Frisk in Swedish and English) aren't in the database. One
that is changed gets a row with the same id (`x/pull-up`), which goes before it; `hidden` takes it away. What one changes stays:
there is no way back to Frisk's own words in the app, since nobody remembers what they were (the user, 2026-12-28). Without photos: none was found whose licence is certain. What they are counted in and mostly aimed for is in the file as that
first guess and is never shown on the exercise. In the database `exercise.count`, `sides` and `aim` are the same for what was
made before version 6, and `body` is not used; a row without `count` is counted as its exercise said.

**One window** (`row_sheet.dart`, `openRow`) adds an exercise to a workout, changes how it is done, starts one by itself and
changes it on the way (`train_row`, `train_as`), as `openRecipeLine` does for an ingredient. A new exercise needs only a name
(`RowDraft.fresh`) and is made when what it is in is saved, so nothing is left if one changes one's mind.

**Doing one** (`run.rs`): `Run` is the whole workout as steps, with the clocks as the times they end, never as what is
left, so it is right again after the phone has been locked or the app closed. It is kept as a note on the device between
every tap and doesn't sync. `tick` lets happen what has had its time, however late; `alarms` says it beforehand. A test
taps at random and checks that it never gets lost.

- What one did last is filled in: from the same row or with the same aim first, so a heavy day and a light one remember
  their own; else only the weight.
- A range of time counts up, with a sound at the least and the end at the most; one time counts down. An exercise has
  5 seconds to get into place first.
- A best is heavier than ever, or more than ever with a weight one has had before, among those counted in the same way.
  Never the first time, nor warming up.
- **Only a clock** is a `Run` with one row and nothing to log: a countdown, a stopwatch or intervals. Without a number of
  rounds (`Part.rounds` 0, which is one step below 1 in the window) each round makes the next, and what is long done is forgotten so that it doesn't grow (`forget`).
- What is left of an exercise can be done in another way. Counted otherwise after some sets, it becomes a row of its own.
- Changes on the way only change today; at the end one can let the workout change too, or keep what was made up as one.

**The app's part**: `trainer.dart` is the time passing (five times a second), the sounds and the bar under the pages.
`signals.dart` makes the tones and asks the platform to play them over the music, and tells it after every change how the
workout stands. The phones have a part of their own for it, in Swift and Kotlin, so no plugin. A computer beeps by itself.

**On the locked phone, and over other apps** (2026-12-28). What it says is the core's (`Run::ahead`, `GlanceView`): this
moment and up to 59 more that come by themselves, each with its words, its clock, when it ends and what one tap does
(done, start the clock, skip the rest, pause, go on, stop). A tap says which set it was about, and does nothing if that is over.
Only a clock can be stopped there, when it is held or its time is up: it is thrown away as in the app, and what shows closes, as
does its page (`_stopped`). A workout can't, as one tap by mistake would end all of it.

- **iPhone** (`ios/Runner/Signals.swift`; `ios/Widgets`, a widget extension, iOS 17): a Live Activity.
  **The signals** are the phone's own when the app isn't seen: notifications, planned 40 at a time, each to the second, with the three
  seconds before it counted in the same sound (`Signals.hand` makes the sounds, `Library/Sounds` has them). Each says what
  comes, with the core's words for the locked phone, since iOS gives no sound to one without words ("Suppressing sound … because it has no
  alert and the app is in the background", its own log), and iOS says nothing of those that were planned before one let it, so they are planned
  anew then (`Signals.learn`). Each is taken away two seconds after (`Signals.clear`) but the last, that it is one's
  turn again. They are quiet when the phone is on silent or a focus
  says so, and so is the app when it is seen (the user's choice, 2026-12-31). Until then the app played silence in the background to be able
  to give them itself: a locked iPhone lets no app *begin* to sound (a real phone's log: every signal lost without the silence), and iOS
  takes no notice of what such an app tells its Live Activity (Apple's forum, threads 716458, 724483 and 822999).
- **iOS's workout mode** (`Workout.swift`, `HKWorkoutSession`, iOS 26) keeps the app going while the phone is locked, so that it can tell
  the phone more: seen on a real phone, also when signed with a free Apple ID. One says yes to it once; nothing is collected or written to
  Health. If the app is put to sleep all the same it isn't used any more on that phone. Without it the app sleeps, and what shows goes
  on for as long as it knew of, as do the signals.
- It **goes on by itself** all the same (`ByItself` in `FriskWidgets.swift`), as a new drawing takes a second or more and a step is to come to
  the second: the moments lie on top of each other, the first uppermost, and each is masked by a clock that counts down
  to its end, in a font of our own where 0 is nothing and any other digit a block that covers all (`Until.ttf`, made and tested by
  `app/art/make-until.py`). Clocks are all that moves on a locked phone.
- **10 moments** are drawn at once, 6 while the workout mode keeps the app going, and 4 on a phone with an island (`ContentState.most`): iOS keeps what is drawn in some twenty
  versions, twice as many there. It shows nothing at all when that is more than about 2 MB or takes more than ten seconds. A moment
  weighs about 90 kB (nearly all of it clocks; one that can be read aloud weighs more, so only the first can) and takes 0.2 s in a
  simulator (one 0.6 s, sixteen 3.4–3.9 s; with an island one 1.1–2.0 s, seven 2.9–4.5 s); a locked phone may be some times slower.
  On a slow Mac with the signals showing beside it, 15 of 24 drawings of ten were given up.
- The app tells it **only what it doesn't know** (`Shown.needs`): when something was changed, and when four of the ten (three of the six, two of the
  four) have been, so that there is time for once more if iOS didn't manage to draw it. If that doesn't help, what is under them all shows: "Öppna Frisk", how long
  it has been, and the button "Uppdatera", never a clock that has stopped. What it is told may be 4 KB, so it is packed (`Packed`),
  and what doesn't fit is left out from the end.
- What was there before is **the same when it is told more** (`Moment.key`, clocks that begin when the workout did, nothing that
  fades), so that it doesn't blink. A clock that stands still is written as words: on a real iPhone `pauseTime` didn't stop it.
- `training-log.txt` (Files, On My iPhone, Frisk) says when the phone was told and tapped, what signals were planned, and when the app was put aside, with nothing of what was
  trained: a real phone can't be seen from here.
- Its **button** lies over all of them, shows nothing itself (what a button shows doesn't change by itself once it can be tapped;
  each moment draws its own words beneath it) and does what shows then (`meant`); in the second after a change it does nothing, since one meant what was there before. It carries
  with it when it begins to say "Uppdatera" (`TrainingAct.until`), as the app can't tell what iOS took notice of. A tap
  wakes the app when it sleeps. If iOS has closed it altogether a tap does nothing.
- It has the app's own **colours**, light or dark as the app looks (`Trainer._looksDark`): on the locked screen iOS says it is dark
  whatever one has chosen. An always-on screen that is dimmed is dark.
- A phone **without an island** shows nothing over other apps: there a silent notification says when it is one's turn again
  (`training-turn`), beside the sound.
- **Android** (`Going.kt`): a notification that stays, of a service of the type `health`, which keeps the app going, with a wake lock
  only while there is a signal to give. Its channel is of the usual importance without a sound, since silent ones aren't shown on
  a locked phone, and its view is our own (`res/layout/going.xml`) for a clock that can be read from the floor.
- **If the app can't on Android** the phone says it: every signal is also planned as a notification three seconds late, and taken back
  when the app has given it.
- Without a Mac or a phone here, `iphone.yml` and `android-phone.yml` start a workout and a clock (`crates/core/examples/going.rs`)
  in a simulator and an emulator, lock them, press the button and take photos. On the iPhone a test of Apple's kind does it
  (`.github/iphone`), since no other tool can see into a Live Activity; it fails when nothing shows, and `-strict YES` keeps the
  simulator from drawing anything anew by itself, as it does now and then. A simulator that has just been made goes through all the widgets it
  came with before it asks for ours, for minutes on a busy Mac, and shows nothing until then: the tests wait for it. `iphone-lab.yml` films only the widget with its app closed
  (`.github/iphone/lab`; "[lab]" in the message of a commit runs it alone, in minutes,
  and with "[phone]" too the locked phone's test) and weighs what iOS keeps of it. What they can't show: sound beside music, a phone on
  silent, and whether iOS keeps the app going for a whole workout.

**In the log** a session is frozen as it was, with its sets (`session`, `session_set`), and each set can be corrected.
Something done without the app is an activity with minutes, how hard it was and how far (`training::far`: m, km, mil, miles,
kept in metres with the unit it was written in), or one of one's workouts, found by its name.

**Kcal** (`burn.rs`) are shown as "ca" and never added to what one may eat: the goal has how active one is in it, and "Mät
min förbrukning" follows the weight, so it would count twice. METs from the 2024 Adult Compendium of Physical Activities
and the one of 2011, read through search as their own site is closed to the workspace: weights 3.5, a circuit 5.8, yoga
and stretching 2.3, walking 3.5, running 8.4 (between jogging, 7.0, and 9.7 km/h, 9.8), cycling 7.0, swimming 6.0, floorball
as field hockey 7.8, football 7.0, tennis 6.8, hiking 5.3, cross-country skiing 9.0, climbing 5.8, dancing 7.3. How hard
it was moves it by our own guess (0.8, 1, 1.3); in tens.

**The week** (`app/training_trends.rs`, `WeekBars` last in the day's card in Logg, under a line since it is a week and not the day): against the public advice
(Folkhälsomyndigheten 2021, as WHO's), 150 minutes that raise the pulse and strength on two days. A minute counts from 3
METs and twice from 6, with how hard it was in it, so an easy walk gives nothing. Lifting is counted in days, from three sets, and not
in minutes; a workout that is mostly rounds is both, and of others only the exercises in Kondition give minutes. A day shows its
own week as it was by then. After four weeks without training the log says nothing of it.

**Trender** has Mat | Träning | Kropp, for the same days. Minutes in columns; what each exercise was the first time and the last (the best
set of each); sets a week for each muscle, drawn on the figure and in bars, and for one's own groups. A set counts in full for the
muscles an exercise trains most and by half for the others; warming up doesn't count. All green is ten sets a week (ACSM's
advice for a muscle to grow). An exercise's page has a curve of the best of each time: of the weight when that is how it mostly is
done, else of the reps, seconds or metres; one for each way it has been counted.

**The reminder** (`reminder.dart`, phones only: a computer can't say it with the app closed) comes so many days (1–365) after one trained
last, at the time one picks (17:00 until then; `training/reminder.rs` reads it as one writes it), and then only as often again, so opening the app for the food never makes it nag. The phone is told anew when the app starts and
when it is left. It is this device's own choice. Android forgets its alarms when it is turned off, so `Reminder` in
`Signals.kt` keeps it and `Restarted` tells it again. Not tried on a real phone yet.

**A workout in a file** (`app/training_share.rs`, `workout.json` in a `.frisk`): opened as a recipe's is (`share.rs` has the
unpacking and its limits for both). Version 2 says in each row what is counted; version 1 is still read. With it come the exercises that are one's own or changed, and their photos; not when it was
done, nor how heavy. Whoever gets it keeps their own exercise when they have the same one or one called the same, and a workout that is
there already gets another beside it.

**In order**: workouts are dragged on the page, or moved with Alt and the arrows or a screen reader's actions; one order for all of them, as one may be
in several groups.

Used through a whole workout on a real iPhone, locked (2027-01-02): the signals came on time, one of their texts
showed at a time and went away by itself, and the locked screen neither blinked nor stopped.

Left: runs ([#2](https://github.com/thejordans/frisk/issues/2)).
