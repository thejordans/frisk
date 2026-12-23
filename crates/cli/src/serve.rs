//! A device that is always on: a computer at home that keeps one's devices, and the lists
//! shared with others, in step when no two phones are awake at the same time.

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::Result;
use frisk_core::app::App;
use frisk_core::app::peers::Kind;
use frisk_net::{Node, Reach, key_in};

pub fn run(dir: &Path, name: &str, invite: Option<bool>, accept: Option<&str>) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    let app = Arc::new(Mutex::new(Some(App::open(dir)?)));
    tokio::runtime::Runtime::new()?.block_on(async {
        let node = Node::start(app.clone(), key_in(dir)?, name, Reach::World, |_| {}).await?;
        println!("This device: {name}, {}", node.key());
        if let Some(code) = accept {
            node.pair(code).await?;
            println!("Paired.");
        }
        if let Some(own) = invite {
            let kind = if own { Kind::Own } else { Kind::Friend };
            println!(
                "Paste this in Frisk (Profil) within 15 minutes:\n\n{}\n",
                node.invite(kind).await?
            );
        }
        let mut last = (usize::MAX, usize::MAX);
        loop {
            {
                let mut a = app.lock().unwrap();
                if let Some(a) = a.as_mut() {
                    let now = (a.contacts(node.key())?.len(), node.reached().len());
                    if now != last {
                        println!("Knows {} devices, reaches {} now.", now.0, now.1);
                        last = now;
                    }
                    // a copy a day, as the app makes
                    let today = jiff::Zoned::now().date().to_string();
                    if let Err(e) = a.auto_copy(&dir.join("Kopior"), &today) {
                        eprintln!("no copy made: {e}");
                    }
                }
            }
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_secs(30)) => {}
                _ = stopped() => break,
            }
        }
        node.stop().await;
        Ok(())
    })
}

/// Ctrl-C, or systemd stopping it.
async fn stopped() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        if let Ok(mut term) = signal(SignalKind::terminate()) {
            tokio::select! {
                _ = tokio::signal::ctrl_c() => {}
                _ = term.recv() => {}
            }
            return;
        }
    }
    let _ = tokio::signal::ctrl_c().await;
}
