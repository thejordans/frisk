Read `README.md` first, then `docs/PLAN.md` (goals, decisions, phases) and `docs/ARCHITECTURE.md`
(what has been built, a section per feature).

- All rules and logic go in the Rust core (`crates/core`); the bridge (`crates/bridge`) only converts
  types; the Flutter app only presents. If it needs a test, it belongs in Rust.
- After changing `crates/bridge/src/api`, run `flutter_rust_bridge_codegen generate` in `app/` and
  commit the generated files with it.
- The UI is Swedish and English, every string in both `app/lib/l10n/app_sv.arb` and `app_en.arb`; code,
  comments and docs in English.
- Anything that shows follows `docs/DESIGN.md`: what to use when, the signs, looks, words, and the steps for a new
  screen. Build from `app/lib/src/ui/`, and change the document when a rule changes. For screens Food has, Food's
  design is the spec (ARCHITECTURE, "Food's design").
- Before committing, run the checks listed in the README ("Developing").
- What is next stands in the issues: an epic (label `epic`) is something big, and its sub-issues are its steps, in order. Read
  the epic and the step before starting on one. A step is one pull request that is something to try by itself ("Closes #8" in
  its text). When a step turns out to be something else than what its issue says, change the issue. Write in an issue only what
  anyone may read: the repo is public.
- Work on a branch, never straight on `main`. Every push to it builds the app, and the newest that passed is at the
  `latest-build` release, so a change can be tried on a phone first. When the user is happy with it, open a pull request
  into `main`; merge it when they say so and its checks pass.
- If the app has changed, that pull request carries the next version and its description, and merging it puts it out: a step of
  an epic as an alpha (v0.2.0-alpha.1), all of them together as a beta, and then v0.2.0. The skill `release`
  (`.claude/skills/release/SKILL.md`) says how. Never tag by hand.
- Food (`thejordans/food`) is left alone while Frisk is built; port from it, don't change it.
- Keep the README, PLAN, ARCHITECTURE and DESIGN current when you add, move or retire something.
