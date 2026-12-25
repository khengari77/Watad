//! Text with missing marks: every beat string that a vocalization of it may
//! give, held as a small automaton rather than listed.
//!
//! [`skeleton`] reads a hemistich whose marks may be missing anywhere. The
//! marks that are written are taken as right; a missing mark may be any mark
//! [`crate::convert`] reads except the dagger alif, with one more limit: a
//! word's first letter is not given a missing sukun or shadda. Each letter
//! then gives one of a few beat strings, by the constraints of the spec's
//! section "Missing marks" (U1–U8). The set is sound relative to
//! [`crate::convert`]: for every vocalization the input contract allows that
//! `convert` reads, under every choice vector, the beats are in the set.
//! The set is an over-approximation: most of its strings are no reading.
//!
//! Nothing here is a reading. [`Skeleton`] answers only whether a beat string
//! is in the set, one beat at a time, so that the set can be intersected with
//! a meter's language without listing it.

use watad_types::Beat;

use crate::{
    Edit, Error, Fault, LEXICON, Letter, Mark, Mold, WASLA, clitic, letters, molds, refused,
};

/// A beat string one letter may give: up to three beats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Piece {
    /// The first `len` are the beats; the rest are ساكن.
    beats: [Beat; 3],
    len: u8,
    /// The first beat is the ساكن half of a doubled letter.
    shadda: bool,
    /// The last beat may be a long vowel (U7).
    long: bool,
}

const NONE: Piece = Piece {
    beats: [Beat::Sakin; 3],
    len: 0,
    shadda: false,
    long: false,
};

impl Piece {
    /// The piece written in `/` and `0`.
    fn of(text: &str, shadda: bool, long: bool) -> Piece {
        let mut piece = Piece {
            shadda,
            long,
            ..NONE
        };
        for c in text.chars() {
            piece.beats[usize::from(piece.len)] = if c == '/' {
                Beat::Mutaharrik
            } else {
                Beat::Sakin
            };
            piece.len += 1;
        }
        piece
    }

    fn beat(self, i: u8) -> Beat {
        self.beats[usize::from(i)]
    }

    fn ends_still(self) -> bool {
        self.len > 0 && self.beat(self.len - 1) == Beat::Sakin
    }

    /// The piece with its last ساكن dropped (U6: a long vowel before همزة
    /// الوصل) or turned متحرك (any other ساكن there). Only for a piece that
    /// [`Piece::ends_still`].
    fn joined(self) -> [Piece; 2] {
        let last = usize::from(self.len - 1);
        let dropped = Piece {
            len: self.len - 1,
            long: false,
            ..self
        };
        let mut moved = Piece {
            long: false,
            ..self
        };
        moved.beats[last] = Beat::Mutaharrik;
        [dropped, moved]
    }

    /// The piece with a long ساكن after it (U8: an added letter).
    fn added(self) -> Piece {
        Piece {
            len: self.len + 1,
            long: true,
            ..self
        }
    }
}

/// A letter of one way of reading a word: its letter, whether its marks are
/// all known, and whether the lexical table reads a letter after it.
#[derive(Debug, Clone, Copy)]
struct Sign {
    letter: Letter,
    /// The marks are the letter's whole marks (they come from an entry of
    /// the lexical table), not only the written ones.
    fixed: bool,
    added: bool,
}

/// One word: each way of reading it (U8), as the beat strings of each of
/// its letters.
#[derive(Debug, Clone)]
struct Word {
    /// The word's number in the hemistich, counted as [`crate::convert`]
    /// counts it.
    number: usize,
    ways: Vec<Vec<Vec<Piece>>>,
}

/// The beat strings a hemistich with missing marks may give. See the module
/// documentation.
#[derive(Debug, Clone)]
pub struct Skeleton {
    words: Vec<Word>,
    markable: usize,
    unmarked: usize,
}

/// What came before, for U7.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Last {
    Open,
    Moving,
    Still { long: bool, word: usize },
}

/// A place in the automaton: inside piece `p` of letter `k` of way `v` of
/// word `w`, with `o` beats of it read. `w` equal to the number of words is
/// the end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Place {
    w: usize,
    v: usize,
    k: usize,
    p: usize,
    o: u8,
    last: Last,
    /// Two ساكن letters have met (U7): no beat may follow.
    ended: bool,
}

/// The places a prefix of beats can reach. Empty when no string of the set
/// starts with that prefix.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct States(Vec<Place>);

