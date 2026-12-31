//! The local database's tables, as migrations. Rules for every table that syncs
//! (docs/ARCHITECTURE.md, "Store and sync"):
//! - `id TEXT PRIMARY KEY` (a UUIDv7, or a key made from the row's own values for
//!   rows that are a pair or a name: "recipe/tag", a barcode, a day), so two
//!   devices adding the same pair make one row;
//! - `deleted INTEGER NOT NULL DEFAULT 0`: rows are never removed, only marked,
//!   so a deletion can't be undone by an older change arriving later;
//! - every other column nullable or with a default, no foreign keys and no
//!   UNIQUE beyond the id: changes arrive field by field in any order;
//! - JSON values (nutrition, facts, picks …) are stored as text;
//! - order within a list is a REAL `position`, so an item can go between two others.
//!
//! Food's legacy tables (weekly menu entries, the stage-2 shopping list), its
//! `person` table and everything about sharing by account are not here: Frisk has
//! no accounts. Personal tables hold the person using this install; `profile`
//! and `goal` are single rows with fixed ids.

/// Migrations in order; `PRAGMA user_version` says how many have run. Never
/// change one that has shipped: add a new one.
pub const MIGRATIONS: &[&str] = &[V1, V2, V3, V4, V5, V6, V7];

/// Goals for the body beside the weight.
const V7: &str = r#"
ALTER TABLE goal ADD COLUMN body_fat REAL; -- %
ALTER TABLE goal ADD COLUMN waist REAL;    -- cm
"#;

/// An exercise only says what it is; how it is counted belongs to where it is used. In `exercise`,
/// `count`, `sides` and `aim` stay as a first guess for what was made before, and `body` (also in
/// `session_set`) is not used: a weight is there or it isn't.
const V6: &str = r#"
ALTER TABLE workout_row ADD COLUMN count TEXT; -- reps | time | distance; null: as its exercise said
ALTER TABLE session ADD COLUMN unit TEXT;      -- training::far: what the distance was written in
"#;

/// Training: exercises, workouts, and what has been done.
const V5: &str = r#"
CREATE TABLE exercise (              -- id "x/…": one of Frisk's own (training::known), changed
  id         TEXT PRIMARY KEY,
  deleted    INTEGER NOT NULL DEFAULT 0, -- of Frisk's own: as it was again
  hidden     INTEGER NOT NULL DEFAULT 0, -- one of Frisk's own, taken away
  name       TEXT,
  how        TEXT,                   -- a step per line
  link       TEXT,
  count      TEXT,                   -- reps | time | distance
  body       INTEGER,                -- one's own body is the weight
  sides      INTEGER,                -- one side at a time
  aim        TEXT,                   -- training::aim: "8-12", "21+", "12/10/8"
  groups     TEXT,                   -- JSON: training::known::GROUPS, or words of one's own
  main       TEXT,                   -- JSON: training::known::MUSCLES
  also       TEXT,                   -- JSON
  variants   TEXT,                   -- JSON: ways to do it
  created_at TEXT
);

CREATE TABLE training_image (        -- photos of an exercise or a workout
  id       TEXT PRIMARY KEY,
  deleted  INTEGER NOT NULL DEFAULT 0,
  owner_id TEXT,
  position REAL,
  blob     TEXT,
  rotation INTEGER NOT NULL DEFAULT 0,
  crop     TEXT
);

CREATE TABLE workout (
  id         TEXT PRIMARY KEY,
  deleted    INTEGER NOT NULL DEFAULT 0,
  name       TEXT,
  note       TEXT,
  groups     TEXT,                   -- JSON, as an exercise's
  position   REAL,
  created_at TEXT
);

CREATE TABLE workout_part (
  id         TEXT PRIMARY KEY,
  deleted    INTEGER NOT NULL DEFAULT 0,
  workout_id TEXT,
  position   REAL,
  name       TEXT,
  mode       TEXT,                   -- training::Mode
  rounds     INTEGER,
  seconds    INTEGER,                -- how long (amrap), how often (every)
  rest       INTEGER,                -- between rounds
  flow       INTEGER                 -- the clocks go on by themselves
);

