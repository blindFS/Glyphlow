use monio::Key;
use serde::{Deserialize, Serialize};

/// Keys as characters, for the hint labels, the menus and the config file.
pub trait AlphabeticKey {
    /// What the key types unshifted, or a stand-in glyph for keys that type
    /// nothing at all (`Backspace`, `Shift`, ...).
    fn to_char(&self) -> char;
    /// What the key types with Shift held.
    fn shifted_char(&self) -> char;
    /// The name this key is written as in the config file (`"A"`, `"ALT"`, ...).
    fn to_str(&self) -> String;
    /// The inverse of [`AlphabeticKey::to_str`] — but not exactly: it knows
    /// `A`-`Z` and the five modifier names only, so digits and punctuation
    /// serialize but do not parse back. That asymmetry is deliberate.
    fn from_str(c: &str) -> Option<Key>;
    /// The right-hand twin of a left-hand modifier.
    ///
    /// `MetaLeft` is missing and `ShiftRight` maps to `MetaRight`, so a
    /// `META + X` binding never fires with the right Cmd key. Its only consumer
    /// is the global-trigger matcher in `key_listener`.
    fn right_alternative(&self) -> Option<Key>;
}

/// What [`AlphabeticKey::to_char`] reports for `Backspace` and `Delete`: they
/// type nothing, so they travel as this stand-in glyph instead.
pub(crate) const BACKSPACE_CHAR: char = '\u{f006e}';

/// Builds [`AlphabeticKey::to_char`] and [`AlphabeticKey::shifted_char`] from a
/// single table, so the two views of one keyboard layout cannot drift apart.
/// Keys that type nothing are left out and fall through to `' '`.
macro_rules! key_char_table {
    ($($key:ident => $plain:literal / $shifted:literal),* $(,)?) => {
        fn to_char(&self) -> char {
            match self {
                $(Key::$key => $plain,)*
                // Stand-ins for keys that are not characters at all.
                Key::Backspace | Key::Delete => BACKSPACE_CHAR,
                Key::ShiftLeft | Key::ShiftRight => '󰘶',
                _ => ' ',
            }
        }

        fn shifted_char(&self) -> char {
            match self {
                $(Key::$key => $shifted,)*
                Key::Backspace | Key::Delete => BACKSPACE_CHAR,
                _ => ' ',
            }
        }
    };
}

impl AlphabeticKey for Key {
    key_char_table! {
        // Letters report themselves either way: the key listener delivers the
        // base key, never the character Shift would have produced.
        KeyA => 'A' / 'A',
        KeyB => 'B' / 'B',
        KeyC => 'C' / 'C',
        KeyD => 'D' / 'D',
        KeyE => 'E' / 'E',
        KeyF => 'F' / 'F',
        KeyG => 'G' / 'G',
        KeyH => 'H' / 'H',
        KeyI => 'I' / 'I',
        KeyJ => 'J' / 'J',
        KeyK => 'K' / 'K',
        KeyL => 'L' / 'L',
        KeyM => 'M' / 'M',
        KeyN => 'N' / 'N',
        KeyO => 'O' / 'O',
        KeyP => 'P' / 'P',
        KeyQ => 'Q' / 'Q',
        KeyR => 'R' / 'R',
        KeyS => 'S' / 'S',
        KeyT => 'T' / 'T',
        KeyU => 'U' / 'U',
        KeyV => 'V' / 'V',
        KeyW => 'W' / 'W',
        KeyX => 'X' / 'X',
        KeyY => 'Y' / 'Y',
        KeyZ => 'Z' / 'Z',
        // The digit row, unshifted and shifted.
        Num1 => '1' / '!',
        Num2 => '2' / '@',
        Num3 => '3' / '#',
        Num4 => '4' / '$',
        Num5 => '5' / '%',
        Num6 => '6' / '^',
        Num7 => '7' / '&',
        Num8 => '8' / '*',
        Num9 => '9' / '(',
        Num0 => '0' / ')',
        Grave => '`' / '~',
        Minus => '-' / '_',
        Equal => '=' / '+',
        BracketLeft => '[' / '{',
        BracketRight => ']' / '}',
        Backslash => '\\' / '|',
        Semicolon => ';' / ':',
        Quote => '\'' / '"',
        Comma => ',' / '<',
        Period => '.' / '>',
        // `/` starts a text search in filtering mode, so it never reaches the
        // hint filter — but it is still a character the key reports.
        Slash => '/' / '?',
    }

