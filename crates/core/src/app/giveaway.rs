//! Photos that leave the device: only what is shown of them, and nothing about when
//! or where they were taken. (Here the whole photo is kept beside its crop.)

use zune_jpeg::JpegDecoder;
use zune_jpeg::zune_core::bytestream::ZCursor;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;

use super::photos::encode;
use super::view::CropBox;
use crate::store::{Error, Result};

/// Red, green, blue; row by row.
struct Picture {
    rgb: Vec<u8>,
    w: usize,
    h: usize,
}

impl Picture {
    /// A picture of `w` × `h` whose every pixel comes from somewhere in this one.
    fn drawn(&self, w: usize, h: usize, from: impl Fn(usize, usize) -> (usize, usize)) -> Picture {
        let mut rgb = Vec::with_capacity(w * h * 3);
        for y in 0..h {
            for x in 0..w {
                let (fx, fy) = from(x, y);
                let at = (fy * self.w + fx) * 3;
                rgb.extend_from_slice(&self.rgb[at..at + 3]);
            }
        }
        Picture { rgb, w, h }
    }

    /// A quarter turn clockwise, `n` times.
    fn turned(self, n: i64) -> Picture {
        let (w, h) = (self.w, self.h);
        match n.rem_euclid(4) {
            1 => self.drawn(h, w, |x, y| (y, h - 1 - x)),
            2 => self.drawn(w, h, |x, y| (w - 1 - x, h - 1 - y)),
            3 => self.drawn(h, w, |x, y| (w - 1 - y, x)),
            _ => self,
        }
    }

    fn mirrored(self) -> Picture {
        let w = self.w;
        self.drawn(w, self.h, |x, y| (w - 1 - x, y))
    }

    fn cropped(self, c: &CropBox) -> Picture {
        let part = |from: f64, size: f64, all: usize| {
            let a = ((from * all as f64).round() as usize).min(all - 1);
            let b = (((from + size) * all as f64).round() as usize).clamp(a + 1, all);
            (a, b - a)
        };
        let ((x0, w), (y0, h)) = (part(c.x, c.w, self.w), part(c.y, c.h, self.h));
        self.drawn(w, h, |x, y| (x0 + x, y0 + y))
    }
}

/// Whether a JPEG says anything besides its picture (when, where, with what).
fn has_metadata(jpeg: &[u8]) -> bool {
    let mut at = 2;
    while let Some(&[0xff, marker, a, b]) = jpeg.get(at..at + 4) {
        match marker {
            0xda => return false,              // the picture itself
            0xe1 | 0xed | 0xfe => return true, // Exif or XMP, IPTC, a comment
            _ => at += 2 + usize::from(u16::from_be_bytes([a, b])),
        }
    }
    // not laid out as expected: better drawn again
    true
}

/// How the camera was held (1–8), from the photo's Exif.
fn orientation(exif: &[u8]) -> usize {
    let n = |at: usize, len: usize| {
        let b = exif.get(at..at.checked_add(len)?)?;
        let add = |v: usize, b: &u8| v << 8 | usize::from(*b);
        Some(if exif.starts_with(b"MM") {
            b.iter().fold(0, add)
        } else {
            b.iter().rev().fold(0, add)
        })
    };
    let read = || {
        let dir = n(4, 4)?;
        (0..n(dir, 2)?)
            .map(|i| dir + 2 + i * 12)
            .find(|at| n(*at, 2) == Some(0x112))
            .and_then(|at| n(at + 8, 2))
    };
    read().unwrap_or(1)
}

/// The photo to give away and the quarter turns left to show it with. It goes as it
/// is when it has nothing to hide.
pub(super) fn to_give_away(
    bytes: Vec<u8>,
    turns: i64,
    crop: Option<&CropBox>,
) -> Result<(Vec<u8>, i64)> {
    if crop.is_none() && !has_metadata(&bytes) {
        return Ok((bytes, turns.rem_euclid(4)));
    }
    let bad = || Error::Bad("photo".into());
    let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGB);
    let mut d = JpegDecoder::new_with_options(ZCursor::new(&bytes), options);
    let rgb = d.decode().map_err(|_| bad())?;
    let (w, h) = d.output_dimensions().ok_or_else(bad)?;
    if w == 0 || h == 0 || rgb.len() != w * h * 3 {
        return Err(bad());
    }
    let mut p = Picture { rgb, w, h };
    let held = d.exif().map_or(1, |e| orientation(e));
    if matches!(held, 2 | 4 | 5 | 7) {
        p = p.mirrored();
    }
    p = p.turned(match held {
        3 | 4 => 2,
        6 | 7 => 1,
        5 | 8 => 3,
        _ => 0,
    });
    p = p.turned(turns);
    if let Some(c) = crop {
        p = p.cropped(c);
    }
    Ok((encode(&p.rgb, p.w, p.h)?, 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// a b c
    /// d e f
    fn six() -> Picture {
        Picture {
            rgb: (0..6).flat_map(|n| [n, n, n]).collect(),
            w: 3,
            h: 2,
        }
    }
    fn shown(p: &Picture) -> (usize, Vec<u8>) {
        (p.w, p.rgb.iter().step_by(3).copied().collect())
    }

    #[test]
    fn turns_mirrors_and_crops() {
        assert_eq!(shown(&six().turned(1)), (2, vec![3, 0, 4, 1, 5, 2]));
        assert_eq!(shown(&six().turned(2)), (3, vec![5, 4, 3, 2, 1, 0]));
        assert_eq!(shown(&six().turned(-1)), (2, vec![2, 5, 1, 4, 0, 3]));
        assert_eq!(shown(&six().mirrored()), (3, vec![2, 1, 0, 5, 4, 3]));
        let c = CropBox {
            x: 0.34,
            y: 0.5,
            w: 0.66,
            h: 0.5,
        };
        assert_eq!(shown(&six().cropped(&c)), (2, vec![4, 5]));
    }

    #[test]
    fn reads_how_the_camera_was_held() {
        let big = [
            b'M', b'M', 0, 42, 0, 0, 0, 8, 0, 1, 1, 0x12, 0, 3, 0, 0, 0, 1, 0, 6, 0, 0,
        ];
        assert_eq!(orientation(&big), 6);
        let little = [
            b'I', b'I', 42, 0, 8, 0, 0, 0, 1, 0, 0x12, 1, 3, 0, 1, 0, 0, 0, 8, 0, 0, 0,
        ];
        assert_eq!(orientation(&little), 8);
        assert_eq!(orientation(&big[..12]), 1);
        assert_eq!(orientation(b"MM\0\x2a\xff\xff\xff\xff"), 1);
    }

    #[test]
    fn only_a_photo_with_something_to_hide_is_drawn_again() {
        let plain = encode(&[90; 40 * 20 * 3], 40, 20).unwrap();
        assert!(!has_metadata(&plain));
        let (same, turns) = to_give_away(plain.clone(), 5, None).unwrap();
        assert!(same == plain && turns == 1);
        // a comment in it
        let mut told = plain[..2].to_vec();
        told.extend(b"\xff\xfe\x00\x08hemma");
        told.push(0);
        told.truncate(2 + 2 + 8);
        told.extend(&plain[2..]);
        assert!(has_metadata(&told));
        let (clean, _) = to_give_away(told, 0, None).unwrap();
        assert!(!has_metadata(&clean));
        assert!(!clean.windows(5).any(|w| w == b"hemma"));
        assert!(to_give_away(b"hej".to_vec(), 0, None).is_err());
    }
}
