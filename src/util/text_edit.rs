/// A replacement in UTF-16 units, the unit accessibility ranges use.
pub(crate) struct TextEdit {
    pub(crate) location: isize,
    pub(crate) length: isize,
    pub(crate) replacement: String,
}

/// Minimal edits turning `old` into `new`. Apply back-to-front so earlier
/// offsets stay valid.
pub(crate) fn text_edits(old: &str, new: &str) -> Vec<TextEdit> {
    let before: Vec<char> = old.chars().collect();
    let after: Vec<char> = new.chars().collect();
    let mut offsets = Vec::with_capacity(before.len() + 1);
    let mut offset = 0;
    offsets.push(0);
    for c in &before {
        offset += c.len_utf16();
        offsets.push(offset);
    }

    diff(&before, &after)
        .into_iter()
        .map(|(start, end, new_start, new_end)| TextEdit {
            location: offsets[start] as isize,
            length: (offsets[end] - offsets[start]) as isize,
            replacement: after[new_start..new_end].iter().collect(),
        })
        .collect()
}

const MAX_DIFF_CHARS: usize = 8000;
const MAX_DIFF_COST: usize = 256;

type CharEdit = (usize, usize, usize, usize);

#[derive(Clone, Copy)]
enum Step {
    Equal(usize),
    Delete(usize),
    Insert(usize),
}

/// Myers' shortest edit script as `(old_start, old_end, new_start, new_end)`
/// char ranges, or one whole replacement past the caps.
fn diff(a: &[char], b: &[char]) -> Vec<CharEdit> {
    let (n, m) = (a.len(), b.len());
    let full = || vec![(0, n, 0, m)];
    if n + m > MAX_DIFF_CHARS {
        return full();
    }

    let max = (n + m).max(1);
    let offset = max;
    let mut v = vec![0isize; 2 * max + 1];
    let mut trace: Vec<Vec<isize>> = Vec::new();
    let mut found = false;

    for d in 0..=(n + m).min(MAX_DIFF_COST) {
        trace.push(v.clone());
        let di = d as isize;
        let mut k = -di;
        while k <= di {
            let idx = (offset as isize + k) as usize;
            let mut x = if k == -di || (k != di && v[idx - 1] < v[idx + 1]) {
                v[idx + 1]
            } else {
                v[idx - 1] + 1
            };
            let mut y = x - k;
            while (x as usize) < n && (y as usize) < m && a[x as usize] == b[y as usize] {
                x += 1;
                y += 1;
            }
            v[idx] = x;
            if x as usize == n && y as usize == m {
                found = true;
                break;
            }
            k += 2;
        }
        if found {
            break;
        }
    }
    if !found {
        return full();
    }

    let (mut x, mut y) = (n as isize, m as isize);
    let mut steps = Vec::new();
    for d in (0..trace.len()).rev() {
        let v = &trace[d];
        let k = x - y;
        let di = d as isize;
        let insert = k == -di
            || (k != di
                && v[(offset as isize + k - 1) as usize] < v[(offset as isize + k + 1) as usize]);
        let prev_k = if insert { k + 1 } else { k - 1 };
        let prev_x = v[(offset as isize + prev_k) as usize];
        let prev_y = prev_x - prev_k;
        let snake_x = if d == 0 {
            0
        } else if insert {
            prev_x
        } else {
            prev_x + 1
        };
        if x > snake_x {
            steps.push(Step::Equal((x - snake_x) as usize));
        }
        if d > 0 {
            steps.push(if insert {
                Step::Insert(1)
            } else {
                Step::Delete(1)
            });
        }
        x = prev_x;
        y = prev_y;
    }

    steps.reverse();
    let mut edits = Vec::new();
    let (mut old_pos, mut new_pos) = (0, 0);
    let (mut pending_old, mut pending_new) = (0, 0);
    for step in steps.into_iter().chain(std::iter::once(Step::Equal(0))) {
        match step {
            Step::Equal(len) => {
                if pending_old > 0 || pending_new > 0 {
                    edits.push((
                        old_pos - pending_old,
                        old_pos,
                        new_pos - pending_new,
                        new_pos,
                    ));
                    pending_old = 0;
                    pending_new = 0;
                }
                old_pos += len;
                new_pos += len;
            }
            Step::Delete(len) => {
                pending_old += len;
                old_pos += len;
            }
            Step::Insert(len) => {
                pending_new += len;
                new_pos += len;
            }
        }
    }
    edits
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

    #[rstest]
    #[case::unchanged("abc", "abc", vec![])]
    #[case::unchanged_astral("a🦀", "a🦀", vec![])]
    #[case::insert_middle("ac", "abc", vec![(1, 0, "b")])]
    #[case::prepend("ab", "Xab", vec![(0, 0, "X")])]
    // The last step is an insertion with no trailing `Equal`, so this is the
    // `Step::Equal(0)` sentinel doing the final flush.
    #[case::append("ab", "abX", vec![(2, 0, "X")])]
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
    fn emits_minimal_edits_in_utf16_units(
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
    fn over_the_char_cap_collapses_to_one_replacement() {
        let old = "a".repeat(MAX_DIFF_CHARS + 1);
        let new = format!("{old}b");
        let edits = text_edits(&old, &new);
        assert_eq!(edits.len(), 1);
        assert_eq!(edits[0].location, 0);
        assert_eq!(edits[0].length, old.encode_utf16().count() as isize);
        assert_eq!(apply(&old, &edits), new);
    }

    #[test]
    fn over_the_cost_cap_collapses_to_one_replacement() {
        let old = "a".repeat(300);
        let new = "b".repeat(300);
        let edits = text_edits(&old, &new);
        assert_eq!(edits.len(), 1, "600 substitutions exceed MAX_DIFF_COST");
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
