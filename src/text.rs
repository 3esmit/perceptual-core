//! Text preparation shared by the original PhotoPrism similarity worker.

use caseless::Caseless;
use unicode_general_category::{get_general_category, GeneralCategory::*};
use unicode_normalization::UnicodeNormalization;

// Python's Unicode \w includes letters, numbers and the underscore.
fn is_word(c: char) -> bool {
    c == '_'
        || matches!(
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

// Keep all word slices borrowed from a single normalized string.
pub fn with_words<T>(input: &str, fingerprint: impl FnOnce(&[&str]) -> T) -> Option<T> {
    let folded: String = input.nfkc().default_case_fold().collect();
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
    fn normalize_before_comparing_text() {
        let signature = hash(&"Ａção Straße, CAFÉ １２３. ".repeat(14));
        assert!(signature.is_some());
        assert_eq!(signature, hash(&"ação strasse cafe\u{301} 123 ".repeat(14)));
    }
}
