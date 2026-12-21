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
  Simulator and on macOS, a screenshot of each, and an unsigned .ipa, kept as artifacts.

Verified 2026-12-21: the integration test against the real Rust library passes on Linux, on
macOS and on an iOS Simulator (CI); Android builds (CI). The app showed "Kärnan 0.1.0 · SQLite
3.50.2" on Linux. Still to see with our own eyes: a real iPhone (a free-Apple-ID sideload of the
.ipa), an Android phone (the APK), Windows (nothing builds it yet).

The first iOS run hung: `flutter test` waited for the app on a freshly booted simulator until the
run was cancelled. Launching the app once with `simctl` first (which the screenshot step does)
and giving the test 15 minutes fixed it; if it hangs again, `ios-simulator.log` in the artifacts
has the app's own log.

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

Not yet: compacting old changes, sharing scopes (which rows go to which peers), and the transports.

## Importing Food (phase 1, 2026-12-21)

`frisk import-food` (`crates/cli/src/import_food.rs`) reads Food's backup and writes it through the
store, so the import is ordinary changes that sync like any other. Food's ids become UUIDv5 of
"food:<kind>:<id>" (one namespace for all), and ids inside JSON follow (a log entry's facts and
picks, a dish's facts). Photos: the original of each (Food's own copies at 640 and 1600 px are
made again by Frisk when needed) is copied to `blobs/` as its BLAKE3 hash; rotation and crop come
along. The old "fast" tag on quick entries becomes "out". Food's weekly-menu and stage-2 shopping
tables (one row each, unused) are left behind.

`frisk verify` counts every recipe again with the ported code and compares it with the kcal Food
stored: on the backup of 2026-12-21 all 54 recipes agree.
