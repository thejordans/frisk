Read `README.md` first, then `docs/PLAN.md` (goals, decisions, phases) and `docs/ARCHITECTURE.md`
(what has been built, a section per feature).

- All rules and logic go in the Rust core (`crates/core`); the bridge (`crates/bridge`) only converts
  types; the Flutter app only presents. If it needs a test, it belongs in Rust.
- After changing `crates/bridge/src/api`, run `flutter_rust_bridge_codegen generate` in `app/` and
  commit the generated files with it.
- The UI is Swedish and English, every string in both `app/lib/l10n/app_sv.arb` and `app_en.arb`; code,
  comments and docs in English.
- Food's design is the spec. Build screens from `app/lib/src/ui/` (`AppPage`, `showAppSheet`, `Fold`, `Hit` …;
  icons from `Ic`), with Food's own page open beside you, and photograph the two next to each other at phone and
  computer size before calling a screen done (ARCHITECTURE, "Food's design").
- Before committing, run the checks listed in the README ("Developing").
- Food (`thejordans/food`) is left alone while Frisk is built; port from it, don't change it.
- Keep the README, PLAN and ARCHITECTURE current when you add, move or retire something.
