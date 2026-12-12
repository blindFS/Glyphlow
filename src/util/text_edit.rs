use std::ops::Range;

/// A replacement in UTF-16 units, in the coordinates of the original text.
pub(crate) struct TextEdit {
    pub(crate) location: isize,
    pub(crate) length: isize,
    pub(crate) replacement: String,
}

/// Find changed lines, then narrow each line hunk to changed character runs.
pub(crate) fn text_edits(old: &str, new: &str) -> Vec<TextEdit> {
    // Cap the number of ranged writes in a single pass.
    const MAX_EDITS: usize = 256;
    let before: Vec<_> = old.split_inclusive('\n').collect();
    let after: Vec<_> = new.split_inclusive('\n').collect();
    let old_bytes = boundaries(&before);
    let new_bytes = boundaries(&after);
    let mut edits = Vec::new();
    let mut old_byte = 0;
    let mut offset = 0;

    changed_ranges(&before, &after, 1, |old_range, new_range| {
        let start = old_bytes[old_range.start];
        offset += old[old_byte..start].encode_utf16().count() as isize;
        old_byte = start;

        let before: Vec<_> = old[start..old_bytes[old_range.end]].chars().collect();
        let after: Vec<_> = new[new_bytes[new_range.start]..new_bytes[new_range.end]]
            .chars()
            .collect();
        let mut location = offset;
        let mut done = 0;
        changed_ranges(&before, &after, 3, |old_range, new_range| {
            location += utf16_len(&before[done..old_range.start]);
            let length = utf16_len(&before[old_range.clone()]);
            edits.push(TextEdit {
                location,
                length,
                replacement: after[new_range].iter().collect(),
            });
            location += length;
            done = old_range.end;
        });
    });
    if edits.len() <= MAX_EDITS {
        return edits;
    }
    let before: Vec<_> = old.chars().collect();
    let after: Vec<_> = new.chars().collect();
    let (old_range, new_range) = changed_middle(&before, &after);
    vec![TextEdit {
        location: utf16_len(&before[..old_range.start]),
        length: utf16_len(&before[old_range]),
        replacement: after[new_range].iter().collect(),
    }]
}

fn boundaries(lines: &[&str]) -> Vec<usize> {
    let mut offset = 0;
    std::iter::once(0)
        .chain(lines.iter().map(|line| {
            offset += line.len();
            offset
        }))
        .collect()
}

fn utf16_len(chars: &[char]) -> isize {
    chars.iter().map(|ch| ch.len_utf16() as isize).sum()
}

/// Emit changed ranges between equal stretches, from left to right.
fn changed_ranges<T: Eq>(
    before: &[T],
    after: &[T],
    anchor_len: usize,
    mut emit: impl FnMut(Range<usize>, Range<usize>),
) {
    let (old_middle, new_middle) = changed_middle(before, after);
    let before = &before[..old_middle.end];
    let after = &after[..new_middle.end];
    let (mut old, mut new) = (old_middle.start, new_middle.start);
    while old < before.len() || new < after.len() {
        let (old_tail, new_tail) = (&before[old..], &after[new..]);
        let (skip_old, skip_new) =
            next_anchor(old_tail, new_tail, anchor_len).unwrap_or((old_tail.len(), new_tail.len()));
        emit(old..old + skip_old, new..new + skip_new);
        let equal = common_prefix(&old_tail[skip_old..], &new_tail[skip_new..]);
        old += skip_old + equal;
        new += skip_new + equal;
    }
}

