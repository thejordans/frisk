//! Keeping one's own devices in step through a folder that something else syncs: a
//! cloud service's, Nextcloud's, Syncthing's. No server and no account of ours.
//!
//! The folder holds every device's changes (`store::Op`), numbered 1, 2, 3 … by the
//! device that made them, in files that are never changed once written:
//!
//! ```text
//! frisk-sync.json                        this is such a folder
//! changes/<device>/<from>-<to>.zip       changes from..=to of that device
//! photos/<hash>.jpg                      each photo once
//! devices/<device>.json                  its name, and when it was last here
//! ```
//!
//! So nothing can collide, a file that comes twice does no harm, and one that hasn't
//! come yet is waited for: a device's changes are only taken in without gaps.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use super::backup::zip_error;
use super::view::{SyncDevice, SyncFolder, SyncReport, SyncView};
use super::{App, now};
use crate::store::{Error, Op, Result, schema::MIGRATIONS};

const MARK: &str = "frisk-sync.json";
/// Made in the folder that was picked, unless that is one already.
const NAME: &str = "Frisk-synk";
const VERSION: u32 = 1;
/// Changes in one file at most.
const CHUNK: i64 = 20_000;
/// More small files than this of a device's own are put together.
const MANY: usize = 40;
const SMALL: u64 = 200_000;

#[derive(Serialize, Deserialize)]
struct Mark {
    format: String,
    version: u32,
}

/// The first line of a file of changes; then one change a line.
#[derive(Serialize, Deserialize)]
struct Head {
    format: String,
    version: u32,
    /// The sender's database version: with a later one it may know columns we don't.
    schema: usize,
    device: String,
    from: i64,
    to: i64,
}

type Line = (i64, String, String, String, String, Value);

#[derive(Serialize, Deserialize)]
struct Seen {
    name: String,
    at: String,
}

struct Chunk {
    from: i64,
    to: i64,
    path: PathBuf,
}

fn bad(what: &str) -> Error {
    Error::Bad(what.into())
}

