# Frisk — plan

**Frisk** (Swedish for healthy, fresh). Written 2026-12-21 in `thejordans/apps` and moved here
the same day as the starting document. Change it deliberately, and date the decisions you change;
what has been built is recorded in `docs/ARCHITECTURE.md`.

## In one paragraph

A native app for food, health and training on iPhone, iPad, Mac, Android, Linux and Windows. It
grows out of Food (https://food.thejordans.app): recipes, ingredients and nutrition, the food log,
goals and trends, then workouts, runs with GPS, and syncing with Apple Health and Health Connect.
It is **local-first**: every install holds all its data in a local SQLite database, works fully
offline, has **no accounts**, and starts from a clean slate or from data packs the user picks.
Data moves between devices and people by export/import, a synced folder or device to device.
The UI is **Flutter**; the logic, database, sync and file formats are a **Rust core**;
HealthKit, Health Connect and GPS recording are small native modules in Swift and Kotlin.

## Goals and non-goals

Goals
- Apple first (the family's iPhones, iPads and Macs), and just as good on Linux (my laptop and
  desktop); Android and Windows for friends and family.
- Fully offline: everything works with no network. Online is optional (barcode lookups,
  downloading packs, sync).
- No accounts, no server we have to run for the app to work. The user owns their data, in open
  formats they can export at any time.
- One UI codebase, one logic codebase; native code only where a platform API demands it.
- Replace Runkeeper for me: build and log workouts, record runs with GPS, keep the history.
- Feature parity with today's Food for what the family uses, before Food is retired.

Non-goals (for now)
- An Apple Watch app (only my parents wear one; they record with Apple's Workout app and we read
  it from HealthKit).
- Real-time collaborative editing of the same text.
- A web version of the app (the website becomes a public catalog, below).
- Social features, leaderboards, anything that needs an identity.

## Decisions

| Topic | Decision | Why |
|---|---|---|
| UI | **Flutter** (Dart), one app for iOS, iPadOS, macOS, Android, Linux, Windows | First-class Linux desktop, smooth rendering (Impeller), one UI codebase |
| Logic | **Rust core** in a Cargo workspace, called from Flutter through **flutter_rust_bridge** | One tested source of truth; the hard parts (sync, merging, formats, GPS math) are on the device now; compiles to WASM for the catalog site and tools |
| Storage | **SQLite** on the device (rusqlite, migrations in the core) | Same model as Food's D1, easy to inspect, export and back up |
| IDs | **UUIDv7** for every row; no auto-increment numbers | Devices create rows offline without clashing; v7 sorts by time |
| Sync model | An **operation log** (row, field, value, hybrid logical clock, device), merged **last-write-wins per field**; deletes are tombstones | Simple, deterministic, debuggable; fits relational data better than a document CRDT (Automerge/Loro) |
| Files | Photos and GPS tracks are **content-addressed blobs** (named by their BLAKE3 hash) | Never edited, so syncing is copying what's missing |
| Transport | Pluggable: (1) export/import files, (2) a synced folder, (3) device to device with **iroh**; later maybe an encrypted drop box | No accounts; works with whatever cloud a person already has |
| Accounts | **None.** A device has a random id and a display name for "who changed this" | Everything is local; sharing is explicit |
| Native modules | **Swift**: HealthKit, background GPS recording, widgets. **Kotlin**: Health Connect, foreground location service | These APIs aren't fully hidden by any cross-platform layer; the run recorder must be robust |
| Website | food.thejordans.app becomes a **static, public catalog** of recipes and ingredient packs, generated from the export format, with links that open the app | No login or database to run; anyone can download into their app |
| Language | **Swedish first**, but strings in ARB files from day one so English can be added | Friends on Android/Windows may not all read Swedish; adding i18n later is painful |
| Look | **Food's design is the spec** (2026-12-24): every screen looks and works as Food's does on a phone and on a computer, unless there is a reason noted in ARCHITECTURE ("Food's design"). White + deep green `#1d5b42`, copper `#c27a3d`, full dark theme, Figtree | The family knows Food, and its design was worked out over a long time |
| Licence and repo | **MIT**, repo **public** (2026-12-21); published as **Brallex**, bundle id `com.brallex.frisk` | Open format, open code; public repos get free macOS runners, so no Mac is needed |
| Food (SvelteKit) | **Left alone** while the new app is built; retired only when the new one is good enough (see "Leaving Food") | No disruption for the family |

## Architecture

```
┌─────────────────────────── Flutter app (Dart) ───────────────────────────┐
│ screens and sheets · charts · camera/barcode · maps · share sheet         │
│ state: Riverpod (or similar) over streams from the core                   │
└───────────────┬───────────────────────────────────┬─────────────────────┘
                │ flutter_rust_bridge                │ platform channels
┌───────────────▼──────────────────────┐  ┌──────────▼───────────────────────┐
│ Rust core                            │  │ Native modules                    │
│ domain   recipes, parsing, scaling,  │  │ Swift:  HealthKit, run recorder   │
│          nutrition, goals, balance,  │  │         (CoreLocation, background)│
│          trends, shopping, workouts  │  │         widgets / Live Activities │
│ store    SQLite, migrations, queries │  │ Kotlin: Health Connect, run       │
│ sync     op log, HLC, merge, blobs   │  │         recorder (foreground svc) │
│ exchange file format, data packs,    │  └───────────────────────────────────┘
│          GPX/FIT/TCX import + export │
│ net      iroh peers, folder sync,    │  ┌───────────────────────────────────┐
│          Open Food Facts lookups     │  │ Catalog site (static)             │
│ geo      track smoothing, distance,  │──│ built from packs in a git repo;   │
│          splits, pace, elevation     │  │ core as WASM for reading packs    │
└──────────────────────────────────────┘  └───────────────────────────────────┘
```

Rules
- The core owns all data and logic. Dart has no business rules beyond presentation; if something
  needs a test, it belongs in Rust.
- The core exposes **queries that return view models** and **commands that write operations**;
  every write goes through the operation log, so sync never misses a change.
- The core runs off the UI thread; long work (imports, sync, track processing) reports progress.

## Repo layout (proposed)

```
frisk/
  crates/
    core/          domain + store + sync (the library Flutter calls)
    exchange/      file format, packs, GPX/FIT/TCX
    geo/           GPS processing
    net/           iroh: devices talking directly
    cli/           a command-line tool: import Food's kitchen.db, build packs, inspect a database
    wasm/          the core for the catalog site
  app/             the Flutter app (lib/, ios/, macos/, android/, linux/, windows/)
  native/
    ios/           Swift packages (HealthKit, run recorder) used by app/ios and app/macos
    android/       Kotlin modules (Health Connect, run recorder)
  catalog/         the static catalog site generator
  docs/            PLAN.md (this), ARCHITECTURE.md (a section per feature, like Food's)
  .github/workflows/
```

## Data model

Start from Food's schema (`thejordans/food` `db/schema.sql`) and keep what the family uses:

- **Kitchen**: `recipe`, `step`, `ingredient`, `tag`, `recipe_image`, `grocery` (the ingredient
  library) + `grocery_unit`, `grocery_barcode`, `grocery_part`, `tool`, `place`, `dish`, `dish_part`.
- **Personal**: the food log, goals, profile, weight, usual kinds (`food_kind_pref`), favourites,
  ratings.
- **Shared between people**: collections (incl. weekly menus) and shopping lists with their items,
  sections and choices.
- **Dropped**: `person`, the share tables and everything about Cloudflare Access; sharing becomes
  "this collection/list syncs with these paired devices".
- **New**: workouts (exercises, templates, sessions, sets), activities (runs, walks, rides) with a
  track blob, health samples read from HealthKit/Health Connect, pack subscriptions, devices.

Principles carried over from Food
- **Frozen values** in the log: an entry stores the nutrition it gave when logged
  (Food's ARCHITECTURE, "Food log"); editing a recipe later doesn't change the past.
- The editor text format (`## ` sections, `> ` tips, one line per ingredient/step) stays, both in the
  app and as the human-readable export.

New principles
- Every row has `id` (UUIDv7), and the op log records each field change with an HLC timestamp and
  the device id. The tables are the merged current state; the op log is the history.
- Rows that came from a pack keep `origin` (pack id + version + the pack's row id), so updating a
  pack updates the rows you haven't changed and leaves your edits alone.
- Old operations can be compacted into a snapshot once every known peer has seen them.

## Sync

The merge (in the core)
- Each device appends operations to its own log. To sync, a device takes in other devices'
  operations it hasn't seen and applies them; for each field the operation with the highest HLC
  wins (device id breaks ties). The same set of operations gives the same state on every device,
  whatever the order.
- Deletes are tombstones (a field `deleted = true`), so a deleted row doesn't come back from an
  old device. Ordered lists (steps, list items) use fractional positions, so two inserts don't
  clash.
- What syncs is chosen per **scope**: "my things" (everything personal) only to my own devices;
  a shared shopping list or collection to the devices it's shared with.

Transports, in the order to build them
1. **Export/import**: a backup file (the whole database + blobs), and single items (a recipe, a
   collection, a workout) through the share sheet, AirDrop, email or a file.
2. **Synced folder**: each device writes its operations as append-only files in a folder the user
   picks (iCloud Drive, Dropbox, Google Drive, OneDrive, Nextcloud, Syncthing) and reads the
   others'. No server; works on every platform (on iOS through the document picker with a
   security-scoped bookmark).
3. **Device to device with iroh**: pair by scanning a QR code; peers sync on the local network or
   through a relay (n0's public relays, or our own on jordan-server). This is how family members
   share a shopping list without sharing a cloud account.
4. *(Maybe)* **Encrypted drop box**: a tiny Worker or jordan-server storing end-to-end encrypted
   operation files under a random sync key, for devices that are never online at the same time.

Backups
- With no accounts, a lost device without sync or a backup is lost data. The app makes backups
  hard to miss: an automatic backup to a chosen folder, and a reminder when there's none. (Built 2026-12-22;
  on phones the folder is the app's own: iCloud Drive and the like need the bookmark of 2. above.)

## Sharing, packs and the catalog

- **One recipe** is built (ARCHITECTURE, "Sharing a recipe"): a zip with one `recipe.json` and the
  photos, simpler than what follows, which is for packs.
- **The exchange format**: a zip with `manifest.json` (format version, what's inside, origin),
  items as JSON (one file per recipe/ingredient/...), and blobs by hash. The same format is a
  single shared recipe, a pack and a backup's item part.
- **Packs** are versioned collections: "Livsmedelsverket's foods" (with the attribution its licence
  asks for), "Our ingredient library", "The Jordans' recipes", a restaurant's dishes, a salad bar.
  A pack can be downloaded once or followed for updates. Anyone can make one.
- **The catalog site** (food.thejordans.app, later under the new name): a static site generated
  from packs kept in a git repo; browse and read every public recipe; "Open in the app" and
  "Download" on each. Links like `/r/<slug>` open the app on phones (Universal Links / App Links)
  and import the recipe.
- **Publishing**: in the app, "Publish to the catalog" exports the pack; a GitHub Action (or the
  CLI) commits it and rebuilds the site.
- **Open Food Facts**: barcode and name lookups stay online-only and optional; what's found is
  saved locally.

## Platform integrations

| What | iOS / iPadOS | macOS | Android | Linux / Windows |
|---|---|---|---|---|
| Barcode scanning | Camera (mobile_scanner / AVFoundation) | Camera where present | Camera (ML Kit) | Type the code; webcam later if worth it |
| Health data | HealthKit: read weight, energy burned, workouts (incl. Apple Watch); write workouts and nutrition | HealthKit (macOS 14+, iPad apps on Mac) | Health Connect | — |
| GPS runs | Native recorder: CoreLocation with background location, pause/auto-pause, Live Activity | — | Native recorder: foreground service with fused location | — (view and import only) |
| Maps | MapLibre; offline maps from PMTiles for the area of a run | same | same | same |
| Workout import | GPX/FIT/TCX files; **Runkeeper's export** (GPX + CSV) so my history comes along | same | same | same |

## Leaving Food (the SvelteKit app)

- Food stays untouched and live during the whole build; no changes to it for this work.
- The CLI imports Food's data from the nightly backup (`thejordans/food-data` `kitchen.db` +
  `images/`) into the new database, so the family starts with everything they have today.
  Re-run it as often as needed; it's idempotent (stable UUIDs derived from Food's ids).
- The public recipes and the ingredient library become the first packs on the catalog.
- **Food is retired when**: the family uses the new app day to day for a few weeks, the log, recipes,
  lists and menus have everything they use, the catalog serves the public recipes, and a last
  import has run. Then the Pages project, D1, R2 and Access application go, and `food-data` is
  archived. Write that up in Food's docs and the apps README when it happens.

## Phases

Each phase ends with something the family can use or that I can test on real devices.

**What is left is in the issues** (2027-01-02), an epic for each big thing with its steps, and is planned there from now on. The
phases below say what was planned and built. In this order, which can change:

| Epic | Was phase | Comes out as |
|---|---|---|
| [Runs](https://github.com/thejordans/frisk/issues/2) | 6 | v0.2.0, each step an alpha on the way |
| [Installing Frisk like any other app](https://github.com/thejordans/frisk/issues/3) | 2 (TestFlight, files for Linux, Android and Windows) | |
| [Health: Apple Health and Health Connect](https://github.com/thejordans/frisk/issues/4) | 5 | |
| [Packs, and a public catalog of recipes](https://github.com/thejordans/frisk/issues/5) | 3 | |
| [Frisk takes over from Food](https://github.com/thejordans/frisk/issues/6) | 8, and a relay of our own from 7 | v1.0.0 |

**0. Groundwork** — *built 2026-12-21 except running on Apple, Android and Windows devices
(docs/ARCHITECTURE.md, "Groundwork")*
- New repo, Cargo workspace, Flutter app skeleton, flutter_rust_bridge wired up, CI building the
  core and running its tests on Linux, plus one Flutter build per platform family.
- Done when: "hello from Rust" shows on an iPhone, a Mac, Android and Linux. (Without a Mac:
  the integration test on macOS and an iOS Simulator in CI, plus the .ipa sideloaded on an
  iPhone with a free Apple ID.)

**1. The core** — *built 2026-12-21, except the exchange format, moved to phase 3 where packs and
the catalog use it (docs/ARCHITECTURE.md, "Food's logic in Rust", "Store and sync", "Importing Food")*
- Port Food's pure logic to Rust with its Vitest tests as the spec: parsing, editor format,
  amounts and units, scaling, alternatives, step references, nutrition, recipe nutrition,
  goals, tracking/balance, quality and advice, shopping merge, weeks, trends, chart curves.
- SQLite store and migrations; the op log and merge, with property tests (any order of the same
  operations gives the same state).
- The exchange format; the CLI importing Food's `kitchen.db`.
- Done when: all ported tests pass and the CLI turns today's backup into a working database.

**2. App v1 — the daily food app, offline** — *first part built 2026-12-22 (docs/ARCHITECTURE.md,
"The app"): the log's day view with kcal, points and Balans, adding by search, amount or quick entry,
weight; recipes (search, categories, scaling, stars, editing as text); shopping lists; the library;
profile and goals; everything in one file. Barcode scanning with Open Food Facts came the same day.
The log's calendar and trends came after it, then collections and weekly menus with suggestions,
then picking alternatives and kinds on a recipe and changing its ingredients for one entry,
then photos in the recipe editor, turned and cropped, then places and dishes to eat out,
then automatic copies and Frisk's own icon,
then tips and suggestions (log, Balans, shopping list, recipes) and the dietary advice behind them,
then filtering and sorting recipes,
then sharing one recipe in a file (2026-12-23),
then tending the ingredients: removing, merging, their place in the library, Livsmedelsverket's values
(all of them in the app), ones made of others,
then one's own Balans targets and points budget,
then Redskap: the tools and which recipes need them, then English (2026-12-23). What Food can do is here,
with shopping lists, weekly menus and collections shared directly between people (phase 7, 2026-12-23).
Its screens were first built from Flutter's standard parts, not from Food's design; on 2026-12-24 all of them were
compared with Food side by side and rebuilt (docs/ARCHITECTURE.md, "Food's design").*
- Food log (day view, add sheet, calendar), recipes (browse, read, scale, edit), ingredient library,
  barcode scanning + Open Food Facts, shopping lists, collections and weekly menus, profile and
  goals, trends. Backups to a folder; export/import of single items.
- TestFlight for the family; APK or Play internal testing for Android; AppImage/Flatpak for Linux.
- Done when: I log every day in it for two weeks without opening Food.

**3. Sync and the catalog** — *syncing one's own devices through a folder is built (2026-12-23, ARCHITECTURE,
"Syncing through a folder"); not on Android, whose folders need a way of their own*
- The exchange format (moved here from phase 1): recipes, ingredients and packs as JSON in a zip.
- Synced-folder sync between my own devices; packs (download, follow, update); the static catalog
  site with deep links; publishing from the app.
- Done when: my phone, Mac and Linux machines stay in step through a folder, and a friend can
  install the app and download our recipes from a link.

**4. Workouts** — *first the menu, Mat as one page and rules for what to use when (2026-12-25, ARCHITECTURE, "The menu,
Mat, and what to use when"), so that Träning gets a place beside Logg and Mat and is built of the same parts. Then
Kropp, Profil as a list and four signs with one meaning each, from a second design session ("Kropp, and a goal that
moves gently"). Exercises, workouts, doing them with timers and the log were built 2026-12-26 after a third design
session (ARCHITECTURE, "Träning"), and after them trends, the week's goal, a reminder and sharing a workout in a file. On the
locked phone, and heard there, since 2026-12-28*
- Exercises, templates, logging sessions and sets, history and progress charts.

**5. Health integrations**
- HealthKit and Health Connect: weight and energy in (replacing typing them), workouts out,
  Apple Watch workouts in for my parents.

**6. Runs**
- Native recorders, maps, splits and pace, elevation, GPX/FIT/TCX import/export, Runkeeper import.
- Done when: Runkeeper can be deleted from my phone.

**7. Family sharing device to device** — *built (2026-12-23, ARCHITECTURE, "Devices talking directly"): pairing, one's own
devices, shared lists, menus and collections. Left: maybe our own relay*
- iroh pairing and sync for shared lists and collections. Move this earlier if shared shopping
  lists are missed in phase 2.

**8. Retire Food** (see "Leaving Food").

## Distribution and CI

- **Apple**: Apple Developer Program ($99 a year) for TestFlight and the App Store; one bundle id
  family `com.brallex.frisk`, enrolled as an individual (the App Store shows the legal name as
  seller; "Brallex" as seller would need a company). No Mac of our own: the repo is public (MIT,
  2026-12-21), so GitHub's macOS runners are free; CI builds, tests on the iOS Simulator, and with
  the paid membership signs and uploads to TestFlight with an App Store Connect API key. Before
  that, test installs on an iPhone use a free Apple ID (7-day builds).
- **Android**: a signing key kept in the repo's secrets; APKs first, Play later if friends want it.
- **Linux**: Flatpak (Flathub later) and AppImage. **Windows**: MSIX or a plain installer.
- **Secrets** are all new (Apple certificates and App Store Connect key, Android keystore); nothing
  from Food's Cloudflare setup is needed, so the new repo starts clean.
- Before committing: `cargo test`, `cargo clippy`, `flutter analyze`, `flutter test`.

## Open questions

- A domain of its own, or `frisk.thejordans.app`.
- Where the catalog lives under the new name (keep food.thejordans.app, or `frisk.thejordans.app`).
- Map tiles: which offline source, and how big a download per area.
- iOS distribution beyond the family: TestFlight only, or the App Store.

## Name

**Frisk** (decided 2026-12-21): Swedish for healthy and fresh, short, and it reads well in English.
Other candidates were Jordy, Jori, Jory, Jordi, Jord, Ork and Spänst. Bundle id
`com.brallex.frisk` (can't change after the first release; the display name can). Still to check
before a public release: apps with the same name on the App Store and Play.