fn changed_middle<T: Eq>(before: &[T], after: &[T]) -> (Range<usize>, Range<usize>) {
    let head = common_prefix(before, after);
    let tail = before[head..]
        .iter()
        .rev()
        .zip(after[head..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    (head..before.len() - tail, head..after.len() - tail)
}

fn common_prefix<T: Eq>(before: &[T], after: &[T]) -> usize {
    before.iter().zip(after).take_while(|(a, b)| a == b).count()
}

/// Find the closest equal run within a bounded window after a mismatch.
fn next_anchor<T: Eq>(before: &[T], after: &[T], len: usize) -> Option<(usize, usize)> {
    const LOOKAHEAD: usize = 128;
    let old_limit = before.len().checked_sub(len)?.min(LOOKAHEAD);
    let new_limit = after.len().checked_sub(len)?.min(LOOKAHEAD);
    for skipped in 1..=old_limit + new_limit {
        for old in skipped.saturating_sub(new_limit)..=skipped.min(old_limit) {
            let new = skipped - old;
            if before[old..old + len] == after[new..new + len] {
                return Some((old, new));
            }
        }
    }
    None
}

#[cfg(test)]
mod text_edit_tests {
    use super::*;
    use rstest::rstest;

    fn tuples(edits: &[TextEdit]) -> Vec<(isize, isize, &str)> {
        edits
            .iter()
            .map(|e| (e.location, e.length, e.replacement.as_str()))
            .collect()
    }

    /// Mirrors `update_editing_text`: AX ranges are UTF-16 code units and the
    /// edits are applied back-to-front so earlier offsets stay valid.
    fn apply(old: &str, edits: &[TextEdit]) -> String {
        let mut units: Vec<u16> = old.encode_utf16().collect();
        let len = units.len() as isize;
        let mut previous_end = 0;
        for edit in edits {
            assert!(
                edit.location >= previous_end,
                "edits overlap or go backwards"
            );
            assert!(edit.length >= 0);
            assert!(edit.location + edit.length <= len, "edit past the end");
            assert!(
                edit.length > 0 || !edit.replacement.is_empty(),
                "an edit that changes nothing"
            );
            previous_end = edit.location + edit.length;
        }
        for edit in edits.iter().rev() {
            let start = edit.location as usize;
            let end = start + edit.length as usize;
            let replacement: Vec<u16> = edit.replacement.encode_utf16().collect();
            units.splice(start..end, replacement);
        }
        String::from_utf16(&units).expect("edits must not split a surrogate pair")
    }

    fn make(rng: &mut impl FnMut(usize) -> usize, alphabet: &[char], len: usize) -> String {
        (0..len).map(|_| alphabet[rng(alphabet.len())]).collect()
    }

    // Locations and lengths are UTF-16 units.
    #[rstest]
    #[case::unchanged("abc", "abc", vec![])]
    #[case::unchanged_astral("a🦀", "a🦀", vec![])]
    #[case::insert_middle("ac", "abc", vec![(1, 0, "b")])]
    #[case::prepend("ab", "Xab", vec![(0, 0, "X")])]
    #[case::append("ab", "abX", vec![(2, 0, "X")])]
    #[case::append_repeat("ab", "abab", vec![(2, 0, "ab")])]
    #[case::delete_middle("abc", "ac", vec![(1, 1, "")])]
    #[case::trailing_delete("abc", "ab", vec![(2, 1, "")])]
    #[case::replace_middle("abc", "aXc", vec![(1, 1, "X")])]
    #[case::trailing_replace("abc", "abX", vec![(2, 1, "X")])]
    #[case::into_empty("abc", "", vec![(0, 3, "")])]
    #[case::from_empty("", "abc", vec![(0, 0, "abc")])]
    // One `char` is two UTF-16 units: locations and lengths must be code units,
    // not chars or bytes.
    #[case::replace_astral("a🦀b", "a🌏b", vec![(1, 2, "🌏")])]
    #[case::delete_astral("a🦀b", "ab", vec![(1, 2, "")])]
    #[case::insert_after_astral("🦀x", "🦀Xx", vec![(2, 0, "X")])]
    fn emits_simple_edits_in_utf16_units(
        #[case] old: &str,
        #[case] new: &str,
        #[case] expected: Vec<(isize, isize, &str)>,
    ) {
        let edits = text_edits(old, new);
        assert_eq!(tuples(&edits), expected);
        assert_eq!(apply(old, &edits), new);
    }

    #[rstest]
    #[case::cjk("深圳笔记内容", "深圳笔记的新内容")]
    #[case::combining("xyz\u{301} abc", "xyz\u{300} ABCD")]
    #[case::multiline("one\ntwo\nthree", "one\nTWO\nthree\nfour")]
    #[case::emoji_run("🦀🌏𝄞", "🦀𝄞🌏")]
    fn round_trips_realistic_edits(#[case] old: &str, #[case] new: &str) {
        let edits = text_edits(old, new);
        assert!(!edits.is_empty());
        assert_eq!(apply(old, &edits), new);
    }

    #[test]
    fn separate_changes_stay_separate() {
        let old = "the quick brown fox";
        let new = "the Quick brown cat!";
        let edits = text_edits(old, new);
        assert!(edits.len() >= 2, "expected one edit per changed span");
        assert_eq!(apply(old, &edits), new);
    }

    #[test]
    fn entirely_changed_text_is_one_replacement() {
        let old = "a".repeat(8001);
        let new = "b".repeat(8001);
        let edits = text_edits(&old, &new);
        assert_eq!(edits.len(), 1);
        assert_eq!(edits[0].location, 0);
        assert_eq!(edits[0].length, old.encode_utf16().count() as isize);
        assert_eq!(apply(&old, &edits), new);
    }

    #[rstest]
    #[case::many_lines("🦀 unchanged line\n")]
    #[case::one_long_line("🦀 unchanged chunk ")]
    fn large_middle_keeps_unchanged_text(#[case] middle: &str) {
        let middle = middle.repeat(334);
        let old = format!("a\n{middle}b");
        let new = format!("A\n{middle}B");
        let edits = text_edits(&old, &new);
        let end = old.encode_utf16().count() as isize - 1;
        assert_eq!(tuples(&edits), vec![(0, 1, "A"), (end, 1, "B")]);
        assert_eq!(apply(&old, &edits), new);
    }

    #[test]
    fn long_replacements_keep_unchanged_lines_between_them() {
        let old = format!("{}\nkeep this line\n{}", "a".repeat(300), "z".repeat(300));
        let new = format!("{}\nkeep this line\nZ", "b".repeat(300));
        let edits = text_edits(&old, &new);
        assert_eq!(edits.len(), 2);
        assert_eq!(edits[0].length, 300);
        assert_eq!(edits[1].length, 300);
        assert_eq!(apply(&old, &edits), new);
    }

    #[test]
    fn dense_changes_do_not_generate_hundreds_of_writes() {
        let old = "before 🦀 keep\n".repeat(300);
        let new = "after 🦀 keep\n".repeat(300);
        let edits = text_edits(&old, &new);
        assert_eq!(edits.len(), 1);
        assert_eq!(apply(&old, &edits), new);
    }

    /// Deterministic stand-in for the ad-hoc harness: mixed-width text and
    /// full rewrites both have to round-trip.
    #[test]
    fn round_trips_a_mixed_corpus() {
        let alphabet: Vec<char> = "ab 12\néß深圳🦀\u{301}".chars().collect();
        let mut state = 0x9E37_79B9_7F4A_7C15u64;
        let mut rng = move |bound: usize| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state as usize % bound
        };

        for _ in 0..512 {
            let old_len = rng(24);
            let old = make(&mut rng, &alphabet, old_len);
            let new_len = rng(24);
            let new = make(&mut rng, &alphabet, new_len);
            assert_eq!(apply(&old, &text_edits(&old, &new)), new);
        }
    }
}