impl States {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// The set of beat strings `text` may give with its missing marks filled in.
/// The text has the alphabet of [`crate::convert`]. Its errors: a character
/// outside the alphabet ([`Fault::Unknown`]); a mark with no letter, a
/// repeated mark, or written marks that [`crate::convert`] never reads on
/// that letter, whatever is added ([`Fault::Marks`]); a word that
/// [`crate::convert`] refuses by its letters whatever its marks
/// ([`Fault::Unsupported`]).
pub fn skeleton(text: &str) -> Result<Skeleton, Error> {
    let letters = letters(text)?;
    for l in &letters {
        if !readable(l) {
            return Err(l.fault(Fault::Marks));
        }
    }
    let words: Vec<&[Letter]> = letters.chunk_by(|a, b| a.word == b.word).collect();
    let mut ways: Vec<Vec<Vec<Sign>>> = Vec::new();
    for word in &words {
        let mut out = lexical(word);
        if !refused(word) {
            out.push(word.iter().map(|l| sign(*l)).collect());
        }
        if out.is_empty() {
            return Err(Error {
                fault: Fault::Unsupported,
                start: word[0].start,
                end: word[word.len() - 1].end,
            });
        }
        ways.push(out);
    }
    // The first letter of each word, the same in every way of reading it.
    let firsts: Vec<Letter> = words.iter().map(|w| w[0]).collect();
    let last = words.len().saturating_sub(1);
    let words = ways
        .iter()
        .enumerate()
        .map(|(w, ways)| Word {
            number: firsts[w].word,
            ways: ways
                .iter()
                .map(|signs| {
                    let place = Context {
                        signs,
                        start: w == 0,
                        end: w == last,
                        next: firsts.get(w + 1).copied(),
                    };
                    (0..signs.len()).map(|k| place.pieces(k)).collect()
                })
                .collect(),
        })
        .collect();
    Ok(Skeleton {
        words,
        markable: letters.iter().filter(|l| markable(l)).count(),
        unmarked: letters
            .iter()
            .filter(|l| markable(l) && l.mark == Mark::None && !l.shadda && !l.dagger)
            .count(),
    })
}

/// A letter that can carry a mark: any but ا, ٱ, ى and آ.
fn markable(l: &Letter) -> bool {
    !matches!(l.base, 'ا' | WASLA | 'ى' | 'آ')
}

/// False if [`crate::convert`] refuses the letter's written marks whatever
/// marks are added to them.
fn readable(l: &Letter) -> bool {
    match l.base {
        'ا' | WASLA | 'آ' => l.mark == Mark::None && !l.shadda && !l.dagger,
        'ى' => l.mark == Mark::None && !l.shadda,
        _ => match l.mark {
            Mark::Sukun => !l.shadda && !l.dagger,
            Mark::Tanwin(_) => !l.dagger,
            Mark::Vowel(v) => !l.dagger || v == crate::Vowel::Fatha,
            Mark::None => true,
        },
    }
}

fn sign(letter: Letter) -> Sign {
    Sign {
        letter,
        fixed: false,
        added: false,
    }
}

/// The ways of reading `word` by an entry of the lexical table: every entry
/// its letters fit, by themselves or behind one or more of أ و ف ب ك ل, with
/// the written marks among the entry's. A letter the entry does not read is
/// left out; the others take the entry's marks.
fn lexical(word: &[Letter]) -> Vec<Vec<Sign>> {
    let mut out = Vec::new();
    if word.iter().any(|l| l.dagger) {
        return out;
    }
    for at in 0..word.len() {
        let before = at.checked_sub(1).map(|b| word[b].base);
        if before.is_some_and(|c| !clitic(c)) {
            break;
        }
        let rest = &word[at..];
        for entry in &LEXICON {
            let molds = molds(entry.written);
            let article = molds.first().is_some_and(|m| m.letter.base == 'ا');
            let mut fitting = vec![&molds[..]];
            // Behind لِ the article loses its ا: لِلرَّحْمَنِ.
            if before == Some('ل') && article {
                fitting.push(&molds[1..]);
            }
            for molds in fitting {
                if fits(rest, molds) {
                    let mut signs: Vec<Sign> = word[..at].iter().map(|l| sign(*l)).collect();
                    for (l, m) in rest.iter().zip(molds) {
                        if m.edit == Edit::Silent {
                            continue;
                        }
                        let mut letter = *l;
                        if !m.free {
                            letter.mark = m.letter.mark;
                            letter.shadda = m.letter.shadda;
                        }
                        signs.push(Sign {
                            letter,
                            fixed: !m.free,
                            added: m.edit == Edit::Added,
                        });
                    }
                    out.push(signs);
                }
            }
        }
    }
    out
}

/// True if `word` is the letters of `molds` and each written mark is the
/// entry's, where the entry fixes the marks.
fn fits(word: &[Letter], molds: &[Mold]) -> bool {
    let base = |l: &Letter| if l.base == WASLA { 'ا' } else { l.base };
    word.len() == molds.len()
        && word.iter().zip(molds).all(|(l, m)| {
            let mark = l.mark == Mark::None || l.mark == m.letter.mark;
            let shadda = !l.shadda || m.letter.shadda;
            base(l) == base(&m.letter) && (m.free || (mark && shadda))
        })
}

/// The whole marks a consonant may have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Class {
    /// No mark.
    Bare,
    Vowel,
    ShaddaVowel,
    Sukun,
    Tanwin,
    ShaddaTanwin,
}

