//! Frisk's core. Everything with rules in it lives here, not in the Flutter app
//! (docs/PLAN.md, "Architecture"). For now it only proves that the core and its
//! bundled SQLite build and run on every platform (phase 0).

/// The core's version, from Cargo.toml.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// What the core reports about itself: shown on the app's first screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct About {
    pub core_version: String,
    pub sqlite_version: String,
}

/// Opens an in-memory SQLite database and asks it for its version, so the
/// answer proves that the bundled SQLite was compiled in and works.
pub fn about() -> Result<About, rusqlite::Error> {
    let db = rusqlite::Connection::open_in_memory()?;
    let sqlite_version: String = db.query_row("select sqlite_version()", [], |row| row.get(0))?;
    Ok(About {
        core_version: VERSION.to_owned(),
        sqlite_version,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn about_reports_versions() {
        let about = about().unwrap();
        assert_eq!(about.core_version, VERSION);
        assert!(
            about.sqlite_version.starts_with("3."),
            "{}",
            about.sqlite_version
        );
    }
}