CREATE TABLE workout_row (
  id          TEXT PRIMARY KEY,
  deleted     INTEGER NOT NULL DEFAULT 0,
  workout_id  TEXT,
  part_id     TEXT,
  position    REAL,
  exercise_id TEXT,                  -- null: only words
  text        TEXT,
  sets        INTEGER,
  aim         TEXT,
  rest        INTEGER,               -- seconds; null: by the reps
  note        TEXT,
  variant     TEXT,
  sides       INTEGER,
  weight      REAL                   -- to begin with
);

CREATE TABLE session (               -- what has been done
  id         TEXT PRIMARY KEY,
  deleted    INTEGER NOT NULL DEFAULT 0,
  day        TEXT,
  started_at TEXT,                   -- UTC
  workout_id TEXT,
  activity   TEXT,                   -- training::burn::ACTIVITIES; null: a workout
  title      TEXT,
  seconds    REAL,
  meters     REAL,
  effort     TEXT,                   -- easy | ok | hard
  note       TEXT,
  kcal       REAL                    -- about, frozen when logged
);

CREATE TABLE session_set (           -- frozen: what the exercise was then
  id          TEXT PRIMARY KEY,
  deleted     INTEGER NOT NULL DEFAULT 0,
  session_id  TEXT,
  position    REAL,
  part        TEXT,
  grp         INTEGER,               -- sets that belong together
  nr          INTEGER,
  round       INTEGER,               -- 1: nr is a round
  row_id      TEXT,                  -- the workout's row
  exercise_id TEXT,                  -- null: only words
  title       TEXT,
  variant     TEXT,
  count       TEXT,
  body        INTEGER,
  sides       INTEGER,
  aim         TEXT,
  reps        REAL,
  seconds     REAL,
  meters      REAL,
  weight      REAL,
  warm        INTEGER
);

ALTER TABLE profile ADD COLUMN rests TEXT; -- JSON: seconds to rest, by training::aim::RANGES

CREATE INDEX training_image_owner ON training_image(owner_id);
CREATE INDEX workout_part_workout ON workout_part(workout_id);
CREATE INDEX workout_row_workout ON workout_row(workout_id);
CREATE INDEX workout_row_exercise ON workout_row(exercise_id);
CREATE INDEX session_day ON session(day);
CREATE INDEX session_workout ON session(workout_id);
CREATE INDEX session_set_session ON session_set(session_id);
CREATE INDEX session_set_exercise ON session_set(exercise_id);
"#;

/// What a tape measure says, and which measurements are followed.
const V4: &str = r#"
CREATE TABLE measure (               -- id: "<day>/<kind>"
  id      TEXT PRIMARY KEY,
  deleted INTEGER NOT NULL DEFAULT 0,
  day     TEXT,
  kind    TEXT,                      -- food::body::Measure
  value   REAL                       -- cm; % for fat
);

ALTER TABLE profile ADD COLUMN measures TEXT; -- JSON: the kinds followed

CREATE INDEX measure_kind ON measure(kind, day);
"#;

/// Collections and weekly menus shared with others.
const V3: &str = r#"
CREATE TABLE shared_collection (     -- id: "<collection id>/<friend id>"
  id            TEXT PRIMARY KEY,
  deleted       INTEGER NOT NULL DEFAULT 0,
  collection_id TEXT,
  friend_id     TEXT
);

-- a recipe of mine that someone else put there: they don't get it from me for that
ALTER TABLE collection_item ADD COLUMN theirs TEXT;

CREATE INDEX shared_collection_collection ON shared_collection(collection_id);
CREATE INDEX shared_collection_friend ON shared_collection(friend_id);
"#;

/// Devices that talk directly (`app::peers`), and lists shared with others.
const V2: &str = r#"
CREATE TABLE own_device (            -- id: the device's key
  id      TEXT PRIMARY KEY,
  deleted INTEGER NOT NULL DEFAULT 0,
  name    TEXT
);

CREATE TABLE friend (                -- someone else
  id      TEXT PRIMARY KEY,
  deleted INTEGER NOT NULL DEFAULT 0,
  name    TEXT,
  devices TEXT                       -- JSON: [{node, name}]
);

CREATE TABLE shared_list (           -- id: "<list id>/<friend id>"
  id        TEXT PRIMARY KEY,
  deleted   INTEGER NOT NULL DEFAULT 0,
  list_id   TEXT,
  friend_id TEXT
);

