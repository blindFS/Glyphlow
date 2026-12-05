//! Turning what the user typed into something a hint or a word can be matched
//! against: the in-band word separator, the query pattern, and the folding that
//! makes both sides comparable.

use regex::Regex;

/// What `Key::Space` becomes while searching, so a typed space separates terms
/// instead of being another character to look for.
pub const SEARCH_TERM_SEPARATOR: char = '󱁐';

/// A "contains" pattern for the typed query, or `None` when the query is empty.
///
/// Terms are matched literally — this is text the user typed, not a pattern —
/// and joined with `.*` so all of them have to appear, in order.
pub fn search_regex(text: &str) -> Option<Regex> {
    if text.is_empty() {
        return None;
    }
    // Escaped on purpose: callers read `None` as "no filter", so an unescaped
    // `(` used to switch filtering off silently instead of searching for it.
    let text_pattern = text
        .split(SEARCH_TERM_SEPARATOR)
        .filter(|s| !s.is_empty())
        .map(regex::escape)
        .collect::<Vec<_>>()
        .join(".*");
    Regex::new(&format!(".*{text_pattern}.*")).ok()
}

/// Folds `text` to lowercase ASCII, transliterating anything outside ASCII on
/// the way (`Straße` -> `strasse`, `CAFÉ` -> `cafe`).
///
/// This is how search targets and word-picker words are compared, so it runs
/// once per word while the user types.
pub fn lower_ascii(text: &str) -> String {
    // `any_ascii` pushes ASCII characters through unchanged, so for pure ASCII
    // input it is the identity and only the lowercase pass is left. Most
    // documents are ASCII, and this halves the allocations on that path.
    if text.is_ascii() {
        return text.to_ascii_lowercase();
    }
    any_ascii::any_ascii(text).to_ascii_lowercase()
}

#[cfg(test)]
mod search_tests {
    use super::*;
    use rstest::rstest;

    /// The query is a "contains" pattern, but `󱁐` — the in-band stand-in the key
    /// listener substitutes for a real space — means "anything in between".
    /// Without it a two-word query would be impossible to express, because the
    /// space key is never delivered as part of a query.
    #[rstest]
    #[case::plain_substring("alpha", "alpha beta", true)]
    #[case::substring_anywhere("pha", "alpha beta", true)]
    #[case::absent("omega", "alpha beta", false)]
    #[case::words_in_order("alpha󱁐beta", "alpha beta", true)]
    #[case::words_with_a_gap("alpha󱁐beta", "alpha and beta", true)]
    #[case::words_out_of_order("beta󱁐alpha", "alpha beta", false)]
    fn matches_a_substring_with_in_band_word_separators(
        #[case] query: &str,
        #[case] haystack: &str,
        #[case] expected: bool,
    ) {
        let re = search_regex(query).expect("a non-empty query always compiles");
        assert_eq!(re.is_match(haystack), expected, "query {query:?}");
    }

    /// An empty query means "no filter", which callers detect as `None` — not as
    /// a pattern that matches nothing.
    #[test]
    fn an_empty_query_is_no_filter() {
        assert!(search_regex("").is_none());
    }

    #[rstest]
    #[case::leading("󱁐alpha", "alpha")]
    #[case::trailing("alpha󱁐", "alpha")]
    #[case::repeated("alpha󱁐󱁐󱁐beta", "alpha󱁐beta")]
    fn stray_separators_collapse(#[case] query: &str, #[case] equivalent: &str) {
        assert_eq!(
            search_regex(query).unwrap().as_str(),
            search_regex(equivalent).unwrap().as_str(),
            "{query:?} must behave exactly like {equivalent:?}"
        );
    }

    /// A query made of separators alone collapses to the empty pattern, which
    /// matches everything — the same effect as an empty query, by a different
    /// route.
    #[test]
    fn a_query_of_separators_alone_matches_everything() {
        let re = search_regex("󱁐").expect("a non-empty query still yields a pattern");

        assert!(re.is_match(""));
        assert!(re.is_match("anything at all"));
    }

    /// Metacharacters are ordinary characters here: a query is text the user
    /// typed, not a pattern. They used to be interpreted, so `(` and `[` made the
    /// pattern uncompilable — which switched filtering off instead of searching —
    /// and `.` matched any character.
    #[rstest]
    #[case::dot("a.b", "xa.by", "xaxby")]
    #[case::unclosed_group("(", "f(x)", "fx")]
    #[case::unclosed_class("[a]", "[a]b", "ab")]
    #[case::plus("C++", "C++ code", "C code")]
    fn metacharacters_are_matched_literally(
        #[case] query: &str,
        #[case] hit: &str,
        #[case] miss: &str,
    ) {
        let re = search_regex(query).expect("a literal query always compiles");
        assert!(re.is_match(hit), "{query:?} should match {hit:?}");
        assert!(!re.is_match(miss), "{query:?} should not match {miss:?}");
    }

    #[rstest]
    fn every_typable_metacharacter_is_literal(
        #[values(
            '(', ')', '[', ']', '{', '}', '*', '+', '?', '|', '^', '$', '\\', '.', '-'
        )]
        c: char,
    ) {
        let query = c.to_string();
        let re = search_regex(&query).expect("a literal query always compiles");
        assert!(re.is_match(&format!("a{c}b")), "{c:?} should match itself");
    }

    #[rstest]
    #[case::uppercase("ALPHA", "alpha")]
    #[case::accented("CAFÉ", "cafe")]
    #[case::sharp_s("Straße", "strasse")]
    #[case::already_folded("alpha", "alpha")]
    #[case::digits_and_punctuation("R2-D2 (v1.5)!", "r2-d2 (v1.5)!")]
    fn lower_ascii_folds_case_and_accents(#[case] input: &str, #[case] expected: &str) {
        assert_eq!(lower_ascii(input), expected);
    }

    /// The ASCII fast path skips transliteration; pin that skipping it is
    /// unobservable, by comparing against `any_ascii` + lowercase.
    #[rstest]
    #[case::empty("")]
    #[case::ascii_lower("alpha")]
    #[case::ascii_upper("ALPHA")]
    #[case::ascii_symbols("R2-D2 (v1.5)! \\[]{}~^")]
    #[case::accented_upper("CAFÉ")]
    #[case::ascii_mixed_with_accents("R2 Straße (CAFÉ)")]
    #[case::cjk("深圳")]
    #[case::greek("άνθρωποι")]
    fn lower_ascii_agrees_with_transliterating_then_lowercasing(#[case] input: &str) {
        let reference = any_ascii::any_ascii(input).to_ascii_lowercase();
        assert_eq!(lower_ascii(input), reference);
    }

    /// The fast path covers *all* of ASCII — `is_ascii` is the whole condition —
    /// so a control character or a symbol has to survive untouched, unlike a
    /// naive `char::to_lowercase` pass.
    #[test]
    fn lower_ascii_is_a_plain_lowercase_pass_for_ascii() {
        let every_ascii = (0u8..=127).map(char::from).collect::<String>();
        assert!(every_ascii.is_ascii());
        assert_eq!(lower_ascii(&every_ascii), every_ascii.to_ascii_lowercase());
        assert!(lower_ascii(&every_ascii).is_ascii());
    }
}