    fn to_str(&self) -> String {
        match self {
            Key::AltLeft | Key::AltRight => "ALT".to_string(),
            Key::ControlLeft | Key::ControlRight => "CTRL".to_string(),
            Key::MetaLeft | Key::MetaRight => "META".to_string(),
            Key::ShiftLeft | Key::ShiftRight => "SHIFT".to_string(),
            Key::Space => "SPACE".to_string(),
            _ => self.to_char().to_string(),
        }
    }

    fn from_str(c: &str) -> Option<Self> {
        match c.to_uppercase().as_str() {
            "A" => Some(Key::KeyA),
            "B" => Some(Key::KeyB),
            "C" => Some(Key::KeyC),
            "D" => Some(Key::KeyD),
            "E" => Some(Key::KeyE),
            "F" => Some(Key::KeyF),
            "G" => Some(Key::KeyG),
            "H" => Some(Key::KeyH),
            "I" => Some(Key::KeyI),
            "J" => Some(Key::KeyJ),
            "K" => Some(Key::KeyK),
            "L" => Some(Key::KeyL),
            "M" => Some(Key::KeyM),
            "N" => Some(Key::KeyN),
            "O" => Some(Key::KeyO),
            "P" => Some(Key::KeyP),
            "Q" => Some(Key::KeyQ),
            "R" => Some(Key::KeyR),
            "S" => Some(Key::KeyS),
            "T" => Some(Key::KeyT),
            "U" => Some(Key::KeyU),
            "V" => Some(Key::KeyV),
            "W" => Some(Key::KeyW),
            "X" => Some(Key::KeyX),
            "Y" => Some(Key::KeyY),
            "Z" => Some(Key::KeyZ),
            "ALT" => Some(Key::AltLeft),
            "CTRL" => Some(Key::ControlLeft),
            "SHIFT" => Some(Key::ShiftLeft),
            "META" => Some(Key::MetaLeft),
            "SPACE" => Some(Key::Space),
            _ => None,
        }
    }

    fn right_alternative(&self) -> Option<Key> {
        match self {
            Key::AltLeft => Some(Key::AltRight),
            Key::ControlLeft => Some(Key::ControlRight),
            Key::ShiftLeft => Some(Key::ShiftRight),
            Key::ShiftRight => Some(Key::MetaRight),
            _ => None,
        }
    }
}

