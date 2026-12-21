//! `frisk`: the command-line tool. For now: import Food's nightly backup into a
//! Frisk database, and count what a database holds (README, "The frisk tool").

mod import_food;

use std::path::PathBuf;

use anyhow::Result;
use clap::{Parser, Subcommand};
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
        /// The Frisk database to write (made if missing). Photos go to blobs/ next to it.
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
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::ImportFood { from, to, person } => {
            let report = import_food::run(&from, &to, person)?;
            println!("{report}");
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