ALTER TABLE profile ADD COLUMN name TEXT; -- what friends see

CREATE INDEX shared_list_list ON shared_list(list_id);
CREATE INDEX shared_list_friend ON shared_list(friend_id);
"#;

const V1: &str = r#"
-- ---------------------------------------------------------------- sync bookkeeping (not synced)

CREATE TABLE meta (
  key   TEXT PRIMARY KEY,
  value TEXT NOT NULL
);

-- every change, made here or received: what syncs between devices
CREATE TABLE crdt_op (
  device TEXT NOT NULL,              -- the device that made the change
  seq    INTEGER NOT NULL,           -- that device's counter: 1, 2, 3 …
  hlc    TEXT NOT NULL,              -- hybrid logical clock, sorts as text
  tbl    TEXT NOT NULL,
  row    TEXT NOT NULL,
  col    TEXT NOT NULL,
  val    TEXT NOT NULL,              -- JSON
  PRIMARY KEY (device, seq)
) WITHOUT ROWID;

-- the change that won, per field
CREATE TABLE crdt_clock (
  tbl    TEXT NOT NULL,
  row    TEXT NOT NULL,
  col    TEXT NOT NULL,
  hlc    TEXT NOT NULL,
  device TEXT NOT NULL,
  PRIMARY KEY (tbl, row, col)
) WITHOUT ROWID;