/// Where the letters of one way of reading a word stand.
struct Context<'a> {
    signs: &'a [Sign],
    /// The word is the first of the hemistich.
    start: bool,
    /// The word is the last.
    end: bool,
    /// The first letter of the next word.
    next: Option<Letter>,
}

/// An unmarked ا or ى, as [`crate::convert`] reads `alif`.
fn alif(l: &Letter) -> bool {
    matches!(l.base, 'ا' | 'ى') && l.mark == Mark::None && !l.shadda && !l.dagger
}

/// همزة الوصل when it opens a word.
fn wasl(l: &Letter) -> bool {
    matches!(l.base, 'ا' | WASLA) && l.mark == Mark::None && !l.shadda && !l.dagger
}

impl Context<'_> {
    /// The letter `n` places after letter `k`, where `k + n` is at most the
    /// word's length: past its last letter, the next word's first.
    fn after(&self, k: usize, n: usize) -> Option<Letter> {
        match self.signs.get(k + n) {
            Some(s) => Some(s.letter),
            None => self.next,
        }
    }

    /// U6: letter `k` is the last one read in its word, or is followed only
    /// by an unmarked ا or ى, and the next letter is همزة الوصل.
    fn joins(&self, k: usize) -> bool {
        let after = match self.signs.get(k + 1) {
            None => 1,
            Some(s) if alif(&s.letter) => 2,
            Some(_) => return false,
        };
        self.after(k, after).is_some_and(|l| wasl(&l))
    }

    /// The beat strings letter `k` may give.
    fn pieces(&self, k: usize) -> Vec<Piece> {
        let sign = self.signs[k];
        let l = sign.letter;
        let first = k == 0;
        let last = k + 1 == self.signs.len();
        let joins = self.joins(k);
        let mut out = Vec::new();
        match l.base {
            // U5.
            'ا' if first => out.push(if self.start {
                Piece::of("/", false, false)
            } else {
                NONE
            }),
            'ا' => {
                out.push(Piece::of("0", false, true));
                let clitics = self.signs[..k].iter().all(|s| clitic(s.letter.base));
                if last || clitics {
                    out.push(NONE);
                }
            }
            WASLA => out.push(if first && self.start {
                Piece::of("/", false, false)
            } else {
                NONE
            }),
            'ى' => {
                out.push(Piece::of("0", false, true));
                if last {
                    out.push(NONE);
                }
            }
            'آ' => out.push(Piece::of("/0", false, true)),
            _ => {
                for class in self.classes(k) {
                    self.consonant(k, class, &mut out);
                }
            }
        }
        // U6.
        if joins && !sign.added {
            let still: Vec<Piece> = out.iter().copied().filter(|p| p.ends_still()).collect();
            for p in still {
                out.extend(p.joined());
            }
        }
        // U8.
        if sign.added {
            out = out.into_iter().map(Piece::added).collect();
        }
        out.sort();
        out.dedup();
        out
    }

    /// U1 to U4: the whole marks consonant `k` may have.
    fn classes(&self, k: usize) -> Vec<Class> {
        let sign = self.signs[k];
        let l = sign.letter;
        let written = match (l.mark, l.shadda) {
            (Mark::None, false) => Class::Bare,
            (Mark::None, true) => Class::ShaddaVowel,
            (Mark::Vowel(_), false) => Class::Vowel,
            (Mark::Vowel(_), true) => Class::ShaddaVowel,
            (Mark::Sukun, _) => Class::Sukun,
            (Mark::Tanwin(_), false) => Class::Tanwin,
            (Mark::Tanwin(_), true) => Class::ShaddaTanwin,
        };
        if sign.fixed {
            return vec![written];
        }
        let first = k == 0;
        // U4: tanwin only on the last letter of a word, or before the ا or ى
        // that ends it.
        let seat = match self.signs.get(k + 1) {
            None => true,
            Some(s) => alif(&s.letter) && k + 2 == self.signs.len(),
        };
        let all = [
            Class::Bare,
            Class::Vowel,
            Class::ShaddaVowel,
            Class::Sukun,
            Class::Tanwin,
            Class::ShaddaTanwin,
        ];
        all.into_iter()
            .filter(|c| {
                // U1: the written marks are kept.
                let keeps = matches!(
                    (l.mark, *c),
                    (Mark::None, _)
                        | (Mark::Vowel(_), Class::Vowel | Class::ShaddaVowel)
                        | (Mark::Sukun, Class::Sukun)
                        | (Mark::Tanwin(_), Class::Tanwin | Class::ShaddaTanwin)
                );
                let shadda = matches!(c, Class::ShaddaVowel | Class::ShaddaTanwin);
                let keeps = keeps && (!l.shadda || shadda) && !(l.shadda && *c == Class::Bare);
                // U3: no missing sukun or shadda on a word's first letter.
                let opens = !first
                    || ((*c != Class::Sukun || l.mark == Mark::Sukun) && (!shadda || l.shadda));
                let tanwin = matches!(c, Class::Tanwin | Class::ShaddaTanwin);
                let placed = !tanwin || matches!(l.mark, Mark::Tanwin(_)) || seat;
                // U2: no dagger alif is added, and one that is written is
                // read with a fatha or with no vowel.
                let dagger =
                    !l.dagger || matches!(c, Class::Bare | Class::Vowel | Class::ShaddaVowel);
                keeps && opens && placed && dagger
            })
            .collect()
    }

    /// U5: the beat strings of consonant `k` with whole marks `class`.
    fn consonant(&self, k: usize, class: Class, out: &mut Vec<Piece>) {
        let l = self.signs[k].letter;
        let first = k == 0;
        let last = k + 1 == self.signs.len();
        let weak = matches!(l.base, 'و' | 'ي');
        let prev = k.checked_sub(1).map(|p| self.signs[p].letter);
        let next = self.signs.get(k + 1).map(|s| s.letter);
        // The vowel may be lengthened: هاء الضمير (K18) or the end of the
        // hemistich (K17).
        let sila = l.base == 'ه' && last && !first && self.next.is_some_and(|n| !wasl(&n));
        let lengthened = sila || (self.end && last);
        match class {
            Class::Vowel | Class::ShaddaVowel => {
                let doubled = class == Class::ShaddaVowel;
                let (short, long) = if doubled { ("0/", "0/0") } else { ("/", "/0") };
                if l.dagger {
                    out.push(Piece::of(long, doubled, true));
                } else {
                    out.push(Piece::of(short, doubled, false));
                    if lengthened {
                        out.push(Piece::of(long, doubled, false));
                    }
                }
            }
            Class::Sukun => out.push(Piece::of("0", false, weak)),
            Class::Tanwin => out.push(Piece::of("/0", false, false)),
            Class::ShaddaTanwin => out.push(Piece::of("0/0", true, false)),
            Class::Bare if l.dagger => {
                if !weak {
                    out.push(Piece::of("/0", false, true));
                } else if !first {
                    out.push(Piece::of("0", false, true));
                }
            }
            Class::Bare => {
                let wasl_before = prev.is_some_and(|p| matches!(p.base, 'ا' | WASLA));
                let article = l.base == 'ل' && prev.is_some_and(|p| p.base == 'ل');
                let implied = l.base == 'إ' || next.is_some_and(|n| alif(&n));
                if implied {
                    out.push(Piece::of("/", false, false));
                }
                if wasl_before || article || (weak && !first) {
                    out.push(Piece::of("0", false, weak));
                }
                if l.base == 'ل' && (wasl_before || article) && next.is_some() {
                    out.push(NONE);
                }
            }
        }
    }
}