fn is_id(s: &str) -> bool {
    (8..=64).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

/// Whole or not at all, for whoever reads or uploads meanwhile.
fn put(to: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(dir) = to.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let part = to.with_extension("tmp");
    std::fs::write(&part, bytes)?;
    Ok(std::fs::rename(part, to)?)
}

/// The files of a device's changes, in order; names we didn't write ("conflicted copy")
/// are not ours to read.
fn chunks(dir: &Path) -> Vec<Chunk> {
    let mut v: Vec<Chunk> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(|f| {
            let path = f.ok()?.path();
            let name = path.file_name()?.to_str()?.strip_suffix(".zip")?;
            let (from, to) = name.split_once('-')?;
            let n = |s: &str| {
                (s.len() == 10 && s.bytes().all(|b| b.is_ascii_digit()))
                    .then(|| s.parse::<i64>().ok())
                    .flatten()
            };
            let (from, to) = (n(from)?, n(to)?);
            (from >= 1 && to >= from).then_some(Chunk { from, to, path })
        })
        .collect();
    v.sort_by_key(|c| (c.from, -c.to));
    v
}

/// How far a device's changes go without a gap.
fn reach(files: &[Chunk]) -> i64 {
    files.iter().fold(0, |have, c| {
        if c.from <= have + 1 {
            have.max(c.to)
        } else {
            have
        }
    })
}

fn pack(device: &str, ops: &[Op]) -> Result<Vec<u8>> {
    let (Some(first), Some(last)) = (ops.first(), ops.last()) else {
        return Err(bad("no changes"));
    };
    let json = |v: serde_json::Result<String>| v.map_err(|e| Error::Bad(e.to_string()));
    let mut text = json(serde_json::to_string(&Head {
        format: "frisk-changes".into(),
        version: VERSION,
        schema: MIGRATIONS.len(),
        device: device.into(),
        from: first.seq,
        to: last.seq,
    }))?;
    for o in ops {
        text.push('\n');
        text += &json(serde_json::to_string(&(
            o.seq, &o.hlc, &o.tbl, &o.row, &o.col, &o.val,
        )))?;
    }
    // the same changes give the same bytes, whoever writes them
    let how = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut z = ZipWriter::new(std::io::Cursor::new(vec![]));
    z.start_file("changes", how).map_err(zip_error)?;
    z.write_all(text.as_bytes())?;
    Ok(z.finish().map_err(zip_error)?.into_inner())
}

enum Opened {
    Ops(Vec<Op>),
    /// From a newer Frisk.
    Newer,
    /// Not all here yet, or not what its name says.
    Broken,
}

fn unpack(device: &str, c: &Chunk) -> Opened {
    let read = || -> Option<Opened> {
        let mut z = ZipArchive::new(std::io::Cursor::new(std::fs::read(&c.path).ok()?)).ok()?;
        let mut text = String::new();
        z.by_name("changes")
            .ok()?
            .take(500_000_000)
            .read_to_string(&mut text)
            .ok()?;
        let mut lines = text.lines();
        let head: Head = serde_json::from_str(lines.next()?).ok()?;
        if head.version > VERSION || head.schema > MIGRATIONS.len() {
            return Some(Opened::Newer);
        }
        if (head.device.as_str(), head.from, head.to) != (device, c.from, c.to) {
            return None;
        }
        let mut ops = vec![];
        for (l, want) in lines.zip(c.from..) {
            let (seq, hlc, tbl, row, col, val): Line = serde_json::from_str(l).ok()?;
            if seq != want {
                return None;
            }
            ops.push(Op {
                device: device.into(),
                seq,
                hlc,
                tbl,
                row,
                col,
                val,
            });
        }
        (ops.len() as i64 == c.to - c.from + 1).then_some(Opened::Ops(ops))
    };
    read().unwrap_or(Opened::Broken)
}

impl App {
    /// The folder this device syncs through, if one was chosen. On Apple's systems it
    /// comes with a bookmark: the leave to open it again.
    pub fn sync_folder(&self) -> Result<Option<SyncFolder>> {
        Ok(match self.store.note("sync_folder")? {
            Some(path) => Some(SyncFolder {
                path,
                bookmark: self.store.note("sync_bookmark")?,
            }),
            None => None,
        })
    }

    /// Starts syncing through `picked`: a folder in it is made for that, or the one that
    /// is there from another device is joined.
    pub fn start_sync(&mut self, picked: &Path, bookmark: Option<&str>) -> Result<()> {
        if !picked.is_dir() {
            return Err(bad("sync_folder"));
        }
        let root = root_of(picked);
        if !root.join(MARK).exists() {
            let mark = Mark {
                format: "frisk-sync".into(),
                version: VERSION,
            };
            put(
                &root.join(MARK),
                serde_json::to_string(&mark).unwrap_or_default().as_bytes(),
            )?;
        }
        self.store
            .set_note("sync_folder", Some(&picked.to_string_lossy()))?;
        self.store.set_note("sync_bookmark", bookmark)?;
        self.store.set_note("sync_at", None)
    }

    /// Stops syncing. What is here stays, and so does the folder.
    pub fn stop_sync(&mut self) -> Result<()> {
        for n in ["sync_folder", "sync_bookmark", "sync_at"] {
            self.store.set_note(n, None)?;
        }
        Ok(())
    }

    /// Takes in what other devices have done and hands over what this one has. `dir`: the
    /// folder that was picked, where it is now; `name`: what to call this device.
    pub fn sync(&mut self, dir: &Path, name: &str) -> Result<SyncReport> {
        let root = root_of(dir);
        // not there, or empty: a drive that isn't mounted, a service that hasn't started.
        // Never made anew here: everything would be written into the wrong place.
        let mark: Mark = std::fs::read(root.join(MARK))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .ok_or_else(|| bad("sync_folder"))?;
        if mark.version > VERSION {
            return Err(bad("newer"));
        }
        let changes = root.join("changes");
        std::fs::create_dir_all(&changes)?;
        self.know_oneself(&changes)?;

        let mut report = SyncReport {
            changes: 0,
            photos: 0,
            waiting: false,
            newer: false,
        };
        // ---- what others have done
        let mut ops: Vec<Op> = vec![];
        let mut there: BTreeMap<String, i64> = BTreeMap::new();
        let have = self.store.version()?;
        for d in std::fs::read_dir(&changes)? {
            let d = d?.path();
            let Some(device) = d.file_name().and_then(|n| n.to_str()).filter(|n| is_id(n)) else {
                continue;
            };
            let files = chunks(&d);
            there.insert(device.into(), reach(&files));
            let mut mine = have.get(device).copied().unwrap_or(0);
            for c in &files {
                if c.to <= mine {
                    continue;
                }
                if c.from > mine + 1 {
                    report.waiting = true;
                    break;
                }
                match unpack(device, c) {
                    Opened::Ops(v) => {
                        ops.extend(v.into_iter().filter(|o| o.seq > mine));
                        mine = c.to;
                    }
                    Opened::Newer => {
                        report.newer = true;
                        break;
                    }
                    // another file may hold the same changes
                    Opened::Broken => report.waiting = true,
                }
            }
        }
        if !ops.is_empty() {
            report.changes = self.store.apply(&ops)? as i64;
            self.kitchen_changed();
        }

        // ---- what isn't there yet, mine or anyone's
        for (device, last) in self.store.version()? {
            let mut from = there.get(&device).copied().unwrap_or(0) + 1;
            while from <= last {
                let to = last.min(from + CHUNK - 1);
                let ops = self.store.ops_of(&device, from, to)?;
                // one that lacks some (it can't, but must not claim to have them) waits
                if ops.len() as i64 != to - from + 1 {
                    break;
                }
                put(
                    &changes
                        .join(&device)
                        .join(format!("{from:010}-{to:010}.zip")),
                    &pack(&device, &ops)?,
                )?;
                from = to + 1;
            }
        }
        self.tidy(&changes)?;
        report.photos = self.sync_photos(&root.join("photos"), &mut report.waiting)?;
        self.say_hello(&root.join("devices"), name, report.changes > 0)?;
        self.store.set_note("sync_at", Some(&now()))?;
        Ok(report)
    }

    /// A phone restored from an old backup, or a copied database, may number its changes
    /// like ones made before. Those that differ from what is in the folder become a new
    /// device's; the rest is the same device, further back.
    fn know_oneself(&mut self, changes: &Path) -> Result<()> {
        let me = self.store.device().to_string();
        let mine = self.store.version()?.get(&me).copied().unwrap_or(0);
        let mut parted: Option<i64> = None;
        for c in chunks(&changes.join(&me)).iter().rev() {
            if c.from > mine {
                continue;
            }
            let Opened::Ops(theirs) = unpack(&me, c) else {
                continue;
            };
            let ours = self.store.ops_of(&me, c.from, c.to.min(mine))?;
            let differs = ours.iter().zip(&theirs).find(|(a, b)| a != b);
            match differs {
                Some((o, _)) => parted = Some(o.seq),
                None => break,
            }
        }
        match parted {
            Some(seq) => self.store.become_new_device(seq),
            None => Ok(()),
        }
    }

    /// This device's many small files as one. The new file is there before the old go,
    /// and holds the same, so nobody misses anything.
    fn tidy(&self, changes: &Path) -> Result<()> {
        let me = self.store.device();
        let files = chunks(&changes.join(me));
        let small = files
            .iter()
            .rev()
            .take_while(|c| std::fs::metadata(&c.path).is_ok_and(|m| m.len() < SMALL))
            .count();
        let last = &files[files.len() - small..];
        if small <= MANY {
            return Ok(());
        }
        let (from, to) = (last[0].from, reach(&files));
        let ops = self.store.ops_of(me, from, to)?;
        if ops.len() as i64 != to - from + 1 || ops.len() as i64 > CHUNK {
            return Ok(());
        }
        let whole = changes.join(me).join(format!("{from:010}-{to:010}.zip"));
        put(&whole, &pack(me, &ops)?)?;
        for c in last.iter().filter(|c| c.path != whole) {
            let _ = std::fs::remove_file(&c.path);
        }
        Ok(())
    }

    fn sync_photos(&self, dir: &Path, waiting: &mut bool) -> Result<i64> {
        std::fs::create_dir_all(dir)?;
        let mut got = 0;
        for b in self.used_photos()? {
            if !super::photos::is_hash(&b) {
                continue;
            }
            let (here, there) = (self.blobs.join(&b), dir.join(format!("{b}.jpg")));
            match (here.exists(), there.exists()) {
                (true, false) => put(&there, &std::fs::read(&here)?)?,
                (false, true) => {
                    // a photo's name is its hash: half a file is not it
                    let bytes = std::fs::read(&there).unwrap_or_default();
                    if blake3::hash(&bytes).to_hex().as_str() == b {
                        std::fs::write(&here, bytes)?;
                        got += 1;
                    } else {
                        *waiting = true;
                    }
                }
                (false, false) => *waiting = true,
                (true, true) => {}
            }
        }
        Ok(got)
    }

    /// Tells the others this device is here: when something came, else a few times a day.
    fn say_hello(&self, dir: &Path, name: &str, now_too: bool) -> Result<()> {
        let file = dir.join(format!("{}.json", self.store.device()));
        let at = now();
        let old: Option<Seen> = std::fs::read(&file)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok());
        // "2026-12-23 14": the hour
        if !now_too && old.is_some_and(|o| o.name == name && o.at[..13.min(o.at.len())] == at[..13])
        {
            return Ok(());
        }
        let seen = Seen {
            name: name.chars().take(60).collect(),
            at,
        };
        put(
            &file,
            serde_json::to_string(&seen).unwrap_or_default().as_bytes(),
        )
    }

    /// How syncing is going, for the profile. `dir`: as for `sync`.
    pub fn sync_view(&self, dir: &Path) -> Result<SyncView> {
        let me = self.store.device();
        let mut devices: Vec<SyncDevice> = std::fs::read_dir(root_of(dir).join("devices"))
            .into_iter()
            .flatten()
            .filter_map(|f| {
                let path = f.ok()?.path();
                let id = path
                    .file_name()?
                    .to_str()?
                    .strip_suffix(".json")?
                    .to_string();
                let s: Seen = serde_json::from_slice(&std::fs::read(&path).ok()?).ok()?;
                is_id(&id).then_some(SyncDevice {
                    name: s.name,
                    at: s.at,
                    here: id == me,
                })
            })
            .collect();
        devices.sort_by(|a, b| b.here.cmp(&a.here).then(b.at.cmp(&a.at)));
        Ok(SyncView {
            folder: root_of(dir).to_string_lossy().into_owned(),
            at: self.store.note("sync_at")?,
            devices,
        })
    }
}

fn root_of(picked: &Path) -> PathBuf {
    if picked.join(MARK).exists() {
        picked.into()
    } else {
        picked.join(NAME)
    }
}
