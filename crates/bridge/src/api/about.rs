/// What the core reports about itself (versions), for the first screen.
pub struct About {
    pub core_version: String,
    pub sqlite_version: String,
}

/// Asks the core about itself. Fails only if SQLite can't open a database.
pub fn about() -> anyhow::Result<About> {
    let about = frisk_core::about()?;
    Ok(About {
        core_version: about.core_version,
        sqlite_version: about.sqlite_version,
    })
}

#[flutter_rust_bridge::frb(init)]
pub fn init_app() {
    flutter_rust_bridge::setup_default_user_utils();
}
