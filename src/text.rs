//! Unicode 16 text preparation for word-based fingerprints.

use caseless::Caseless;
use std::borrow::Cow;
use unicode_general_category::{get_general_category, GeneralCategory::*};
use unicode_normalization::{is_nfkc_quick, IsNormalized, UnicodeNormalization};

// Python's Unicode \w includes letters, numbers and the underscore.
fn is_word(c: char) -> bool {
    if c.is_ascii() {
        return c.is_ascii_alphanumeric() || c == '_';
    }
    matches!(
        get_general_category(c),
        UppercaseLetter
            | LowercaseLetter
            | TitlecaseLetter
            | ModifierLetter
            | OtherLetter
            | DecimalNumber
            | LetterNumber
            | OtherNumber
    )
}

fn fold(input: &str) -> Cow<'_, str> {
    if input.is_ascii() {
        return if input.bytes().any(|b| b.is_ascii_uppercase()) {
            Cow::Owned(input.to_ascii_lowercase())
        } else {
            Cow::Borrowed(input)
        };
    }

    let mut out = String::with_capacity(input.len());
    let mut push = |c: char| {
        // Full case folding is context independent and can expand a scalar.
        if c.is_ascii() {
            out.push(c.to_ascii_lowercase());
        } else {
            out.extend(std::iter::once(c).default_case_fold());
        }
    };
    // Check the whole input before folding. A following mark can compose
    // with an ASCII starter, and a Maybe result still requires full NFKC.
    if is_nfkc_quick(input.chars()) == IsNormalized::Yes {
        input.chars().for_each(&mut push);
    } else {
        input.nfkc().for_each(&mut push);
    }
    Cow::Owned(out)
}

/// Pass the normalized words to `fingerprint` once if there are at least three.
pub fn with_words<T>(input: &str, fingerprint: impl FnOnce(&[&str]) -> T) -> Option<T> {
    let folded = fold(input);
    let words: Vec<_> = folded
        .split(|c| !is_word(c))
        .filter(|s| !s.is_empty())
        .collect();
    (words.len() >= 3).then(|| fingerprint(&words))
}

#[cfg(test)]
mod tests {
    use super::with_words;
    fn hash(input: &str) -> Option<String> {
        with_words(input, |words| words.join(" "))
    }

    #[test]
    fn fewer_than_three_words_yields_none() {
        for input in ["", " , — !", "um_dois", "Só duas!", "um_dois ３"] {
            assert_eq!(hash(input), None);
        }
        assert!(hash("um_dois, ３—東京").is_some());
    }

    #[test]
    fn keeps_unicode_words_and_underscores() {
        assert_eq!(
            with_words("Olá_mundo! １２３  東京—Straße", |words| words
                .join(" "))
            .as_deref(),
            Some("olá_mundo 123 東京 strasse")
        );
    }

    #[test]
    fn ascii_keeps_duplicates_underscores_and_order() {
        assert_eq!(
            hash("_ONE,Two\0two 42!").as_deref(),
            Some("_one two two 42")
        );
        assert_eq!(hash("one_one\r\ntwo\t3").as_deref(), Some("one_one two 3"));
        assert_eq!(with_words("a_b!c", |_| panic!("too few words")), None::<()>);
    }

    #[test]
    fn normalizes_across_ascii_boundaries_before_folding() {
        for (input, expected) in [
            ("Cafe\u{301}  A\u{30a}  B", "café å b"),
            ("ÍNDIA Straße İx ΣΟΣ", "índia strasse i x σοσ"),
            ("a\u{a0}b ﬃ Ⅲ Ａ＿Ｂ", "a b ffi iii a_b"),
            ("É×e÷µ １ ３", "é e μ 1 3"),
            ("a \u{1100}\u{1161}\u{11a8} b", "a 각 b"),
        ] {
            assert_eq!(hash(input).as_deref(), Some(expected), "{input:?}");
        }
    }

    #[test]
    fn normalize_before_comparing_text() {
        let signature = hash(&"Ａção Straße, CAFÉ １２３. ".repeat(14));
        assert!(signature.is_some());
        assert_eq!(signature, hash(&"ação strasse cafe\u{301} 123 ".repeat(14)));
    }
}

#[test]
fn normalization_and_word_tables_share_unicode_16() {
    // U+A7F1 is unassigned in Unicode 16, but newer NFKC tables map it to S.
    assert_eq!(with_words("a b \u{a7f1}", |_| ()), None);
    // U+1C89 was added to Unicode 16 with a lowercase form at U+1C8A.
    assert_eq!(
        with_words("a b \u{1c89}", |words| words.join(" ")).as_deref(),
        Some("a b \u{1c8a}")
    );
}
