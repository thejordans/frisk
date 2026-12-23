//! `frisk`: the command-line tool. For now: import Food's nightly backup into a
//! Frisk database, and count what a database holds (README, "The frisk tool").

mod import_food;
mod lmv_data;
mod serve;

use std::path::PathBuf;

use anyhow::Result;
use clap::{Parser, Subcommand};
use frisk_core::app::App;
use frisk_core::store::Store;

#[derive(Parser)]
#[command(name = "frisk", version, about = "Frisk's command-line tool")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Import Food's backup (a checkout of thejordans/food-data) into a Frisk database.
    ImportFood {
        /// The food-data folder: kitchen.db and images/.
        #[arg(long)]
        from: PathBuf,
        /// What to write: `something.frisk` for one file to open in the app (Profil →
        /// Hämta in), else a database (made if missing) with photos in blobs/ next to it.
        #[arg(long)]
        to: PathBuf,
        /// Whose log, weight, goals, ratings and collections to bring (Food's person id).
        /// Without it only the shared kitchen comes along.
        #[arg(long)]
        person: Option<i64>,
    },
    /// Count the rows of each table in a Frisk database.
    Stats { db: PathBuf },
    /// Count every recipe's nutrition again and compare it with the kcal stored
    /// with it (for an import from Food: what Food counted).
    Verify { db: PathBuf },
    /// Be a device that is always on, for the others to sync with. Runs until stopped.
    Serve {
        /// Where its data is (made if missing).
        #[arg(long)]
        dir: PathBuf,
        /// What the other devices call it.
        #[arg(long, default_value = "Server")]
        name: String,
        /// Show an invitation to pair one of your own devices with it.
        #[arg(long)]
        invite: bool,
        /// Or accept an invitation shown by one.
        #[arg(long)]
        accept: Option<String>,
    },
    /// Make crates/core/data/lmv.tsv from the answers of Livsmedelsverket's API.
    LmvData {
        /// foods.json and one <nummer>.json per food.
        #[arg(long)]
        from: PathBuf,
        #[arg(long)]
        to: PathBuf,
        /// When they were fetched, "2026-12-23".
        #[arg(long)]
        day: String,
    },
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::ImportFood { from, to, person } => {
            if to.extension().is_some_and(|e| e == "frisk") {
                let dir = to.with_extension("frisk-import");
                anyhow::ensure!(!dir.exists(), "{} is in the way", dir.display());
                let done =
                    import_food::run(&from, &dir.join("frisk.db"), person).and_then(|report| {
                        App::open(&dir)?.write_backup(&to)?;
                        Ok(report)
                    });
                // only what was made just now
                std::fs::remove_dir_all(&dir).ok();
                println!("{}\nEverything in one file: {}", done?, to.display());
            } else {
                println!("{}", import_food::run(&from, &to, person)?);
            }
        }
        Command::Stats { db } => {
            let store = Store::open(&db)?;
            let tables: Vec<String> = store
                .conn()
                .prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT IN ('meta', 'crdt_op', 'crdt_clock', 'device') ORDER BY name")?
                .query_map([], |r| r.get(0))?
                .collect::<Result<_, _>>()?;
            for t in tables {
                let n: i64 = store.conn().query_row(
                    &format!("SELECT count(*) FROM \"{t}\" WHERE deleted = 0"),
                    [],
                    |r| r.get(0),
                )?;
                println!("{t:20} {n}");
            }
            let ops: i64 = store
                .conn()
                .query_row("SELECT count(*) FROM crdt_op", [], |r| r.get(0))?;
            println!("{:20} {ops}", "(changes)");
        }
        Command::Serve {
            dir,
            name,
            invite,
            accept,
        } => serve::run(&dir, &name, invite.then_some(true), accept.as_deref())?,
        Command::LmvData { from, to, day } => {
            std::fs::write(&to, lmv_data::run(&from, &day)?)?;
        }
        Command::Verify { db } => {
            let store = Store::open(&db)?;
            let data = frisk_core::store::kitchen::ndata(&store)?;
            let mut st = store.conn().prepare(
                "SELECT id, title, nutrition FROM recipe WHERE deleted = 0 ORDER BY title",
            )?;
            let rows: Vec<(String, String, Option<String>)> = st
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                .collect::<Result<_, _>>()?;
            let (mut same, mut differ, mut none) = (0, 0, 0);
            for (id, title, stored) in rows {
                let counted = frisk_core::food::recipe_nutrition::recipe_nutrition(
                    &data,
                    &id,
                    &Default::default(),
                );
                let now = frisk_core::food::recipe_nutrition::summary(&counted).map(|s| s.kcal);
                let before = stored
                    .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
                    .and_then(|v| v["kcal"].as_f64());
                match (before, now) {
                    (None, None) => none += 1,
                    (Some(b), Some(n)) if (b - n).abs() <= 1.0 => same += 1,
                    (b, n) => {
                        differ += 1;
                        println!("{title}: stored {b:?} kcal, counted {n:?}");
                    }
                }
            }
            println!("{same} recipes count the same, {differ} differ, {none} have no values");
        }
    }
    Ok(())
}
