# Frisk

A native, local-first app for food, health and training: iPhone, iPad, Mac, Android, Linux and
Windows. Flutter UI, Rust core, no accounts, fully offline. It grows out of Food
(`thejordans/food`, https://food.thejordans.app), which stays live and untouched until Frisk
replaces it.

- [docs/PLAN.md](docs/PLAN.md): the plan: goals, decisions, architecture, phases. Start here.
- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md): what has been built and how, a section per feature.
- [docs/DESIGN.md](docs/DESIGN.md): how it looks, works and speaks: the rules for every screen.

**Status**: the daily food app (phase 2) does what Food does and looks as it does, in Swedish and English. Träning has
exercises, workouts, doing them with timers, the log of them, trends and the week's goal. One's own
devices sync directly or through a folder, and shopping lists, weekly menus and collections are shared
with others. What is next is in [the issues](https://github.com/thejordans/frisk/issues?q=is%3Aissue%20label%3Aepic): an epic for each
big thing, with its steps.

## Layout

```
Cargo.toml            the Rust workspace (crates/*); rust-toolchain.toml pins Rust
crates/core/          frisk_core: all the rules
  src/food/           Food's logic, a module per Food file (parse, nutrients, balance, trends …)
  src/training/       training: what to aim for, rests, a workout while it is done, Frisk's own exercises
  src/store/          the SQLite database: schema, change log, merge, reading the kitchen
  src/app/            what the screens show and do: view models and commands
  src/chart.rs        curve helpers for charts
crates/net/           frisk_net: devices talking to each other directly (iroh)
crates/bridge/        frisk_bridge: the thin API the app calls (flutter_rust_bridge)
crates/cli/           frisk_cli: the `frisk` command-line tool
app/                  the Flutter app (lib/, test/, integration_test/, one folder per platform)
app/ios/Widgets/      a workout on the locked iPhone (a widget extension); Android's is Going.kt
app/art/              the icon and the icon font: what they are drawn from, and the scripts that make them
app/rust_builder/     the Flutter plugin that builds crates/bridge for each platform (cargokit)
app/lib/src/rust/     Dart bindings generated from crates/bridge/src/api (don't edit)
docs/                 PLAN.md, ARCHITECTURE.md, DESIGN.md
CHANGELOG.md          what is new in each version
scripts/version.py    says, sets and checks the version, which stands in three files
.claude/skills/       release: how a version, or an alpha on the way to one, is made and described
.github/workflows/    ci.yml and apple.yml (on every push of more than words), android-phone.yml and iphone.yml
                      (a locked phone, when its own part changes; .github/iphone presses the iPhone's button),
                      iphone-lab.yml (only what the locked iPhone shows, on its own, and what it weighs)
```

The plan's other crates (exchange, geo, net, wasm) and `native/` arrive with the phases that
need them.

## The frisk tool

```bash
cargo run --release -p frisk_cli -- import-food --from ../food-data --to ~/food.frisk --person 1
cargo run -p frisk_cli -- import-food --from ../food-data --to /tmp/frisk/frisk.db   # as a database
cargo run -p frisk_cli -- stats /tmp/frisk/frisk.db     # rows per table
cargo run -p frisk_cli -- lmv-data --from answers --to crates/core/data/lmv.tsv --day 2026-12-23  # Livsmedelsverket's foods (ARCHITECTURE, "Tending the library")
cargo run -p frisk_cli -- verify /tmp/frisk/frisk.db    # recount every recipe against what Food stored
```

**A device that is always on.** Phones sleep, so two of them seldom meet. On a computer at home:

```sh
cargo install --git https://github.com/thejordans/frisk frisk_cli
frisk serve --dir ~/frisk-data --name Hemservern --invite   # shows a code: Frisk > Profil > Läs in en kod
frisk serve --dir ~/frisk-data --name Hemservern            # from then on, e.g. as a systemd user service
```

It needs no open port, holds everything (keep the folder private), and makes a copy a day in `Kopior/`.

`import-food` reads Food's nightly backup (a checkout of `thejordans/food-data`: `kitchen.db` and
`images/`). Food's ids become stable UUIDs, so importing again gives the same ids. Photos are copied
to `blobs/` next to the database, named by their hash. A `.frisk` file is all of it in one, to open
in the app (Profil → Hämta in från fil), where it is merged with what is there. (One recipe, shared
from its page, is a `.frisk` too: it is shown first, then added.) `--person` picks whose log, weight, goals,
collections and lists come along (Food's person id; without it only the shared kitchen).

## Developing

Needs [Rust](https://rustup.rs) (the version in `rust-toolchain.toml` installs itself),
[Flutter](https://docs.flutter.dev/get-started) at the version in `app/pubspec.yaml`
(`environment.flutter`), and `cargo install flutter_rust_bridge_codegen --version 2.13.0 --locked`
(the same version as the `flutter_rust_bridge` dependency on both sides).

```bash
cargo test --workspace                       # the core's tests
cd app
flutter run                                  # on this machine (or -d <device>)
FRISK_DIR=/tmp/frisk flutter run -d linux    # with its data in another folder
flutter test                                 # widget tests (no Rust needed)
flutter test integration_test                # against the real Rust library, at a computer's size and a phone's
                                             # (FRISK_SIZE=desk or phone: one of them, small: the low window
                                             # a Mac opens with; FRISK_TRACE=1: says each step)
flutter_rust_bridge_codegen generate         # after changing crates/bridge/src/api
```

The first build for a platform compiles the Rust crates for it (cargokit adds the Rust target with
rustup), so it takes a few minutes.

Before committing (and with `cargo fmt` run last, since clippy's fixes can be reformatted):
`cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`,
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
  of each plus an unsigned `Frisk-unsigned.ipa` for two weeks (Actions → the run → Artifacts), and
  puts the newest .ipa that passed at a fixed address, for trying out what is being worked on, no sign-in needed:
  [latest-build](https://github.com/thejordans/frisk/releases/tag/latest-build). The newest version is at
  [releases/latest](https://github.com/thejordans/frisk/releases/latest). The .ipa is marked with the right to
  Health, for iOS's workout mode (`Runner.entitlements`). The
  .ipa can be signed and installed on an iPhone with a free Apple ID by
  [iloader](https://github.com/nab138/iloader) ("Import any IPA"; Linux, Windows, macOS); such installs
  expire after 7 days. Use a separate Apple ID for that, not the one with your iCloud. On Linux it needs
  `usbmuxd`; plug the phone in before starting it. (Impactor was archived 2026-12-04; its sign-in
  answers HTTP 503.)
- **Windows**: Visual Studio with "Desktop development with C++"; `flutter run -d windows`.

### Versions

[CHANGELOG.md](CHANGELOG.md) says what is new in each: v0.1.0, v0.1.1 (something mended), v0.2.0 (something new), and v1.0.0
when Frisk has replaced Food. Something big is built in steps (an epic and its sub-issues), and each step comes out on the way:
v0.2.0-alpha.1, v0.2.0-alpha.2 …, v0.2.0-beta.1 when all of it is there, and then v0.2.0. Those are marked as prereleases, and
[releases/latest](https://github.com/thejordans/frisk/releases/latest) is always the last finished one. A pull request that changes the app
carries the next number and its description:

```sh
python3 scripts/version.py 0.2.0-alpha.1     # the app, the Rust crates and the lock file
python3 scripts/version.py --check           # they agree, and CHANGELOG.md describes it (CI checks it too)
```

When it has been merged and the Apple workflow has passed on `main`, that workflow makes the tag and the release with the
.ipa (its job `version`). Nobody tags by hand. Profil shows which version one has; the phone's own settings say only 0.2.0, since Apple
takes nothing but three numbers. How to choose the number and write
the description: [.claude/skills/release/SKILL.md](.claude/skills/release/SKILL.md).

## Where everything is

| What | Where |
|---|---|
| Code | `thejordans/frisk` (**public**, MIT licence; `crates/core/data/lmv.tsv` is Livsmedelsverket's, CC BY 4.0), laptop checkout `~/thejordans/apps/frisk` |
| Identity | bundle id / application id `com.brallex.frisk` on every platform; published as Brallex |
| Old app (live until Frisk replaces it) | `thejordans/food`, backups in `thejordans/food-data` |
| Secrets | none yet (Apple and Android signing come with the first releases) |