impl Skeleton {
    /// The letters of the text that can carry a mark: all but ا, ٱ, ى and
    /// آ.
    pub fn markable(&self) -> usize {
        self.markable
    }

    /// Those of [`Skeleton::markable`] that carry none.
    pub fn unmarked(&self) -> usize {
        self.unmarked
    }

    /// The places before the first beat.
    pub fn start(&self) -> States {
        let mut out = Vec::new();
        self.enter_word(0, Last::Open, false, &mut out);
        out.sort();
        out.dedup();
        States(out)
    }

    /// The places after one more beat.
    pub fn step(&self, states: &States, beat: Beat) -> States {
        let mut out = Vec::new();
        for place in &states.0 {
            if place.w == self.words.len() || place.ended {
                continue;
            }
            let word = &self.words[place.w];
            let piece = word.ways[place.v][place.k][place.p];
            if piece.beat(place.o) != beat {
                continue;
            }
            let mut ended = false;
            if beat == Beat::Sakin
                && let Last::Still { long, word: before } = place.last
            {
                // U7: a doubled letter after a long vowel of its own word.
                let doubled = place.o == 0 && piece.shadda && long && before == word.number;
                ended = !doubled;
            }
            let o = place.o + 1;
            let last = match beat {
                Beat::Mutaharrik => Last::Moving,
                Beat::Sakin => Last::Still {
                    long: piece.long && o == piece.len,
                    word: word.number,
                },
            };
            if o == piece.len {
                self.enter(place.w, place.v, place.k + 1, last, ended, &mut out);
            } else {
                out.push(Place {
                    o,
                    last,
                    ended,
                    ..*place
                });
            }
        }
        out.sort();
        out.dedup();
        States(out)
    }

