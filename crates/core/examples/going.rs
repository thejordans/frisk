//! `cargo run --example going -- <folder> rest|intervals|short`: a database with a workout or a
//! clock going on, for photographing what a locked phone shows (`.github/workflows`).

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use frisk_core::app::App;
use frisk_core::app::view::{BlockDraft, RowDraft, SetValues, WorkoutDraft};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let dir = PathBuf::from(args.next().ok_or("where?")?);
    let kind = args.next().unwrap_or_default();
    std::fs::create_dir_all(&dir)?;
    let mut app = App::open(&dir)?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis() as i64;
    if kind == "intervals" {
        app.start_timer("intervals", 20, 10, 0, now)?;
        return Ok(());
    }
    // so many that the locked phone must be told more
    if kind == "short" {
        app.start_timer("intervals", 10, 8, 0, now)?;
        return Ok(());
    }
    let row = |app: &App, exercise: &str, aim: &str| {
        let r = app.new_row(exercise, 3, "sets")?;
        app.check_row(
            &RowDraft {
                aim: aim.into(),
                weight: Some(10.0),
                ..r
            },
            "sets",
        )
    };
    let rows = vec![
        row(&app, "x/pull-up", "4-7")?,
        row(&app, "x/ring-row", "8-12")?,
    ];
    let id = app.save_workout(&WorkoutDraft {
        id: None,
        name: "Drag".into(),
        note: String::new(),
        groups: vec![],
        photos: vec![],
        parts: vec![BlockDraft {
            rows,
            ..frisk_core::app::training::new_part()
        }],
    })?;
    let before = now - 11 * 60_000;
    app.start_training(Some(&id), "2026-01-01", before)?;
    app.train_set(
        0,
        &SetValues {
            reps: Some(6.0),
            seconds: None,
            meters: None,
            weight: Some(10.0),
            warm: false,
        },
        before,
    )?;
    app.train_done(now - 1000)?;
    // a short rest, so that one sees what comes after it
    app.train_add_rest(-60, now)?;
    Ok(())
}
