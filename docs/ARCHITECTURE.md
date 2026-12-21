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
