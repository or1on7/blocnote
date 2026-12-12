//! Recherche / remplacement dans un texte (substring échappé ou expression régulière).
//!
//! On passe toujours par `regex` (avec `regex::escape` en mode substring) pour
//! obtenir des offsets d'octets corrects, y compris en insensible à la casse.

use regex::{Regex, RegexBuilder};

fn build_regex(needle: &str, case_sensitive: bool, use_regex: bool) -> Option<Regex> {
    if needle.is_empty() {
        return None;
    }
    let pattern = if use_regex {
        needle.to_string()
    } else {
        regex::escape(needle)
    };
    RegexBuilder::new(&pattern)
        .case_insensitive(!case_sensitive)
        .build()
        .ok()
}

/// Retourne les intervalles d'octets (start, end) des occurrences.
pub fn find_all(
    haystack: &str,
    needle: &str,
    case_sensitive: bool,
    use_regex: bool,
) -> Vec<(usize, usize)> {
    match build_regex(needle, case_sensitive, use_regex) {
        Some(re) => re
            .find_iter(haystack)
            .map(|m| (m.start(), m.end()))
            .collect(),
        None => Vec::new(),
    }
}

/// Remplace toutes les occurrences ; retourne le nombre de remplacements.
pub fn replace_all(
    text: &mut String,
    needle: &str,
    replacement: &str,
    case_sensitive: bool,
    use_regex: bool,
) -> usize {
    let Some(re) = build_regex(needle, case_sensitive, use_regex) else {
        return 0;
    };
    let count = re.find_iter(text.as_str()).count();
    if count > 0 {
        *text = re.replace_all(text, replacement).into_owned();
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn find_substring_case_insensitive() {
        let hits = find_all("Foo foo FOO", "foo", false, false);
        assert_eq!(hits.len(), 3);
        assert_eq!(&"Foo foo FOO"[hits[0].0..hits[0].1], "Foo");
    }

    #[test]
    fn find_case_sensitive() {
        let hits = find_all("Foo foo", "foo", true, false);
        assert_eq!(hits.len(), 1);
    }

    #[test]
    fn find_regex() {
        let hits = find_all("a1 b22 c333", r"\d+", true, true);
        assert_eq!(hits.len(), 3);
        assert_eq!(&"a1 b22 c333"[hits[1].0..hits[1].1], "22");
    }

    #[test]
    fn replace_all_counts_and_replaces() {
        let mut t = "Foo foo".to_string();
        let n = replace_all(&mut t, "foo", "bar", false, false);
        assert_eq!(n, 2);
        // insensible à la casse : le remplacement garde la casse du motif de remplacement
        assert_eq!(t, "bar bar");
    }

    #[test]
    fn empty_needle_is_noop() {
        let mut t = "abc".to_string();
        assert_eq!(replace_all(&mut t, "", "x", false, false), 0);
        assert_eq!(t, "abc");
        assert!(find_all("abc", "", false, false).is_empty());
    }

    #[test]
    fn invalid_regex_is_noop() {
        let mut t = "abc".to_string();
        assert_eq!(replace_all(&mut t, "(", "x", true, true), 0);
        assert_eq!(t, "abc");
    }
}