    /// True if the beats read so far are a string of the set.
    pub fn accepting(&self, states: &States) -> bool {
        states.0.iter().any(|p| p.w == self.words.len())
    }

    /// True if `beats` is a string of the set.
    pub fn accepts(&self, beats: &[Beat]) -> bool {
        let mut states = self.start();
        for beat in beats {
            states = self.step(&states, *beat);
        }
        self.accepting(&states)
    }

    /// Every way into word `w`, or the end.
    fn enter_word(&self, w: usize, last: Last, ended: bool, out: &mut Vec<Place>) {
        match self.words.get(w) {
            None => out.push(Place {
                w,
                v: 0,
                k: 0,
                p: 0,
                o: 0,
                last,
                ended,
            }),
            Some(word) => {
                for v in 0..word.ways.len() {
                    self.enter(w, v, 0, last, ended, out);
                }
            }
        }
    }

    /// The places at the start of letter `k` of way `v` of word `w`, past
    /// any letter that gives no beat.
    fn enter(&self, w: usize, v: usize, k: usize, last: Last, ended: bool, out: &mut Vec<Place>) {
        let way = &self.words[w].ways[v];
        let Some(pieces) = way.get(k) else {
            self.enter_word(w + 1, last, ended, out);
            return;
        };
        for (p, piece) in pieces.iter().enumerate() {
            if piece.len == 0 {
                self.enter(w, v, k + 1, last, ended, out);
            } else {
                out.push(Place {
                    w,
                    v,
                    k,
                    p,
                    o: 0,
                    last,
                    ended,
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(p: &Piece) -> String {
        (0..p.len).map(|i| p.beat(i).symbol()).collect()
    }

    /// The beat strings of letter `k` of word `w`, in every way of reading
    /// the word, each once and sorted.
    fn pieces(text_: &str, w: usize, k: usize) -> Vec<String> {
        let set = skeleton(text_).unwrap();
        let mut out: Vec<String> = set.words[w]
            .ways
            .iter()
            .filter_map(|way| way.get(k))
            .flatten()
            .map(text)
            .collect();
        out.sort();
        out.dedup();
        out
    }

    fn beats(text: &str) -> Vec<Beat> {
        text.chars()
            .map(|c| {
                if c == '/' {
                    Beat::Mutaharrik
                } else {
                    Beat::Sakin
                }
            })
            .collect()
    }

    fn accepts(text: &str, b: &str) -> bool {
        skeleton(text).unwrap().accepts(&beats(b))
    }

    /// The beat strings of letter `k` of `word` read with exactly its
    /// written marks, as an entry of the lexical table fixes them, as the
    /// last word of a hemistich it opens.
    fn fixed(word: &str, k: usize) -> Vec<String> {
        let signs: Vec<Sign> = letters(word)
            .unwrap()
            .into_iter()
            .map(|letter| Sign {
                letter,
                fixed: true,
                added: false,
            })
            .collect();
        let place = Context {
            signs: &signs,
            start: true,
            end: true,
            next: None,
        };
        let mut out: Vec<String> = place.pieces(k).iter().map(text).collect();
        out.dedup();
        out
    }

    #[test]
    fn u5_a_letter_with_no_mark_is_read_by_its_place() {
        // K06: إ, and a letter before an unmarked ا or ى.
        assert_eq!(fixed("إب", 0), ["/"]);
        assert_eq!(fixed("بَقا", 1), ["/"]);
        assert_eq!(fixed("بَقى", 1), ["/"]);
        assert_eq!(fixed("بَقب", 1), Vec::<String>::new());
        // K11: after همزة الوصل, and the لام of the article after ل; K12:
        // that لام before another letter.
        assert_eq!(fixed("اق", 1), ["0"]);
        assert_eq!(fixed("ٱق", 1), ["0"]);
        assert_eq!(fixed("ال", 1), ["0"]);
        assert_eq!(fixed("الق", 1), ["", "0"]);
        assert_eq!(fixed("لِلق", 1), ["", "0"]);
        assert_eq!(fixed("لِل", 1), ["0"]);
        assert_eq!(fixed("لِق", 1), Vec::<String>::new());
        assert_eq!(fixed("بِل", 1), Vec::<String>::new());
        // K05: و or ي after a letter, as a long vowel.
        assert_eq!(fixed("قُو", 1), ["0"]);
        assert_eq!(fixed("قِي", 1), ["0"]);
        assert_eq!(fixed("و", 0), Vec::<String>::new());
        assert_eq!(fixed("قَب", 1), Vec::<String>::new());
        // A dagger alif on a letter with no vowel.
        assert_eq!(fixed("قَبٰ", 1), ["/0"]);
        assert_eq!(fixed("قَوٰ", 1), ["0"]);
        assert_eq!(fixed("وٰ", 0), Vec::<String>::new());
        // A dagger alif on a first و or ي is not read, whatever the place.
        assert_eq!(pieces("يٰا", 0, 0), ["/0"]);
        // The long flag of each.
        let long = |word: &str, k: usize| {
            let signs: Vec<Sign> = letters(word)
                .unwrap()
                .into_iter()
                .map(|letter| Sign {
                    letter,
                    fixed: true,
                    added: false,
                })
                .collect();
            let place = Context {
                signs: &signs,
                start: true,
                end: false,
                next: None,
            };
            place.pieces(k).iter().map(|p| p.long).collect::<Vec<_>>()
        };
        assert_eq!(long("قُو", 1), [true]);
        assert_eq!(long("اق", 1), [false]);
        assert_eq!(long("قَبْ", 1), [false]);
        assert_eq!(long("قُوْ", 1), [true]);
        assert_eq!(long("قَبٰ", 1), [true]);
        assert_eq!(long("قَاب", 1), [true]);
        assert_eq!(long("قَىب", 1), [true]);
        assert_eq!(long("آ", 0), [true]);
        assert_eq!(long("قٌ", 0), [false]);
    }

    #[test]
    fn u1_a_written_mark_is_kept() {
        assert_eq!(pieces("بَقْ", 0, 1), ["0"]);
        assert_eq!(pieces("بقَ", 0, 1), ["/", "/0", "0/", "0/0"]);
        assert_eq!(pieces("بقّ", 0, 1), ["0/", "0/0"]);
        assert_eq!(pieces("بقٌ", 0, 1), ["/0", "0/0"]);
        assert_eq!(pieces("بق", 0, 1), ["/", "/0", "0", "0/", "0/0"]);
    }

    #[test]
    fn u2_a_dagger_alif_is_read_only_where_it_is_written() {
        assert_eq!(pieces("هٰ", 0, 0), ["/0"]);
        // On و: read alone (صلوٰة), with a vowel, or doubled.
        assert_eq!(pieces("قَوٰ", 0, 1), ["/0", "0", "0/0"]);
        // No dagger is added: a bare letter that ends a word gives no `/0`
        // unless a tanwin, a lengthened vowel or an entry gives it.
        assert_eq!(pieces("بق قَ", 0, 1), ["/", "/0", "0", "0/", "0/0"]);
        assert_eq!(pieces("بقب", 0, 1), ["/", "0", "0/"]);
    }

    #[test]
    fn u3_a_word_opens_with_no_missing_sukun_or_shadda() {
        assert_eq!(pieces("ق", 0, 0), ["/", "/0"]);
        assert_eq!(pieces("قب", 0, 0), ["/"]);
        // Written, they are kept.
        assert_eq!(pieces("قْب", 0, 0), ["0"]);
        assert_eq!(pieces("قَّب", 0, 0), ["0/"]);
    }

    #[test]
    fn u4_a_missing_tanwin_goes_only_on_a_word_s_end() {
        assert_eq!(pieces("قبل", 0, 1), ["/", "0", "0/"]);
        assert_eq!(pieces("قبا", 0, 1), ["/", "/0", "0", "0/", "0/0"]);
        assert_eq!(pieces("قبى", 0, 1), ["/", "/0", "0", "0/", "0/0"]);
        // Not before an ا that does not end the word.
        assert_eq!(pieces("قباب", 0, 1), ["/", "0", "0/"]);
    }

    #[test]
    fn u5_each_letter_gives_the_strings_of_its_row() {
        // ا: همزة الوصل, read only at the start.
        assert_eq!(pieces("اقب", 0, 0), ["/"]);
        assert_eq!(pieces("قَ اقب", 1, 0), [""]);
        assert_eq!(pieces("قاب", 0, 1), ["0"]);
        assert_eq!(pieces("قا", 0, 1), ["", "0"]);
        assert_eq!(pieces("باب", 0, 1), ["", "0"]);
        assert_eq!(pieces("وباب", 0, 2), ["", "0"]);
        assert_eq!(pieces("ٱقب", 0, 0), ["/"]);
        assert_eq!(pieces("قٱب", 0, 1), [""]);
        assert_eq!(pieces("قى", 0, 1), ["", "0"]);
        assert_eq!(pieces("قىب", 0, 1), ["0"]);
        assert_eq!(pieces("آب", 0, 0), ["/0"]);
        // A letter with no mark.
        assert!(pieces("إب", 0, 0).contains(&"/".into()));
        assert_eq!(pieces("قَبق", 0, 1), ["/", "0", "0/"]);
        assert_eq!(pieces("القب", 0, 1), ["", "/", "0", "0/"]);
        assert_eq!(pieces("ال", 0, 1), ["/", "/0", "0", "0/", "0/0"]);
        assert_eq!(pieces("لِلقب", 0, 1), ["", "/", "0", "0/"]);
        assert_eq!(pieces("لِلقب", 0, 2), ["/", "0", "0/"]);
        assert_eq!(pieces("قَوب", 0, 1), ["/", "0", "0/"]);
        assert_eq!(pieces("وب", 0, 0), ["/"]);
        // A vowel lengthened at the end, and هاء الضمير.
        assert_eq!(pieces("قَ قَ", 0, 0), ["/"]);
        assert_eq!(pieces("قَ قَ", 1, 0), ["/", "/0"]);
        assert_eq!(pieces("قَهُ قَ", 0, 1), ["/", "/0", "0/", "0/0"]);
        assert_eq!(pieces("قَبُ قَ", 0, 1), ["/", "0/"]);
        assert_eq!(pieces("هُ قَ", 0, 0), ["/"]);
        assert_eq!(pieces("قَهُب قَ", 0, 1), ["/", "0/"]);
        assert_eq!(pieces("قَهُ اقَ", 0, 1), ["/", "0/"]);
        assert_eq!(pieces("قَبَ قَ", 0, 1), ["/", "0/"]);
        assert_eq!(pieces("قَبَ قَبَ", 1, 1), ["/", "/0", "0/", "0/0"]);
    }

    #[test]
    fn u6_a_ساكن_before_hamzat_al_wasl_is_dropped_or_moves() {
        assert_eq!(pieces("قَبْ اقب", 0, 1), ["", "/", "0"]);
        assert_eq!(pieces("قَبْ قب", 0, 1), ["0"]);
        // Only an unmarked ا or ى may stand between.
        assert_eq!(pieces("قَبْقا اقب", 0, 1), ["0"]);
        assert_eq!(
            pieces("قَبٌ اقب", 0, 1),
            ["/", "//", "/0", "0/", "0//", "0/0"]
        );
        // The letter before an ا that ends its word.
        assert_eq!(pieces("قَوْا اقب", 0, 1), ["", "/", "0"]);
        assert_eq!(pieces("آ اقب", 0, 0), ["/", "//", "/0"]);
    }

    #[test]
    fn u7_two_ساكن_beats_meet_only_where_kitaba_lets_them() {
        // At the end of the hemistich.
        assert!(accepts("كَانْ", "/00"));
        assert!(!accepts("كَانْ قَ", "/00/"));
        // A long vowel before a doubled letter of its own word.
        assert!(accepts("دَابَّةٌ", "/00//0"));
        assert!(!accepts("دَبْبَّةٌ", "/00//0"));
        assert!(!accepts("دَا بَّةٌ", "/00//0"));
        // A sukun before a doubled letter.
        assert!(!accepts("قَدْ رَّبِّ", "/00/0/"));
        assert!(!accepts("قَدْ رَّ قَ", "/00//"));
    }

    #[test]
    fn u8_a_word_of_the_lexical_table_is_read_by_its_entry() {
        // Refused by its letters: only the entry's way.
        let set = skeleton("هذا").unwrap();
        assert_eq!(set.words[0].ways.len(), 1);
        assert!(set.accepts(&beats("/0/0")));
        assert!(!set.accepts(&beats("//0")));
        assert!(accepts("عمرو", "/0/0"));
        assert!(accepts("الله", "/0/0/0"));
        // Behind لِ the article loses its ا, and only there.
        assert!(accepts("للرحمن", "/0/0/0/0"));
        assert_eq!(skeleton("لرحمن").unwrap().words[0].ways.len(), 1);
        assert_eq!(skeleton("بلرحمن").unwrap().words[0].ways.len(), 1);
        assert_eq!(skeleton("وللرحمن").unwrap().words[0].ways.len(), 1);
        // The ways of a word that fits an entry keep the entry's marks.
        assert_eq!(pieces("الله", 0, 1), ["", "0"]);
        assert_eq!(pieces("أولو", 0, 2), ["0"]);
        // Every entry is a word refused by its letters, so it is read only
        // by the entry; any other word only by the rules.
        assert_eq!(skeleton("داود").unwrap().words[0].ways.len(), 1);
        assert!(accepts("داود", "/0/0/0"));
        assert!(!accepts("داود", "/0//"));
        assert_eq!(skeleton("قال").unwrap().words[0].ways.len(), 1);
        // A written mark the entry does not have, or a dagger alif, fits
        // no entry.
        assert!(skeleton("هُذا").is_err());
        assert_eq!(skeleton("هٰذا").unwrap().words[0].ways.len(), 1);
    }

    #[test]
    fn a_piece_joins_and_takes_an_added_letter() {
        let p = Piece::of("0/0", true, false);
        let [dropped, moved] = p.joined();
        assert_eq!((text(&dropped), dropped.shadda), ("0/".into(), true));
        assert_eq!((text(&moved), moved.shadda), ("0//".into(), true));
        let [d, m] = Piece::of("0", false, true).joined();
        assert_eq!((text(&d), d.shadda, d.long), ("".into(), false, false));
        assert_eq!((text(&m), m.long), ("/".into(), false));
        let a = Piece::of("/", false, false).added();
        assert_eq!((text(&a), a.long), ("/0".into(), true));
        assert!(Piece::of("/0", false, false).ends_still());
        assert!(!Piece::of("0/", false, false).ends_still());
        assert!(!NONE.ends_still());
    }

    #[test]
    fn a_prefix_no_string_starts_with_has_no_states() {
        let set = skeleton("قَ").unwrap();
        let start = set.start();
        assert!(!start.is_empty());
        assert!(set.step(&start, Beat::Sakin).is_empty());
        assert!(!set.step(&start, Beat::Mutaharrik).is_empty());
    }

    #[test]
    fn the_counts_are_of_the_letters_that_can_carry_marks() {
        let set = skeleton("قَالَ ابْنُ آ ى").unwrap();
        assert_eq!((set.markable(), set.unmarked()), (4, 0));
        let set = skeleton("قال ٱبن قّ بٰ").unwrap();
        assert_eq!((set.markable(), set.unmarked()), (6, 4));
        let empty = skeleton("").unwrap();
        assert!(empty.accepts(&[]));
        assert!(!empty.accepts(&[Beat::Mutaharrik]));
    }
}
