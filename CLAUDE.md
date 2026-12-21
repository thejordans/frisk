Read `README.md` first, then `docs/PLAN.md` (goals, decisions, phases) and `docs/ARCHITECTURE.md`
(what has been built, a section per feature).

- All rules and logic go in the Rust core (`crates/core`); the bridge (`crates/bridge`) only converts
  types; the Flutter app only presents. If it needs a test, it belongs in Rust.
- After changing `crates/bridge/src/api`, run `flutter_rust_bridge_codegen generate` in `app/` and
  commit the generated files with it.
- The UI is Swedish, with every string meant to move into ARB files (i18n comes in phase 2); code,
  comments and docs in English.
- Before committing, run the checks listed in the README ("Developing").
- Food (`thejordans/food`) is left alone while Frisk is built; port from it, don't change it.
- Keep the README, PLAN and ARCHITECTURE current when you add, move or retire something.
