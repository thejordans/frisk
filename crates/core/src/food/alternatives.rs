//! Alternative ingredients: a line that can replace another line of the same
//! recipe ("3,5 g torrjäst / eller 12,5 g jäst"), ported from Food's
//! `src/lib/alternatives.ts`. `alternative_of` is the index of that line in the
//! recipe's list. Alternatives always come right after their line and under the
//! same heading; a line is never an alternative of an alternative.

/// What `order_alternatives` needs from a row.
pub trait AltRow: Clone {
    fn alternative_of(&self) -> Option<usize>;
    fn set_alternative_of(&mut self, at: Option<usize>);
    fn section(&self) -> Option<&str>;
    fn set_section(&mut self, section: Option<String>);
}

/// The line a row's `alternative_of` points at, followed up to a line that is not
/// an alternative. `None` for pointers to nothing, to itself or in a loop.
fn main_of<T: AltRow>(rows: &[T], i: usize) -> Option<usize> {
    let mut seen = vec![i];
    let mut at = rows[i].alternative_of();
    while let Some(a) = at {
        if a >= rows.len() || seen.contains(&a) {
            return None;
        }
        seen.push(a);
        match rows[a].alternative_of() {
            None => return Some(a),
            next => at = next,
        }
    }
    None
}

/// The rows in the order they are stored: each line followed by its alternatives
/// (in the order they came), which take its heading; `alternative_of` re-pointed
/// to the new indexes.
pub fn order_alternatives<T: AltRow>(rows: &[T]) -> Vec<T> {
    let main: Vec<Option<usize>> = (0..rows.len()).map(|i| main_of(rows, i)).collect();
    let mut out: Vec<T> = vec![];
    for (i, r) in rows.iter().enumerate() {
        if main[i].is_some() {
            continue;
        }
        let at = out.len();
        let mut m = r.clone();
        m.set_alternative_of(None);
        out.push(m);
        for (j, a) in rows.iter().enumerate() {
            if main[j] == Some(i) {
                let mut a = a.clone();
                a.set_alternative_of(Some(at));
                a.set_section(r.section().map(str::to_string));
                out.push(a);
            }
        }
    }
    out
}

/// Indexes of the alternatives of line i.
pub fn alternatives_of(of: &[Option<usize>], i: usize) -> Vec<usize> {
    (0..of.len()).filter(|j| of[*j] == Some(i)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone, PartialEq)]
    struct R {
        name: &'static str,
        of: Option<usize>,
        section: Option<String>,
    }
    impl AltRow for R {
        fn alternative_of(&self) -> Option<usize> {
            self.of
        }
        fn set_alternative_of(&mut self, at: Option<usize>) {
            self.of = at;
        }
        fn section(&self) -> Option<&str> {
            self.section.as_deref()
        }
        fn set_section(&mut self, section: Option<String>) {
            self.section = section;
        }
    }
    fn r(name: &'static str, of: Option<usize>, section: Option<&str>) -> R {
        R {
            name,
            of,
            section: section.map(Into::into),
        }
    }
    fn ofs(rows: &[R]) -> Vec<Option<usize>> {
        rows.iter().map(|x| x.of).collect()
    }

    #[test]
    fn puts_alternatives_right_after_their_line_with_its_heading() {
        let rows = [
            r("mjöl", None, None),
            r("jäst", Some(3), Some("Deg")),
            r("salt", None, None),
            r("torrjäst", None, Some("Deg")),
        ];
        assert_eq!(
            order_alternatives(&rows),
            vec![
                r("mjöl", None, None),
                r("salt", None, None),
                r("torrjäst", None, Some("Deg")),
                r("jäst", Some(2), Some("Deg"))
            ]
        );
    }

    #[test]
    fn keeps_the_order_of_several_alternatives() {
        let rows = [
            r("crème fraîche", None, None),
            r("lätt", Some(0), None),
            r("mini", Some(0), None),
        ];
        let o = order_alternatives(&rows);
        assert_eq!(
            o.iter().map(|x| (x.name, x.of)).collect::<Vec<_>>(),
            vec![
                ("crème fraîche", None),
                ("lätt", Some(0)),
                ("mini", Some(0))
            ]
        );
        assert_eq!(alternatives_of(&ofs(&o), 0), vec![1, 2]);
    }

    #[test]
    fn an_alternative_of_an_alternative_belongs_to_the_main_line() {
        assert_eq!(
            ofs(&order_alternatives(&[
                r("a", None, None),
                r("b", Some(0), None),
                r("c", Some(1), None)
            ])),
            vec![None, Some(0), Some(0)]
        );
    }

    #[test]
    fn drops_pointers_to_nothing_itself_or_in_a_loop() {
        assert_eq!(
            ofs(&order_alternatives(&[
                r("a", Some(7), None),
                r("b", Some(1), None)
            ])),
            vec![None, None]
        );
        assert_eq!(
            ofs(&order_alternatives(&[
                r("a", Some(1), None),
                r("b", Some(0), None)
            ])),
            vec![None, None]
        );
    }
}
