//! A recipe's photos, and an exercise's and a workout's. The app decodes whatever was picked (upright, at most
//! `MAX_PX`); here it becomes a JPEG named by its hash. Nothing but the pixels is
//! kept: where and when it was taken is not. The file never changes afterwards: a turn
//! and a crop are kept beside it, so the original can always be had back.
//!
//! A photo picked in the editor waits in `drafts/` until the recipe is saved, so
//! one that never is leaves nothing behind.

use std::path::PathBuf;

use jpeg_encoder::{ColorType, Encoder};
use serde_json::{Value, json};

use super::App;
use super::view::{CropBox, DraftPhoto, PhotoView};
use crate::store::{Error, Fields, Result, new_id};

/// The longest side a photo is kept at, and its JPEG quality: as in Food.
pub const MAX_PX: u32 = 2048;
const QUALITY: u8 = 85;
/// A crop within this of the edges is no crop.
const WHOLE: f64 = 0.001;

/// "x,y,w,h", as stored; nonsense is no crop.
pub(super) fn read_crop(text: Option<&str>) -> Option<CropBox> {
    let v: Vec<f64> = text?
        .split(',')
        .filter_map(|n| n.trim().parse().ok())
        .collect();
    let [x, y, w, h] = v[..] else { return None };
    tidy(&CropBox { x, y, w, h })
}

/// A crop inside the photo; `None` when it is all of it, or none of it.
fn tidy(c: &CropBox) -> Option<CropBox> {
    if ![c.x, c.y, c.w, c.h].iter().all(|n| n.is_finite()) {
        return None;
    }
    let (x, y) = (c.x.clamp(0.0, 1.0), c.y.clamp(0.0, 1.0));
    let (w, h) = (c.w.min(1.0 - x), c.h.min(1.0 - y));
    let whole = x < WHOLE && y < WHOLE && w > 1.0 - WHOLE && h > 1.0 - WHOLE;
    (w > WHOLE && h > WHOLE && !whole).then_some(CropBox { x, y, w, h })
}

fn crop_value(c: Option<&CropBox>) -> Value {
    c.and_then(tidy).map_or(Value::Null, |c| {
        json!(
            [c.x, c.y, c.w, c.h]
                .map(|n| format!("{}", (n * 10_000.0).round() / 10_000.0))
                .join(",")
        )
    })
}

