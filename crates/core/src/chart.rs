//! Drawing helpers for charts (ported from Food's `src/lib/chart.ts`): a smooth
//! curve through points that never overshoots them (monotone cubic interpolation,
//! Fritsch–Carlson). A weight trend that goes 80 → 79 → 79 stays flat between the
//! last two instead of dipping below 79, and a minimum stays the minimum.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Xy {
    pub x: f64,
    pub y: f64,
}

/// One cubic Bézier piece from the previous point: two control points and the end.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Cubic {
    pub c1: Xy,
    pub c2: Xy,
    pub to: Xy,
}

/// The curve's pieces after the first point (Flutter draws them with
/// `Path.cubicTo`). Points must be in order of x. Fewer than three points give
/// straight pieces (control points on the line).
pub fn smooth_segments(pts: &[Xy]) -> Vec<Cubic> {
    let n = pts.len();
    if n < 2 {
        return vec![];
    }
    let dx: Vec<f64> = pts.windows(2).map(|w| w[1].x - w[0].x).collect();
    let slope: Vec<f64> = pts
        .windows(2)
        .zip(&dx)
        .map(|(w, d)| {
            if *d != 0.0 {
                (w[1].y - w[0].y) / d
            } else {
                0.0
            }
        })
        .collect();
    // the tangent at each point: 0 at a peak or a dip, else a weighted harmonic mean
    let m: Vec<f64> = (0..n)
        .map(|i| {
            if n < 3 {
                return slope[0];
            }
            if i == 0 {
                return slope[0];
            }
            if i == n - 1 {
                return slope[n - 2];
            }
            let (a, b) = (slope[i - 1], slope[i]);
            if a * b <= 0.0 {
                return 0.0;
            }
            let w1 = 2.0 * dx[i] + dx[i - 1];
            let w2 = dx[i] + 2.0 * dx[i - 1];
            (w1 + w2) / (w1 / a + w2 / b)
        })
        .collect();
    (0..n - 1)
        .map(|i| {
            let h = dx[i] / 3.0;
            Cubic {
                c1: Xy {
                    x: pts[i].x + h,
                    y: pts[i].y + m[i] * h,
                },
                c2: Xy {
                    x: pts[i + 1].x - h,
                    y: pts[i + 1].y - m[i + 1] * h,
                },
                to: pts[i + 1],
            }
        })
        .collect()
}

/// The same curve as an SVG path ("M0,5 C…"); one point is "M x,y", two a straight line.
pub fn smooth_path(pts: &[Xy]) -> String {
    let f = |v: f64| crate::food::format::js_number((v * 100.0).round() / 100.0);
    match pts.len() {
        0 => String::new(),
        1 | 2 => pts
            .iter()
            .enumerate()
            .map(|(i, p)| format!("{}{},{}", if i == 0 { "M" } else { "L" }, f(p.x), f(p.y)))
            .collect::<Vec<_>>()
            .join(" "),
        _ => {
            let mut d = format!("M{},{}", f(pts[0].x), f(pts[0].y));
            for c in smooth_segments(pts) {
                d += &format!(
                    " C{},{} {},{} {},{}",
                    f(c.c1.x),
                    f(c.c1.y),
                    f(c.c2.x),
                    f(c.c2.y),
                    f(c.to.x),
                    f(c.to.y)
                );
            }
            d
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pts(v: &[(f64, f64)]) -> Vec<Xy> {
        v.iter().map(|&(x, y)| Xy { x, y }).collect()
    }

    #[test]
    fn draws_nothing_a_point_or_a_line_for_few_points() {
        assert_eq!(smooth_path(&[]), "");
        assert_eq!(smooth_path(&pts(&[(0.0, 5.0)])), "M0,5");
        assert_eq!(smooth_path(&pts(&[(0.0, 5.0), (10.0, 7.0)])), "M0,5 L10,7");
    }

    #[test]
    fn curves_through_every_point() {
        let d = smooth_path(&pts(&[
            (0.0, 10.0),
            (10.0, 20.0),
            (20.0, 15.0),
            (30.0, 30.0),
        ]));
        assert!(d.starts_with("M0,10 C"));
        for p in ["10,20", "20,15", "30,30"] {
            assert!(d.contains(&format!(" {p}")), "{d}");
        }
    }

    #[test]
    fn stays_flat_where_the_values_do() {
        let s = smooth_segments(&pts(&[
            (0.0, 80.0),
            (10.0, 79.0),
            (20.0, 79.0),
            (30.0, 79.0),
        ]));
        assert_eq!((s[1].c1.y, s[1].c2.y), (79.0, 79.0));
    }

    #[test]
    fn never_overshoots_a_peak_or_a_dip() {
        let s = smooth_segments(&pts(&[
            (0.0, 10.0),
            (10.0, 30.0),
            (20.0, 10.0),
            (30.0, 5.0),
        ]));
        let ys: Vec<f64> = s.iter().flat_map(|c| [c.c1.y, c.c2.y]).collect();
        assert!(ys.iter().all(|y| (5.0..=30.0).contains(y)), "{ys:?}");
    }
}
