//! Properties of every reading, over random text from the input alphabet.

use proptest::prelude::*;
use watad_kitaba::{check, convert};

/// Pieces of text. Most are a letter with a mark, so that most texts have a
/// reading; the last few are single characters, so that some do not. A few
/// are words of the lexical table, so that its steps meet the others.
const PIECES: [&str; 46] = [
    "هَذَا",
    "عَمْرٌو",
    "أُولَئِكَ",
    "اللَّهِ",
    "هُ",
    "هِ",
    "قَ",
    "مِ",
    "لُ",
    "بَ",
    "وَ",
    "يَ",
    "فَ",
    "كَ",
    "لِ",
    "بِ",
    "دْ",
    "لْ",
    "وْ",
    "يْ",
    "نْ",
    "قَّ",
    "لَّ",
    "مٌ",
    "بٍ",
    "بًا",
    "تًى",
    "ا",
    "ا",
    "ى",
    "و",
    "ي",
    "ال",
    "ٱل",
    "آ",
    "إ",
    "هَٰ",
    " ",
    " ",
    " ",
    "ل",
    "\u{64E}",
    "\u{651}",
    "\u{652}",
    "\u{640}",
    "x",
];

/// Characters the converter passes over without a step.
fn skipped(text: &str) -> bool {
    text.chars().all(|c| c == ' ' || c == '\u{640}')
}

proptest! {
    #[test]
    fn a_reading_covers_the_text_in_order_and_replays(
        picks in prop::collection::vec(0..PIECES.len(), 0..12),
        choices in prop::collection::vec(0..3u8, 0..3),
    ) {
        let text: String = picks.iter().map(|p| PIECES[*p]).collect();
        match convert(&text, &choices) {
            Err(error) => {
                prop_assert!(error.start <= error.end && error.end <= text.len());
                prop_assert!(text.is_char_boundary(error.start) && text.is_char_boundary(error.end));
            }
            Ok(reading) => {
                prop_assert!(check(&text, &reading));
                // Steps tile the letters: each starts where the one before
                // started or ended, with only spaces and tatweel between.
                let mut at = 0;
                let mut start = 0;
                for step in &reading.steps {
                    prop_assert!(step.start < step.end);
                    if step.start != start || at == 0 {
                        prop_assert!(step.start >= at);
                        prop_assert!(skipped(&text[at..step.start]));
                        start = step.start;
                        at = step.end;
                    }
                    prop_assert_eq!(step.end, at);
                }
                prop_assert!(skipped(&text[at..]));
                for site in &reading.sites {
                    prop_assert!(reading.steps.iter().any(|s| (s.start, s.end) == (site.start, site.end)));
                }
            }
        }
    }
}

proptest! {
    /// Any string of Arabic letters, marks, spaces and the markers of the
    /// lexical table converts without a panic, and a reading replays.
    #[test]
    fn any_arabic_text_converts_without_a_panic(
        chars in prop::collection::vec(
            prop_oneof![
                prop::char::range('\u{621}', '\u{671}'),
                prop::sample::select(vec![' ', '*', '-', '+', 'x']),
            ],
            0..16,
        ),
    ) {
        let text: String = chars.into_iter().collect();
        if let Ok(reading) = convert(&text, &[]) {
            prop_assert!(check(&text, &reading));
        }
    }
}