-- devices this one knows of (itself, its other devices, family members' devices)
CREATE TABLE device (
  id      TEXT PRIMARY KEY,
  name    TEXT,
  is_self INTEGER NOT NULL DEFAULT 0
);

-- ---------------------------------------------------------------- the kitchen

CREATE TABLE recipe (
  id           TEXT PRIMARY KEY,
  deleted      INTEGER NOT NULL DEFAULT 0,
  slug         TEXT,                 -- for links and the catalog
  title        TEXT,
  description  TEXT,
  servings     REAL,                 -- base number for scaling: 3 of "3–4"
  servings_max REAL,
  yield_unit   TEXT,                 -- food::yields key or free text
  minutes      INTEGER,
  kind         TEXT,                 -- food | drink (follows the drink categories)
  nutrition    TEXT,                 -- JSON per serving, for cards (worked out, kept for speed)
  origin       TEXT,                 -- JSON: the pack it came from {pack, version, id}
  created_at   TEXT,
  updated_at   TEXT
);

CREATE TABLE recipe_tag (            -- id: "<recipe id>/<tag>"
  id        TEXT PRIMARY KEY,
  deleted   INTEGER NOT NULL DEFAULT 0,
  recipe_id TEXT,
  tag       TEXT
);

CREATE TABLE recipe_image (
  id        TEXT PRIMARY KEY,
  deleted   INTEGER NOT NULL DEFAULT 0,
  recipe_id TEXT,
  position  REAL,                    -- the lowest is the cover
  blob      TEXT,                    -- BLAKE3 hash of the photo file
  rotation  INTEGER NOT NULL DEFAULT 0,
  crop      TEXT                     -- "x,y,w,h" fractions of the turned photo
);

CREATE TABLE ingredient (            -- a recipe's ingredient lines
  id             TEXT PRIMARY KEY,
  deleted        INTEGER NOT NULL DEFAULT 0,
  recipe_id      TEXT,
  position       REAL,
  section        TEXT,
  quantity_min   REAL,
  quantity_max   REAL,
  unit           TEXT,
  name           TEXT,
  note           TEXT,
  original       TEXT,               -- the line as written
  shop_section   TEXT,
  grocery_id     TEXT,
  sub_recipe_id  TEXT,
  alternative_of TEXT                -- the id of the line this one can replace
);

CREATE TABLE step (
  id        TEXT PRIMARY KEY,
  deleted   INTEGER NOT NULL DEFAULT 0,
  recipe_id TEXT,
  position  REAL,
  section   TEXT,
  text      TEXT,                    -- may reference ingredients: {smör}, {smör|own words}
  numbered  INTEGER NOT NULL DEFAULT 1 -- 0 = a tip between steps
);

CREATE TABLE grocery (               -- the ingredient library
  id               TEXT PRIMARY KEY,
  deleted          INTEGER NOT NULL DEFAULT 0,
  name             TEXT,
  plural           TEXT,
  parent_id        TEXT,
  is_kind          INTEGER NOT NULL DEFAULT 0,
  food_group       TEXT,
  color            TEXT,
  category         TEXT,
  shop_section     TEXT,
  nutrition        TEXT,             -- JSON per 100 g
  nutrition_source TEXT,             -- lmv | label | zero
  nutrition_note   TEXT,
  nutrition_edited TEXT,             -- JSON: keys changed by hand
  lmv_id           INTEGER,
  lmv_name         TEXT,
  brand            TEXT,             -- set = a product
  off_code         TEXT,
  parts_weight     REAL,
  origin           TEXT,
  created_at       TEXT,
  updated_at       TEXT
);

CREATE TABLE grocery_unit (          -- id: "<grocery id>/<unit>"
  id         TEXT PRIMARY KEY,
  deleted    INTEGER NOT NULL DEFAULT 0,
  grocery_id TEXT,
  unit       TEXT,
  grams      REAL
);

CREATE TABLE grocery_barcode (       -- id: the barcode
  id         TEXT PRIMARY KEY,
  deleted    INTEGER NOT NULL DEFAULT 0,
  grocery_id TEXT
);

CREATE TABLE grocery_part (          -- a composed ingredient's parts
  id         TEXT PRIMARY KEY,
  deleted    INTEGER NOT NULL DEFAULT 0,
  grocery_id TEXT,
  position   REAL,
  part_id    TEXT,
  quantity   REAL,
  unit       TEXT
);

CREATE TABLE tool (
  id        TEXT PRIMARY KEY,
  deleted   INTEGER NOT NULL DEFAULT 0,
  name      TEXT,
  tool_type TEXT,
  note      TEXT
);

CREATE TABLE recipe_tool (           -- id: "<recipe id>/<tool id>"
  id        TEXT PRIMARY KEY,
  deleted   INTEGER NOT NULL DEFAULT 0,
  recipe_id TEXT,
  tool_id   TEXT,
  position  REAL,
  quantity  REAL
);

CREATE TABLE place (
  id      TEXT PRIMARY KEY,
  deleted INTEGER NOT NULL DEFAULT 0,
  name    TEXT,
  note    TEXT
);

CREATE TABLE dish (
  id               TEXT PRIMARY KEY,
  deleted          INTEGER NOT NULL DEFAULT 0,
  place_id         TEXT,
  name             TEXT,
  nutrition        TEXT,             -- JSON per portion
  source           TEXT,             -- menu | built | guess
  note             TEXT,
  restaurant_extra INTEGER NOT NULL DEFAULT 1,
  facts            TEXT              -- JSON, built dishes
);

CREATE TABLE dish_part (
  id            TEXT PRIMARY KEY,
  deleted       INTEGER NOT NULL DEFAULT 0,
  dish_id       TEXT,
  position      REAL,
  grocery_id    TEXT,
  sub_recipe_id TEXT,
  quantity      REAL,
  unit          TEXT,
  name          TEXT
);

-- ---------------------------------------------------------------- collections and lists (shareable)

CREATE TABLE collection (            -- bookmark groups; by_day = a weekly menu
  id      TEXT PRIMARY KEY,
  deleted INTEGER NOT NULL DEFAULT 0,
  name    TEXT,
  by_day  INTEGER NOT NULL DEFAULT 0,
  week    TEXT
);

CREATE TABLE collection_item (
  id            TEXT PRIMARY KEY,
  deleted       INTEGER NOT NULL DEFAULT 0,
  collection_id TEXT,
  recipe_id     TEXT,
  title         TEXT,                -- free text when not a recipe
  weekday       INTEGER,             -- 1 = Monday
  servings      REAL,
  position      REAL
);

CREATE TABLE list (                  -- shopping lists
  id      TEXT PRIMARY KEY,
  deleted INTEGER NOT NULL DEFAULT 0,
  name    TEXT
);

CREATE TABLE list_item (
  id         TEXT PRIMARY KEY,
  deleted    INTEGER NOT NULL DEFAULT 0,
  list_id    TEXT,
  name       TEXT,
  quantity   REAL,
  unit       TEXT,
  section    TEXT,
  checked    INTEGER NOT NULL DEFAULT 0,
  grocery_id TEXT,
  position   REAL
);

CREATE TABLE list_choice (           -- a line with alternatives, waiting for "Välj alternativ"
  id      TEXT PRIMARY KEY,
  deleted INTEGER NOT NULL DEFAULT 0,
  list_id TEXT,
  recipe  TEXT,
  options TEXT                       -- JSON
);

CREATE TABLE section_choice (        -- id: the item name's key; the store section picked by hand
  id      TEXT PRIMARY KEY,
  deleted INTEGER NOT NULL DEFAULT 0,
  section TEXT
);

-- ---------------------------------------------------------------- personal

CREATE TABLE favourite (             -- id: the recipe id
  id      TEXT PRIMARY KEY,
  deleted INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE rating (                -- id: the recipe id
  id      TEXT PRIMARY KEY,
  deleted INTEGER NOT NULL DEFAULT 0,
  stars   INTEGER
);

CREATE TABLE kind_pref (             -- id: the grocery id; my usual kind of it
  id      TEXT PRIMARY KEY,
  deleted INTEGER NOT NULL DEFAULT 0,
  kind_id TEXT
);

CREATE TABLE log_entry (
  id         TEXT PRIMARY KEY,
  deleted    INTEGER NOT NULL DEFAULT 0,
  day        TEXT,
  meal       TEXT,
  position   REAL,
  recipe_id  TEXT,
  grocery_id TEXT,
  dish_id    TEXT,
  amount     REAL,
  unit       TEXT,
  title      TEXT,
  picks      TEXT,                   -- JSON
  nutrition  TEXT,                   -- JSON for the whole entry, frozen when logged
  complete   INTEGER NOT NULL DEFAULT 1,
  note       TEXT,
  facts      TEXT,                   -- JSON, frozen when logged
  tag        TEXT,                   -- quick entries: home | out | sweet
  created_at TEXT
);

CREATE TABLE weight (                -- id: the day
  id      TEXT PRIMARY KEY,
  deleted INTEGER NOT NULL DEFAULT 0,
  kg      REAL
);

CREATE TABLE goal (                  -- one row, id 'goal'
  id      TEXT PRIMARY KEY,
  deleted INTEGER NOT NULL DEFAULT 0,
  kcal    REAL,
  protein REAL,
  fat     REAL,
  carbs   REAL,
  weight  REAL                       -- goal weight, kg
);

CREATE TABLE profile (               -- one row, id 'profile'
  id             TEXT PRIMARY KEY,
  deleted        INTEGER NOT NULL DEFAULT 0,
  sex            TEXT,
  height         REAL,
  birth_date     TEXT,
  activity       TEXT,
  pace           REAL,
  protein_per_kg REAL,
  fat_pct        REAL,
  auto           INTEGER,
  adaptive       INTEGER,
  tracking       TEXT,
  show_kcal      INTEGER,
  targets        TEXT                -- JSON
);

CREATE INDEX recipe_slug ON recipe(slug);
CREATE INDEX recipe_tag_recipe ON recipe_tag(recipe_id);
CREATE INDEX recipe_image_recipe ON recipe_image(recipe_id);
CREATE INDEX ingredient_recipe ON ingredient(recipe_id);
CREATE INDEX ingredient_grocery ON ingredient(grocery_id);
CREATE INDEX ingredient_sub ON ingredient(sub_recipe_id);
CREATE INDEX step_recipe ON step(recipe_id);
CREATE INDEX grocery_parent ON grocery(parent_id);
CREATE INDEX grocery_name ON grocery(name COLLATE NOCASE);
CREATE INDEX grocery_unit_grocery ON grocery_unit(grocery_id);
CREATE INDEX grocery_barcode_grocery ON grocery_barcode(grocery_id);
CREATE INDEX grocery_part_grocery ON grocery_part(grocery_id);
CREATE INDEX recipe_tool_recipe ON recipe_tool(recipe_id);
CREATE INDEX dish_place ON dish(place_id);
CREATE INDEX dish_part_dish ON dish_part(dish_id);
CREATE INDEX collection_item_collection ON collection_item(collection_id);
CREATE INDEX list_item_list ON list_item(list_id);
CREATE INDEX list_choice_list ON list_choice(list_id);
CREATE INDEX log_entry_day ON log_entry(day);
"#;