/// Characters that can reach the hint filter as a plain keystroke.
///
/// Mirrors the non-modifier branches of `Key::to_char()`. `/` is deliberately
/// absent: `KeyListener::handle_filter_key` intercepts it to start a text search, so
/// a hint labelled with it could never be typed. [`GridKeys`] takes the same set
/// plus `/`.
const TYPABLE_HINT_CHARS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789`-=[]\\;',.";

/// Bit for `c` in a 128-bit bitmap indexed by ASCII code point, or `0` for
/// non-ASCII — which can never be a hint key, and is ignored rather than
/// silently corrupting the byte-indexed alphabet.
const fn ascii_bit(c: char) -> u128 {
    if c.is_ascii() { 1u128 << (c as u8) } else { 0 }
}

/// [`TYPABLE_HINT_CHARS`] as a bitmap, so membership is a single `and`.
const TYPABLE_HINT_MASK: u128 = {
    let bytes = TYPABLE_HINT_CHARS.as_bytes();
    let mut mask = 0u128;
    let mut i = 0;
    while i < bytes.len() {
        mask |= ascii_bit(bytes[i] as char);
        i += 1;
    }
    mask
};

/// [`TYPABLE_HINT_MASK`] plus `/`, which the hint modes reserve for search but
/// the recursive grid has no binding for.
const TYPABLE_GRID_MASK: u128 = TYPABLE_HINT_MASK | ascii_bit('/');

/// Fallback alphabet when a configured one leaves too few usable keys.
const FALLBACK_ALPHABET: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";

/// Below this many distinct keys a mode cannot address its labels unambiguously.
const MIN_LEN: usize = 2;

/// The ordered set of keys used to label hints.
///
/// Normalized on construction: upper-cased, de-duplicated, and restricted to what
/// `MASK` can deliver. The mask is a type parameter rather than an argument, so
/// serde picks it from the field's type alone — the hint modes intercept `/` to
/// start a search, while the grid has no such binding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub struct HintKeys<const MASK: u128 = TYPABLE_HINT_MASK>(String);

/// The keys labelling the cells of a recursive grid, in reading order.
pub type GridKeys = HintKeys<TYPABLE_GRID_MASK>;

impl<const MASK: u128> HintKeys<MASK> {
    /// Upper-cases `raw` and drops what `MASK` cannot deliver, de-duplicating and
    /// warning about anything dropped; falls back to [`FALLBACK_ALPHABET`] when fewer
    /// than [`MIN_LEN`] keys remain.
    ///
    /// Always ASCII, which is what lets the label builders index the result as bytes.
    fn sanitize(raw: &str) -> String {
        // `seen` replaces a scan of the alphabet for every input character, and
        // `ignored` stays allocation-free unless something actually is dropped.
        let mut seen = 0u128;
        let mut ignored = String::new();
        let mut sanitized = String::with_capacity(raw.len());

        for c in raw.chars() {
            let c = c.to_ascii_uppercase();
            let bit = ascii_bit(c) & MASK;

            if bit == 0 {
                if !ignored.contains(c) {
                    ignored.push(c);
                }
            } else if seen & bit == 0 {
                seen |= bit;
                sanitized.push(c);
            }
        }

        if !ignored.is_empty() {
            log::warn!("Ignoring {ignored:?} in {raw:?}: not usable as a single keystroke key.");
        }

        if sanitized.len() < MIN_LEN {
            log::warn!(
                "{raw:?} does not provide at least {MIN_LEN} distinct usable keys, \
                 falling back to {FALLBACK_ALPHABET:?}."
            );
            return FALLBACK_ALPHABET.to_string();
        }

        sanitized
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Radix of the hint labels: how many distinct keys there are.
    pub fn base(&self) -> usize {
        self.0.len()
    }

    /// The key every padded label starts with, and the first key to press.
    pub fn first(&self) -> char {
        // Non-empty by construction.
        self.0.as_bytes().first().copied().unwrap_or(b'A') as char
    }

    /// Label of the `i`-th hint.
    ///
    /// Without `digits` the label is as short as possible; with `digits` it is
    /// zero-padded to a fixed width so that no label is a prefix of another.
    pub fn label_for_index(&self, i: usize, digits: Option<u32>) -> String {
        // The alphabet is ASCII, so byte indexing matches character indexing and
        // the label can be built in place without an intermediate buffer.
        let keys = self.0.as_bytes();
        let base = keys.len();

        if i == 0 && digits.is_none() {
            return (keys[0] as char).to_string();
        }

        // Width of the unpadded representation; `i == 0` needs no digits.
        let natural = if i == 0 { 0 } else { i.ilog(base) as usize + 1 };
        let width = natural.max(digits.unwrap_or(0) as usize);

        let mut label = String::with_capacity(width);
        let mut n = i;
        while n > 0 {
            label.push(keys[n % base] as char);
            n /= base;
        }
        while label.len() < width {
            label.push(keys[0] as char);
        }

        label
    }

    /// Shortest label width that can address `len` distinct hints.
    pub fn digits_for_len(&self, len: usize) -> u32 {
        if len <= 1 {
            1
        } else {
            (len - 1).ilog(self.base()) + 1
        }
    }
}

/// `new` and the default alphabet sit on the concrete instantiation rather than the
/// generic impl: a bare `HintKeys::new` cannot infer `MASK`, because a defaulted
/// const parameter is not applied to a path in expression position.
impl HintKeys<TYPABLE_HINT_MASK> {
    /// Plain uppercase ASCII letters.
    pub const DEFAULT_ALPHABET: &'static str = FALLBACK_ALPHABET;

    pub fn new(raw: &str) -> Self {
        Self(Self::sanitize(raw))
    }
}

impl Default for HintKeys<TYPABLE_HINT_MASK> {
    fn default() -> Self {
        Self(Self::DEFAULT_ALPHABET.to_string())
    }
}

impl<const MASK: u128> From<&str> for HintKeys<MASK> {
    fn from(raw: &str) -> Self {
        Self(Self::sanitize(raw))
    }
}

impl<const MASK: u128> From<String> for HintKeys<MASK> {
    fn from(raw: String) -> Self {
        Self::from(raw.as_str())
    }
}

impl<const MASK: u128> From<HintKeys<MASK>> for String {
    fn from(keys: HintKeys<MASK>) -> Self {
        keys.0
    }
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct KeyBinding {
    #[serde(with = "key_combo_format")]
    pub keys: Vec<Key>,
}

mod key_combo_format {
    use super::*;
    use serde::{Deserializer, Serializer};

    // --- Serialization: `Vec<Key>` -> e.g. "ALT + G" ---
    pub fn serialize<S>(keys: &[Key], serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let s = keys
            .iter()
            .map(|k| k.to_str())
            .collect::<Vec<_>>()
            .join(" + ");
        serializer.serialize_str(&s)
    }

    // --- Deserialization: e.g. "ALT + G" -> Vec<Key> ---
    pub fn deserialize<'de, D>(deserializer: D) -> Result<Vec<Key>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;
        s.split('+')
            .map(|part| {
                Key::from_str(part.trim())
                    .ok_or_else(|| serde::de::Error::custom(format!("Invalid key: {part}")))
            })
            .collect()
    }
}

/// Keys of the built-in menu rows, one per action.
///
/// They follow the same rules as workflow keys: plain strings matched as a
/// typed prefix, so letters have to be uppercase. The dashboard and image
/// menus share [`image_ocr`](Self::image_ocr).
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(default)]
pub struct KeyBindings {
    pub text: String,
    pub press: String,
    pub scroll_bar: String,
    pub input: String,
    pub image: String,
    pub element_explorer: String,
    pub image_ocr: String,
    pub copy: String,
    pub dictionary: String,
    pub split: String,
    pub scroll_down: String,
    pub scroll_up: String,
    pub scroll_increase: String,
    pub scroll_decrease: String,
    pub scroll_top: String,
    pub scroll_bottom: String,
}

impl Default for KeyBindings {
    fn default() -> Self {
        Self {
            text: "T".into(),
            press: "P".into(),
            scroll_bar: "S".into(),
            input: "I".into(),
            image: "M".into(),
            element_explorer: "E".into(),
            image_ocr: "O".into(),
            copy: "C".into(),
            dictionary: "D".into(),
            split: "S".into(),
            scroll_down: "J".into(),
            scroll_up: "K".into(),
            scroll_increase: "I".into(),
            scroll_decrease: "D".into(),
            scroll_top: "GG".into(),
            scroll_bottom: "󰘶G".into(),
        }
    }
}

/// Display text of the built-in menu rows, one per action, keyed like
/// [`KeyBindings`]. Any string is accepted; Nerd Font glyphs are fine.
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(default)]
pub struct MenuLabels {
    pub text: String,
    pub press: String,
    pub scroll_bar: String,
    pub input: String,
    pub image: String,
    pub element_explorer: String,
    pub image_ocr: String,
    pub copy: String,
    pub dictionary: String,
    pub split: String,
    pub scroll_down: String,
    pub scroll_up: String,
    pub scroll_increase: String,
    pub scroll_decrease: String,
    pub scroll_top: String,
    pub scroll_bottom: String,
}

impl Default for MenuLabels {
    fn default() -> Self {
        Self {
            text: "󰦨 Text".into(),
            press: "󰳽 Press".into(),
            scroll_bar: "󱕒 ScrollBar".into(),
            input: "󰊄 Input".into(),
            image: "󰋩 Image".into(),
            element_explorer: "󰙅 Element Explorer".into(),
            image_ocr: "󱄺 Image OCR".into(),
            copy: "⮺ Copy".into(),
            dictionary: "◫ Dictionary".into(),
            split: "󰃻 Split".into(),
            scroll_down: "> Down/Right".into(),
            scroll_up: "< Up/Left".into(),
            scroll_increase: "+ Distance Increase".into(),
            scroll_decrease: "- Distance Decrease".into(),
            scroll_top: "󰢦 Top".into(),
            scroll_bottom: "󰢢 Bottom".into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::GlyphlowConfig;
    use rstest::rstest;
    use std::collections::HashSet;

    #[test]
    fn test_key_combo_formatting() {
        let binding = KeyBinding {
            keys: vec![Key::ControlLeft, Key::ShiftLeft, Key::KeyZ],
        };

        let toml_str = toml::to_string(&binding).unwrap();
        assert_eq!(toml_str, "keys = \"CTRL + SHIFT + Z\"\n");

        let decoded: KeyBinding = toml::from_str(&toml_str).unwrap();
        assert_eq!(
            decoded.keys,
            vec![Key::ControlLeft, Key::ShiftLeft, Key::KeyZ]
        );
    }

    /// `to_char` and `shifted_char` are generated from one table, so this pins
    /// the layout itself: what each key reports, and what it reports with Shift
    /// held. `TYPABLE_HINT_CHARS` is derived from the same layout, which is why
    /// the digits and this punctuation have to stay usable as hint keys.
    #[rstest]
    #[case::letter_ignores_shift(Key::KeyQ, 'Q', 'Q')]
    #[case::first_digit(Key::Num1, '1', '!')]
    #[case::last_digit(Key::Num0, '0', ')')]
    #[case::grave(Key::Grave, '`', '~')]
    #[case::minus(Key::Minus, '-', '_')]
    #[case::equal(Key::Equal, '=', '+')]
    #[case::open_bracket(Key::BracketLeft, '[', '{')]
    #[case::close_bracket(Key::BracketRight, ']', '}')]
    #[case::backslash(Key::Backslash, '\\', '|')]
    #[case::semicolon(Key::Semicolon, ';', ':')]
    #[case::quote(Key::Quote, '\'', '"')]
    #[case::comma(Key::Comma, ',', '<')]
    #[case::period(Key::Period, '.', '>')]
    #[case::slash(Key::Slash, '/', '?')]
    // Not characters: they report a stand-in glyph instead. Shift has none, so
    // it falls back to the blank.
    #[case::backspace(Key::Backspace, BACKSPACE_CHAR, BACKSPACE_CHAR)]
    #[case::delete_reports_the_same(Key::Delete, BACKSPACE_CHAR, BACKSPACE_CHAR)]
    #[case::shift(Key::ShiftLeft, '󰘶', ' ')]
    // Everything else is blank.
    #[case::escape(Key::Escape, ' ', ' ')]
    #[case::space(Key::Space, ' ', ' ')]
    #[case::modifier(Key::MetaLeft, ' ', ' ')]
    fn to_char_and_shifted_char_follow_one_keyboard_layout(
        #[case] key: Key,
        #[case] plain: char,
        #[case] shifted: char,
    ) {
        assert_eq!(key.to_char(), plain, "to_char for {key:?}");
        assert_eq!(key.shifted_char(), shifted, "shifted_char for {key:?}");
    }

    /// Sanitizing is lenient on purpose: case is normalized, duplicates keep
    /// their first occurrence, and anything the key listener cannot report is
    /// dropped rather than rejected.
    #[rstest]
    #[case::case_is_normalized("asdfjkl;", "ASDFJKL;")]
    #[case::duplicates_keep_the_first_occurrence("aabcc", "ABC")]
    #[case::untypable_characters_are_dropped("a!b c\tdé", "ABCD")]
    #[case::digits_and_most_punctuation_are_valid("123;',.", "123;',.")]
    fn hint_keys_sanitizes_input(#[case] raw: &str, #[case] expected: &str) {
        assert_eq!(HintKeys::new(raw).as_str(), expected);
    }

    /// `/` starts a text search in filtering mode, so it never reaches the hint
    /// filter and must not be accepted as a hint key.
    #[test]
    fn test_hint_keys_rejects_slash() {
        let keys = HintKeys::new("asdfjkl/;");
        assert_eq!(keys.as_str(), "ASDFJKL;");
        assert!(!keys.as_str().contains('/'));

        // A slash-only alphabet leaves nothing usable, so the default is kept.
        assert_eq!(HintKeys::new("//").as_str(), HintKeys::DEFAULT_ALPHABET);
    }

    /// The bitmap must stay in sync with the readable list, and everything that
    /// can enter an alphabet must be ASCII — `label_for_index` indexes the
    /// alphabet as bytes, so a non-ASCII key would corrupt every label.
    #[test]
    fn test_typable_hint_chars_match_mask_and_are_ascii() {
        assert!(TYPABLE_HINT_CHARS.is_ascii());
        assert!(HintKeys::DEFAULT_ALPHABET.is_ascii());

        for c in TYPABLE_HINT_CHARS.chars() {
            assert_ne!(
                ascii_bit(c) & TYPABLE_HINT_MASK,
                0,
                "{c:?} is listed as typable but is missing from the mask"
            );
            // The leading 'A' guarantees the input is long enough to keep.
            assert!(
                HintKeys::new(&format!("A{c}")).as_str().contains(c),
                "{c:?} is listed as typable but was dropped by sanitizing"
            );
        }

        // Non-ASCII never makes it into an alphabet, so byte indexing is sound.
        for raw in ["é", "aé", "日本", "a\u{301}"] {
            assert!(
                HintKeys::new(raw).as_str().is_ascii(),
                "{raw:?} produced a non-ASCII alphabet"
            );
        }

        // The default must be a valid alphabet, not merely a string.
        assert_eq!(
            HintKeys::new(HintKeys::DEFAULT_ALPHABET),
            HintKeys::default()
        );
        assert!(HintKeys::default().base() >= MIN_LEN);
    }

    #[test]
    fn test_hint_keys_falls_back_when_unusable() {
        // A single key cannot tell hints apart, so the default is kept instead.
        for raw in ["", "a", "aa", "a!!a", "  "] {
            assert_eq!(
                HintKeys::new(raw),
                HintKeys::default(),
                "{raw:?} should fall back to the default alphabet"
            );
        }
        assert_eq!(HintKeys::default().as_str(), "ABCDEFGHIJKLMNOPQRSTUVWXYZ");
    }

    /// How a custom alphabet is laid out: 8 keys address 8 hints with a single
    /// keystroke, and the 9th hint starts the two-keystroke block.
    #[test]
    fn test_hint_keys_custom_alphabet_labels() {
        let keys = HintKeys::new("asdfjkl;");
        assert_eq!(keys.base(), 8);

        assert_eq!(keys.digits_for_len(8), 1);
        assert_eq!(keys.label_for_index(0, Some(1)), "A");
        assert_eq!(keys.label_for_index(7, Some(1)), ";");

        assert_eq!(keys.digits_for_len(9), 2);
        assert_eq!(keys.label_for_index(0, Some(2)), "AA");
        assert_eq!(keys.label_for_index(8, Some(2)), "AS");
        assert_eq!(keys.label_for_index(63, Some(2)), ";;");
    }

    /// The width needed is the smallest `d` with `base.pow(d) >= len`, so each
    /// alphabet flips to the next width exactly one hint past its capacity.
    #[rstest]
    // 26 keys: one keystroke covers 26 hints, two cover 676.
    #[case::letters_zero("ABCDEFGHIJKLMNOPQRSTUVWXYZ", 0, 1)]
    #[case::letters_one("ABCDEFGHIJKLMNOPQRSTUVWXYZ", 1, 1)]
    #[case::letters_at_capacity("ABCDEFGHIJKLMNOPQRSTUVWXYZ", 26, 1)]
    #[case::letters_one_past_capacity("ABCDEFGHIJKLMNOPQRSTUVWXYZ", 27, 2)]
    #[case::letters_two_digit_capacity("ABCDEFGHIJKLMNOPQRSTUVWXYZ", 676, 2)]
    #[case::letters_one_past_two_digit_capacity("ABCDEFGHIJKLMNOPQRSTUVWXYZ", 677, 3)]
    // 8 keys: one keystroke covers 8 hints, two cover 64.
    #[case::home_row_one("ASDFJKL;", 1, 1)]
    #[case::home_row_one_past_capacity("ASDFJKL;", 9, 2)]
    #[case::home_row_two_digit_capacity("ASDFJKL;", 64, 2)]
    #[case::home_row_one_past_two_digit_capacity("ASDFJKL;", 65, 3)]
    // 2 keys: every extra keystroke only doubles the reach.
    #[case::binary_at_capacity("JK", 2, 1)]
    #[case::binary_one_past_capacity("JK", 3, 2)]
    #[case::binary_two_digit_capacity("JK", 4, 2)]
    #[case::binary_one_past_two_digit_capacity("JK", 5, 3)]
    fn digits_for_len_is_the_smallest_sufficient_width(
        #[case] alphabet: &str,
        #[case] len: usize,
        #[case] expected: u32,
    ) {
        assert_eq!(HintKeys::new(alphabet).digits_for_len(len), expected);
    }

    /// `label_for_index` is written for speed (no intermediate buffer, exact
    /// capacity, O(1) alphabet lookup), so it must still agree exactly with the
    /// straightforward reference implementation it replaced.
    #[test]
    fn test_label_for_index_matches_reference() {
        fn reference(keys: &[char], i: usize, digits: Option<u32>) -> String {
            if i == 0 && digits.is_none() {
                return keys[0].to_string();
            }
            let mut n = i;
            let mut result = Vec::new();
            while n > 0 {
                result.push(keys[n % keys.len()]);
                n /= keys.len();
            }
            if let Some(digits) = digits {
                while result.len() < digits as usize {
                    result.push(keys[0]);
                }
            }
            result.into_iter().collect()
        }

        for raw in [
            "asdfjkl;",
            "jk",
            "a;",
            "0123456789",
            "ABCDEFGHIJKLMNOPQRSTUVWXYZ",
        ] {
            let keys = HintKeys::new(raw);
            let chars = keys.as_str().chars().collect::<Vec<_>>();
            assert_eq!(chars.len(), keys.base());

            for digits in [None, Some(1), Some(2), Some(3), Some(5)] {
                for i in 0..256 {
                    assert_eq!(
                        keys.label_for_index(i, digits),
                        reference(&chars, i, digits),
                        "mismatch for {raw:?} at i = {i}, digits = {digits:?}"
                    );
                }
            }
        }
    }

    /// Fixed width matters: without it one label would be a prefix of another,
    /// which makes filtering ambiguous.
    #[test]
    fn test_hint_keys_labels_are_unique_and_fixed_width() {
        for raw in ["asdfjkl;", "jk", "0123456789", "ABCDEFGHIJKLMNOPQRSTUVWXYZ"] {
            let keys = HintKeys::new(raw);
            let alphabet = keys.as_str();

            for len in 1..=(keys.base() * keys.base() + 1) {
                let digits = keys.digits_for_len(len);
                let labels = (0..len)
                    .map(|i| keys.label_for_index(i, Some(digits)))
                    .collect::<HashSet<_>>();

                assert_eq!(
                    labels.len(),
                    len,
                    "labels for {len} hints over {alphabet:?} are not unique: {labels:?}"
                );
                for label in &labels {
                    assert_eq!(
                        label.chars().count(),
                        digits as usize,
                        "label {label:?} is not {digits} characters wide"
                    );
                    assert!(
                        label.chars().all(|c| alphabet.contains(c)),
                        "label {label:?} uses a key outside of {alphabet:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn test_key_bindings_toml() {
        // Missing table keeps every default.
        let config: GlyphlowConfig = toml::from_str("").unwrap();
        assert_eq!(config.keybindings, KeyBindings::default());
        assert_eq!(config.keybindings.scroll_top, "GG");
        assert_eq!(config.keybindings.scroll_bottom, "󰘶G");

        // A partial table overrides only the fields it names.
        let config: GlyphlowConfig =
            toml::from_str("[keybindings]\npress = \"Q\"\nscroll_top = \"T\"\n").unwrap();
        assert_eq!(config.keybindings.press, "Q");
        assert_eq!(config.keybindings.scroll_top, "T");
        assert_eq!(config.keybindings.text, "T");

        // Round trip preserves the configured values.
        let toml_str = toml::to_string(&config).unwrap();
        assert!(toml_str.contains("[keybindings]"));
        assert_eq!(
            toml::from_str::<GlyphlowConfig>(&toml_str)
                .unwrap()
                .keybindings,
            config.keybindings
        );
    }

    #[test]
    fn test_menu_labels_toml() {
        // Missing table keeps every default.
        let config: GlyphlowConfig = toml::from_str("").unwrap();
        assert_eq!(config.menu_labels, MenuLabels::default());
        assert_eq!(config.menu_labels.press, "󰳽 Press");

        // A partial table overrides only the fields it names.
        let config: GlyphlowConfig =
            toml::from_str("[menu_labels]\npress = \"Click\"\ncopy = \"Copy\"\n").unwrap();
        assert_eq!(config.menu_labels.press, "Click");
        assert_eq!(config.menu_labels.copy, "Copy");
        assert_eq!(config.menu_labels.text, "󰦨 Text");

        // Round trip preserves the configured labels.
        let toml_str = toml::to_string(&config).unwrap();
        assert!(toml_str.contains("[menu_labels]"));
        assert_eq!(
            toml::from_str::<GlyphlowConfig>(&toml_str)
                .unwrap()
                .menu_labels,
            config.menu_labels
        );
    }

    #[test]
    fn test_hint_keys_toml() {
        let config: GlyphlowConfig = toml::from_str(r#"hint_keys = "asdfjkl;""#).unwrap();
        assert_eq!(config.hint_keys.as_str(), "ASDFJKL;");
        assert_eq!(config.hint_keys.base(), 8);
        assert_eq!(config.hint_keys.first(), 'A');

        // Unusable values are normalized instead of failing the whole config.
        let config: GlyphlowConfig = toml::from_str(r#"hint_keys = "aaaa""#).unwrap();
        assert_eq!(config.hint_keys, HintKeys::default());

        // Missing field keeps the default alphabet.
        let config: GlyphlowConfig = toml::from_str("").unwrap();
        assert_eq!(config.hint_keys, HintKeys::default());

        // Round trip preserves the normalized value.
        let config = GlyphlowConfig {
            hint_keys: HintKeys::new("asdfjkl;"),
            ..Default::default()
        };
        let toml_str = toml::to_string(&config).unwrap();
        assert!(toml_str.contains("hint_keys = \"ASDFJKL;\""));
        assert_eq!(
            toml::from_str::<GlyphlowConfig>(&toml_str)
                .unwrap()
                .hint_keys,
            config.hint_keys
        );
    }
}
