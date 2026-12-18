//! Arabic letters folded to one form, so a search finds a name whatever hamza or letter variant
//! was typed (#personal).
//!
//! Folding is one char for one char, so a match's indices stay the name's own: the marks and
//! highlights of a folded name point at the same bytes as the name written.

use std::borrow::Cow;

/// `c` folded: the alef of any hamza, the `ي` a dotless `ى` stands for, the `ه` a `ة` sounds as,
/// and the seat letters of `ؤ` and `ئ` as their letters.
pub const fn fold_char(c: char) -> char {
    match c {
        '\u{622}' | '\u{623}' | '\u{625}' | '\u{671}' => '\u{627}', // آ أ إ ٱ -> ا
        '\u{649}' => '\u{64a}',                                     // ى -> ي
        '\u{629}' => '\u{647}',                                     // ة -> ه
        '\u{624}' => '\u{648}',                                     // ؤ -> و
        '\u{626}' => '\u{64a}',                                     // ئ -> ي
        _ => c,
    }
}

/// `s` with every Arabic letter folded ([`fold_char`]); borrowed when nothing changes.
pub fn fold(s: &str) -> Cow<'_, str> {
    if s.chars().any(|c| fold_char(c) != c) {
        Cow::Owned(s.chars().map(fold_char).collect())
    } else {
        Cow::Borrowed(s)
    }
}

/// A search's text, folded and without what a name never spells: the harakat (only the query is
/// stripped, so a name keeps its own chars and the match's indices stay its own), the tatweel.
pub fn fold_query(s: &str) -> Cow<'_, str> {
    let folded = fold(s);
    if folded
        .chars()
        .any(|c| matches!(c, '\u{64b}'..='\u{65f}' | '\u{670}' | '\u{640}'))
    {
        Cow::Owned(
            folded
                .chars()
                .filter(|c| !matches!(c, '\u{64b}'..='\u{65f}' | '\u{670}' | '\u{640}'))
                .collect(),
        )
    } else {
        folded
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hamzas_and_variants_meet() {
        for (typed, name) in [
            ("احمد", "أحمد.txt"),
            ("إبراهيم", "ابراهيم"),
            ("آدم", "ادم"),
            ("مصطفي", "مصطفى"),
            ("كلية", "كلية"),
            ("مسؤول", "مسوول"),
        ] {
            assert_eq!(fold(typed), fold(name), "{typed} vs {name}");
        }
    }

    #[test]
    fn harakat_and_tatweel_are_left_out_of_the_query() {
        assert_eq!(fold_query("مُحَمَّد"), "محمد");
        assert_eq!(fold_query("مـحـمـد"), "محمد");
    }

    #[test]
    fn folding_keeps_one_char_for_one() {
        for s in ["أحمد", "إبراهيم", "مصطفى", "مُحَمَّد"] {
            assert_eq!(fold(s).chars().count(), s.chars().count());
        }
    }
}
