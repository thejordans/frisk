//! Everything in one file: a zip with the database and the photos (`.frisk`).
//! Opening one merges it, change by change, like a sync: what is newer here stays,
//! and this device keeps its own identity. A copied database file would not: two
//! devices with the same id would number their changes alike, and lose some.

use std::collections::HashSet;
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use super::App;
use super::view::{DataCounts, MergeReport};
use crate::store::{Error, Result, Store, new_id};

const DB: &str = "frisk.db";
const PHOTOS: &str = "blobs/";

fn zip_error(e: zip::result::ZipError) -> Error {
    Error::Bad(format!("not a Frisk file: {e}"))
}

impl App {
    pub fn counts(&self) -> Result<DataCounts> {
        let n = |t: &str| -> Result<i64> {
            Ok(self
                .one(&format!("SELECT count(*) FROM {t} WHERE deleted = 0"), [])?
                .unwrap_or(0))
        };
        Ok(DataCounts {
            recipes: n("recipe")?,
            groceries: n("grocery")?,
            log_entries: n("log_entry")?,
            photos: n("recipe_image")?,
        })
    }

    /// Writes everything to `to` (replaced if it is there).
    pub fn write_backup(&self, to: impl AsRef<Path>) -> Result<()> {
        // a consistent copy, whatever is being written meanwhile
        let copy = self.blobs.with_file_name(format!("backup-{}.db", new_id()));
        let copied = self
            .store
            .conn()
            .execute("VACUUM INTO ?1", [copy.to_string_lossy()]);
        let written = copied
            .map_err(Error::from)
            .and_then(|_| self.zip(&copy, to.as_ref()));
        let _ = std::fs::remove_file(&copy);
        written
    }

    fn zip(&self, db: &Path, to: &Path) -> Result<()> {
        let mut z = ZipWriter::new(File::create(to)?);
        let deflated = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Deflated)
            .large_file(true);
        z.start_file(DB, deflated).map_err(zip_error)?;
        std::io::copy(&mut File::open(db)?, &mut z)?;
        let mut st = self.store.conn().prepare(
            "SELECT DISTINCT blob FROM recipe_image WHERE deleted = 0 AND blob IS NOT NULL",
        )?;
        let used: HashSet<String> = st
            .query_map([], |r| r.get(0))?
            .collect::<std::result::Result<_, _>>()?;
        for b in used {
            if let Some(path) = self.photo(Some(b.clone())) {
                z.start_file(
                    format!("{PHOTOS}{b}"),
                    SimpleFileOptions::default().compression_method(CompressionMethod::Stored),
                )
                .map_err(zip_error)?;
                z.write_all(&std::fs::read(path)?)?;
            }
        }
        z.finish().map_err(zip_error)?;
        Ok(())
    }

    /// Merges a file made by `write_backup` into what is here.
    pub fn merge_backup(&mut self, from: impl AsRef<Path>) -> Result<MergeReport> {
        let mut z = ZipArchive::new(File::open(from)?).map_err(zip_error)?;
        let copy = self.blobs.with_file_name(format!("merge-{}.db", new_id()));
        let changes = (|| {
            std::io::copy(
                &mut z.by_name(DB).map_err(zip_error)?,
                &mut File::create(&copy)?,
            )?;
            // opened as a store, so a file from an older version is brought up to date first
            let other = Store::open(&copy)?;
            let ops = other.ops_since(&self.store.version()?)?;
            self.store.apply(&ops)
        })();
        for ext in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{ext}", copy.display()));
        }
        let changes = changes?;
        self.kitchen_changed();
        let mut photos = 0;
        for i in 0..z.len() {
            let mut f = z.by_index(i).map_err(zip_error)?;
            let Some(hash) = f.name().strip_prefix(PHOTOS).map(str::to_string) else {
                continue;
            };
            // a photo's name is its hash: anything else is not a photo of ours
            if hash.len() != 64
                || !hash.bytes().all(|b| b.is_ascii_hexdigit())
                || self.blobs.join(&hash).exists()
            {
                continue;
            }
            let mut bytes = vec![];
            f.read_to_end(&mut bytes)?;
            if blake3::hash(&bytes).to_hex().as_str() == hash {
                std::fs::write(self.blobs.join(&hash), bytes)?;
                photos += 1;
            }
        }
        Ok(MergeReport {
            changes: changes as i64,
            photos,
        })
    }
}