pub(super) fn is_hash(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Pixels (red, green, blue, alpha; the colours already multiplied by it) on white,
/// as a JPEG.
fn jpeg(rgba: &[u8], width: u32, height: u32) -> Result<Vec<u8>> {
    let bad = || Error::Bad("photo".into());
    if width == 0
        || height == 0
        || width.max(height) > MAX_PX
        || rgba.len() != width as usize * height as usize * 4
    {
        return Err(bad());
    }
    let mut rgb = Vec::with_capacity(rgba.len() / 4 * 3);
    for p in rgba.chunks_exact(4) {
        let white = 255 - p[3];
        rgb.extend(p[..3].iter().map(|c| c.saturating_add(white)));
    }
    encode(&rgb, width as usize, height as usize)
}

/// Red, green and blue, row by row, as a JPEG with nothing else in it.
pub(super) fn encode(rgb: &[u8], width: usize, height: usize) -> Result<Vec<u8>> {
    let bad = || Error::Bad("photo".into());
    let side = |n: usize| u16::try_from(n).map_err(|_| bad());
    let mut out = vec![];
    Encoder::new(&mut out, QUALITY)
        .encode(rgb, side(width)?, side(height)?, ColorType::Rgb)
        .map_err(|_| bad())?;
    Ok(out)
}

/// Where photos are kept, and whose they are.
#[derive(Clone, Copy)]
pub(super) struct Album {
    table: &'static str,
    owner: &'static str,
}
pub(super) const RECIPE: Album = Album {
    table: "recipe_image",
    owner: "recipe_id",
};
/// Of exercises and workouts.
pub(super) const TRAINING: Album = Album {
    table: "training_image",
    owner: "owner_id",
};
/// Whether a photo is used by anything.
pub(super) const USED: &str = "SELECT blob FROM recipe_image WHERE deleted = 0 AND blob IS NOT NULL UNION SELECT blob FROM training_image WHERE deleted = 0 AND blob IS NOT NULL";

impl App {
    pub(super) fn drafts(&self) -> PathBuf {
        self.blobs.with_file_name("drafts")
    }

    /// Photos picked for a recipe that was never saved (the app was closed).
    pub(super) fn clear_drafts(&self) {
        let _ = std::fs::remove_dir_all(self.drafts());
    }

    pub(super) fn photo_view(
        &self,
        blob: Option<String>,
        rotation: Option<i64>,
        crop: Option<String>,
    ) -> Option<PhotoView> {
        Some(PhotoView {
            path: self.photo(blob)?,
            quarter_turns: rotation.unwrap_or(0).div_euclid(90).rem_euclid(4),
            crop: read_crop(crop.as_deref()),
        })
    }

    /// Makes a picked photo ready to be saved with its recipe.
    pub fn draft_photo(&self, rgba: &[u8], width: u32, height: u32) -> Result<DraftPhoto> {
        let bytes = jpeg(rgba, width, height)?;
        let blob = blake3::hash(&bytes).to_hex().to_string();
        let dir = self.drafts();
        std::fs::create_dir_all(&dir)?;
        let path = dir.join(&blob);
        std::fs::write(&path, bytes)?;
        Ok(DraftPhoto {
            id: None,
            blob,
            path: Some(path.to_string_lossy().into_owned()),
            quarter_turns: 0,
            crop: None,
        })
    }

    /// The photos of a recipe (or what it is) for the editor, those whose file isn't on this
    /// device too.
    pub(super) fn draft_photos(&self, album: Album, of: &str) -> Result<Vec<DraftPhoto>> {
        Ok(self
            .photo_rows(album, of)?
            .into_iter()
            .map(|(id, _, blob, rotation, crop)| DraftPhoto {
                id: Some(id),
                path: self.photo(blob.clone()),
                blob: blob.unwrap_or_default(),
                quarter_turns: rotation.div_euclid(90).rem_euclid(4),
                crop: read_crop(crop.as_deref()),
            })
            .collect())
    }

    /// id, position, blob, rotation, crop; the cover first.
    #[allow(clippy::type_complexity)]
    pub(super) fn photo_rows(
        &self,
        album: Album,
        of: &str,
    ) -> Result<Vec<(String, f64, Option<String>, i64, Option<String>)>> {
        let mut st = self.store.conn().prepare_cached(&format!(
            "SELECT id, coalesce(position, 0), blob, rotation, crop FROM {} WHERE {} = ?1 AND deleted = 0 ORDER BY position, id",
            album.table, album.owner
        ))?;
        let v = st
            .query_map([of], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
            })?
            .collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    /// The first photo of an exercise or a workout, if it is on this device.
    pub(super) fn cover(&self, album: Album, of: &str) -> Result<Option<PhotoView>> {
        Ok(self
            .photo_rows(album, of)?
            .into_iter()
            .find_map(|(_, _, blob, turn, crop)| self.photo_view(blob, Some(turn), crop)))
    }

    /// What to write for a recipe (or what it is) to have `photos`, in that order. The files
    /// of new ones are moved in place first: a row never points at one that isn't there.
    pub(super) fn photo_changes(
        &self,
        album: Album,
        of: &str,
        photos: &[DraftPhoto],
    ) -> Result<Vec<Fields<'static>>> {
        let old = self.photo_rows(album, of)?;
        let was = |p: &DraftPhoto| {
            let id = p.id.as_ref()?;
            old.iter().find(|o| &o.0 == id)
        };
        for p in photos {
            if p.id.is_some() {
                if was(p).is_none() {
                    return Err(Error::Bad("no such photo".into()));
                }
                continue;
            }
            if !is_hash(&p.blob) {
                return Err(Error::Bad("photo".into()));
            }
            let to = self.blobs.join(&p.blob);
            if !to.exists() {
                std::fs::copy(self.drafts().join(&p.blob), to)
                    .map_err(|_| Error::Bad("photo".into()))?;
            }
        }
        // positions stay as they are while they are in order, new ones last
        let mut last = -1.0;
        let mut at: Vec<f64> = vec![];
        for p in photos {
            let n = was(p).map_or(last + 1.0, |o| o.1);
            if n <= last {
                at = (0..photos.len()).map(|i| i as f64).collect();
                break;
            }
            last = n;
            at.push(n);
        }
        let mut out: Vec<Fields<'static>> = vec![];
        for (p, position) in photos.iter().zip(at) {
            let mut f = vec![
                ("deleted", json!(0)),
                (album.owner, json!(of)),
                ("position", json!(position)),
                ("rotation", json!(p.quarter_turns.rem_euclid(4) * 90)),
            ];
            // a crop is written only when it is another: the text may be longer than ours
            if was(p).and_then(|o| read_crop(o.4.as_deref())) != p.crop.as_ref().and_then(tidy) {
                f.push(("crop", crop_value(p.crop.as_ref())));
            }
            if p.id.is_none() {
                f.push(("blob", json!(p.blob)));
            }
            out.push((album.table, p.id.clone().unwrap_or_else(new_id), f));
        }
        for o in &old {
            if !photos.iter().any(|p| p.id.as_ref() == Some(&o.0)) {
                out.push((album.table, o.0.clone(), vec![("deleted", json!(1))]));
            }
        }
        Ok(out)
    }

    /// The files of photos taken away, unless something else has the same one.
    pub(super) fn drop_unused_photos(&self, before: &[DraftPhoto]) -> Result<()> {
        for p in before.iter().filter(|p| is_hash(&p.blob)) {
            let used: Option<i64> = self.one(
                &format!("SELECT count(*) FROM ({USED}) WHERE blob = ?1"),
                [&p.blob],
            )?;
            if used == Some(0) {
                let _ = std::fs::remove_file(self.blobs.join(&p.blob));
            }
        }
        Ok(())
    }
}
