//! Everything in one file: a zip with the database and the photos (`.frisk`;
//! one shared recipe is the same kind of file with other contents: `share`).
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
use super::copies::Taken;
use super::view::{DataCounts, MergeReport};
use crate::store::{Error, Result, Store, new_id};

pub(super) const DB: &str = "frisk.db";
pub(super) const PHOTOS: &str = "blobs/";

pub(super) fn zip_error(e: zip::result::ZipError) -> Error {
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
        self.write_file(to.as_ref(), true)
    }

    /// The same without photos.
    pub(super) fn write_database(&self, to: &Path) -> Result<()> {
        self.write_file(to, false)
    }

    fn write_file(&self, to: &Path, photos: bool) -> Result<()> {
        // a consistent copy, whatever is being written meanwhile
        let copy = self.blobs.with_file_name(format!("backup-{}.db", new_id()));
        let copied = self
            .store
            .conn()
            .execute("VACUUM INTO ?1", [copy.to_string_lossy()]);
        let written = copied
            .map_err(Error::from)
            .and_then(|_| self.zip(&copy, to, photos));
        let _ = std::fs::remove_file(&copy);
        written
    }

    fn zip(&self, db: &Path, to: &Path, photos: bool) -> Result<()> {
        let mut z = ZipWriter::new(File::create(to)?);
        let deflated = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Deflated)
            .large_file(true);
        z.start_file(DB, deflated).map_err(zip_error)?;
        std::io::copy(&mut File::open(db)?, &mut z)?;
        let used = if photos {
            self.used_photos()?
        } else {
            HashSet::new()
        };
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

    pub(super) fn used_photos(&self) -> Result<HashSet<String>> {
        let mut st = self.store.conn().prepare(
            "SELECT DISTINCT blob FROM recipe_image WHERE deleted = 0 AND blob IS NOT NULL",
        )?;
        let v = st
            .query_map([], |r| r.get(0))?
            .collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    /// The database in a file, opened as a store, so one from an older version is
    /// brought up to date first.
    pub(super) fn open_database(&self, file: &Path) -> Result<Taken> {
        let mut z = ZipArchive::new(File::open(file)?).map_err(zip_error)?;
        let path = self.blobs.with_file_name(format!("merge-{}.db", new_id()));
        std::io::copy(
            &mut z.by_name(DB).map_err(zip_error)?,
            &mut File::create(&path)?,
        )?;
        let opened = Store::open(&path);
        if opened.is_err() {
            let _ = std::fs::remove_file(&path);
        }
        Ok(Taken {
            store: opened?,
            path,
        })
    }

    /// Merges a file made by `write_backup` into what is here.
    pub fn merge_backup(&mut self, from: impl AsRef<Path>) -> Result<MergeReport> {
        let ops = self
            .open_database(from.as_ref())?
            .store
            .ops_since(&self.store.version()?)?;
        let changes = self.store.apply(&ops)?;
        let mut z = ZipArchive::new(File::open(from.as_ref())?).map_err(zip_error)?;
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
        // a copy made by itself has its photos beside it
        let photos = photos + self.photos_beside(from.as_ref())?;
        Ok(MergeReport {
            changes: changes as i64,
            photos,
        })
    }
}
