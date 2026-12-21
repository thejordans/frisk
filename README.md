# Frisk

A native, local-first app for food, health and training: iPhone, iPad, Mac, Android, Linux and
Windows. Flutter UI, Rust core, no accounts, fully offline. It grows out of Food
(`thejordans/food`, https://food.thejordans.app), which stays live and untouched until Frisk
replaces it.

- [docs/PLAN.md](docs/PLAN.md): the plan: goals, decisions, architecture, phases. Start here.
- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md): what has been built and how, a section per feature.

**Status**: phase 0 (groundwork). The app starts, calls the Rust core and shows its version and
SQLite's; nothing else yet.

## Layout

```
Cargo.toml            the Rust workspace (crates/*); rust-toolchain.toml pins Rust
crates/core/          frisk_core: domain logic, database, sync, formats (all the rules)
crates/bridge/        frisk_bridge: the thin API the app calls (flutter_rust_bridge)
app/                  the Flutter app (lib/, test/, integration_test/, one folder per platform)
app/rust_builder/     the Flutter plugin that builds crates/bridge for each platform (cargokit)
app/lib/src/rust/     Dart bindings generated from crates/bridge/src/api (don't edit)
docs/                 PLAN.md, ARCHITECTURE.md
.github/workflows/    ci.yml and apple.yml (both on every push)
```

The plan's other crates (exchange, geo, net, cli, wasm) and `native/` arrive with the phases
that need them.

## Developing

Needs [Rust](https://rustup.rs) (the version in `rust-toolchain.toml` installs itself),
[Flutter](https://docs.flutter.dev/get-started) at the version in `app/pubspec.yaml`
(`environment.flutter`), and `cargo install flutter_rust_bridge_codegen --version 2.13.0 --locked`
(the same version as the `flutter_rust_bridge` dependency on both sides).

```bash
cargo test --workspace                       # the core's tests
cd app
flutter run                                  # on this machine (or -d <device>)
flutter test                                 # widget tests (no Rust needed)
flutter test integration_test                # against the real Rust library
flutter_rust_bridge_codegen generate         # after changing crates/bridge/src/api
```

The first build for a platform compiles the Rust crates for it (cargokit adds the Rust target with
rustup), so it takes a few minutes.

Before committing: `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`,
`cargo test --workspace`, and in `app/`: `dart format lib test integration_test`, `flutter analyze`,
`flutter test`. CI runs the same, plus the Linux integration test and an Android build.

### Per platform

- **Linux**: `sudo apt install clang cmake ninja-build pkg-config libgtk-3-dev` (or your distro's
  equivalents), then `flutter run -d linux`.
- **Android**: Android Studio (or the command-line SDK) with an NDK; `flutter doctor` says what's
  missing. CI uploads a debug APK on every run (Actions → the run → Artifacts).
- **Apple** (on a Mac): Xcode and CocoaPods; `flutter run -d macos`, or `flutter run` with an
  iPhone connected (sign with your Apple ID in Xcode: open `app/ios/Runner.xcworkspace`, Runner →
  Signing & Capabilities → Team). Bundle id `com.brallex.frisk`. Without a Mac: the Apple workflow
  (every push) runs the integration test on an iOS Simulator and on macOS and keeps a screenshot
  of each plus an unsigned `Frisk-unsigned.ipa` for two weeks (Actions → the run → Artifacts). The
  .ipa can be signed and installed on an iPhone with a free Apple ID by a tool such as Impactor or
  Sideloader on Linux; such installs expire after 7 days. Use a separate Apple ID for that, not the
  one with your iCloud.
- **Windows**: Visual Studio with "Desktop development with C++"; `flutter run -d windows`.

## Where everything is

| What | Where |
|---|---|
| Code | `thejordans/frisk` (**public**, MIT licence), laptop checkout `~/thejordans/apps/frisk` |
| Identity | bundle id / application id `com.brallex.frisk` on every platform; published as Brallex |
| Old app (live until Frisk replaces it) | `thejordans/food`, backups in `thejordans/food-data` |
| Secrets | none yet (Apple and Android signing come with the first releases) |
