//! URL-safe names for recipes ("Chèvre- och rödbetspizza!" ->
//! "chevre-och-rodbetspizza"), ported from Food's `src/lib/slug.ts`. In Frisk a
//! slug names a recipe in the catalog and in shared links.

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

static NON_WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^a-z0-9]+").unwrap());

pub fn slugify(title: &str) -> String {
    let s = title
        .to_lowercase()
        .replace(['å', 'ä'], "a")
        .replace('ö', "o")
        .replace('æ', "ae")
        .replace('ø', "o");
    let s: String = s.nfkd().filter(|c| !is_combining_mark(*c)).collect();
    let s = s.replace('&', " och ");
    let s = NON_WORD.replace_all(&s, "-");
    let s = s.trim_matches('-');
    let s: String = s.chars().take(80).collect();
    let s = s.trim_end_matches('-');
    if s.is_empty() {
        "recept".into()
    } else {
        s.to_string()
    }
}

/// First of slug, slug-2, slug-3 … not in `taken`.
pub fn free_slug(base: &str, taken: &HashSet<String>) -> String {
    if !taken.contains(base) {
        return base.to_string();
    }
    (2..)
        .map(|i| format!("{base}-{i}"))
        .find(|s| !taken.contains(s))
        .unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makes_swedish_titles_url_safe() {
        assert_eq!(
            slugify("Chèvre- och rödbetspizza med honung"),
            "chevre-och-rodbetspizza-med-honung"
        );
        assert_eq!(
            slugify("Köttbullar & potatismos"),
            "kottbullar-och-potatismos"
        );
        assert_eq!(slugify("Lövbiff-rulladér!"), "lovbiff-rullader");
        assert_eq!(slugify("???"), "recept");
    }

    #[test]
    fn finds_a_free_slug() {
        assert_eq!(free_slug("lasagne", &HashSet::new()), "lasagne");
        let taken = HashSet::from(["lasagne".to_string(), "lasagne-2".to_string()]);
        assert_eq!(free_slug("lasagne", &taken), "lasagne-3");
    }
}
