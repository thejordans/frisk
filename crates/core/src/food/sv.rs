//! Sorting text the Swedish way: case and accents (é, è, ü …) don't count, but å,
//! ä and ö are letters of their own after z (what Food got from
//! `localeCompare(…, 'sv')`). Æ and ø sort as ä and ö.

use std::cmp::Ordering;

use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

/// The primary sort key of a text: lower case, accents dropped, åäö after z.
pub fn sort_key(s: &str) -> Vec<u32> {
    let mut out = Vec::with_capacity(s.len());
    for c in s.chars().flat_map(char::to_lowercase) {
        let k = match c {
            'å' => 'z' as u32 + 1,
            'ä' | 'æ' => 'z' as u32 + 2,
            'ö' | 'ø' => 'z' as u32 + 3,
            _ => {
                // the base letter of é, ü, ç …
                let base = c
                    .to_string()
                    .nfd()
                    .find(|d| !is_combining_mark(*d))
                    .unwrap_or(c);
                base as u32
            }
        };
        out.push(k);
    }
    out
}

/// Compares like a Swedish dictionary; ties broken by the exact text, so the
/// order is total.
pub fn cmp(a: &str, b: &str) -> Ordering {
    sort_key(a).cmp(&sort_key(b)).then_with(|| a.cmp(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swedish_order() {
        let mut v = vec!["Ört", "ägg", "Zucchini", "apelsin", "Ål", "éclair", "Banan"];
        v.sort_by(|a, b| cmp(a, b));
        assert_eq!(
            v,
            vec!["apelsin", "Banan", "éclair", "Zucchini", "Ål", "ägg", "Ört"]
        );
    }
}
