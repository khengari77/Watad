//! الكتابة العروضية for fully vocalized text: which letters of a hemistich are
//! read, and whether each is متحرك or ساكن.
//!
//! [`convert`] applies the rule table of `spec/orthography/kitaba-v1.md` and
//! the lexical table of `spec/orthography/lexicon-v1.md` ([`LEXICON`]), which
//! says how words are read whose spelling does not show it. A letter the
//! rules cannot read is an [`Error`] at its byte span, and so is a word of
//! [`SHORT`] or [`ODD`] that the lexical table does not match.
//! Where the marks allow two readings there is a [`Site`]: the caller's
//! choice vector picks one, and option 0 is taken when it does not. Every
//! beat in the result names the rule and the letter it came from, and
//! [`check`] replays a [`Reading`].
//!
//! The input must be vocalized as the spec's Input section says. Text that
//! leaves out marks is outside that contract: some of it is an error, and
//! some is read wrongly. [`skeleton()`] takes such text in a separate mode:
//! the set of beat strings its vocalizations may give, not a reading. The
//! spec's Limits section lists what the table does not cover.
#![forbid(unsafe_code)]

pub mod skeleton;

pub use skeleton::{Skeleton, skeleton};
use watad_types::Beat;

/// A rule of the table. [`Rule::id`] is its stable name in the spec.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Rule {
    /// A letter with a fatha, damma or kasra is متحرك.
    Haraka,
    /// A letter with a sukun is ساكن.
    Sukun,
    /// The first of the two letters a shadda stands for is ساكن.
    Shadda,
    /// Tanwin is read as a ساكن nun.
    Tanwin,
    /// An unmarked ا or ى after a متحرك letter, and an unmarked و or ي after a
    /// letter with a written vowel, is ساكن.
    Madd,
    /// A letter whose vowel the spelling implies: إ, the letter before an ا or
    /// ى, and a letter that carries only the dagger alif.
    Implied,
    /// آ is a متحرك hamza and a ساكن alif.
    Madda,
    /// The dagger alif is a ساكن alif.
    Dagger,
    /// همزة الوصل at the start of the hemistich is read, متحرك.
    WaslSpoken,
    /// همزة الوصل after anything else is not read.
    WaslDropped,
    /// An unmarked letter the spelling shows to be ساكن: the one after همزة
    /// الوصل, and the لام of the article after لِ or لَ.
    Still,
    /// The لام of the article before a doubled letter is not read.
    Assimilated,
    /// The ا or ى that carries tanwin fath is not read.
    Seat,
    /// The ا written after the و of the plural is not read.
    Fariqa,
    /// A long vowel at the end of a word, before همزة الوصل, is not read.
    Shortened,
    /// Any other ساكن at the end of a word, before همزة الوصل, takes a vowel.
    Joined,
    /// The last vowel of the hemistich is lengthened into a ساكن letter.
    Saturated,
    /// The vowel of هاء الضمير after a متحرك letter is lengthened into a ساكن
    /// letter.
    Sila,
    /// A word of the lexical table: a written letter that is not read (no
    /// beat), or a ساكن letter read after its letter that is not written.
    Lexical(&'static Entry),
}

impl Rule {
    /// Every rule of `spec/orthography/kitaba-v1.md`, in the order of its
    /// table. The entries of [`LEXICON`] are not listed.
    pub const ALL: [Rule; 18] = [
        Rule::Haraka,
        Rule::Sukun,
        Rule::Shadda,
        Rule::Tanwin,
        Rule::Madd,
        Rule::Implied,
        Rule::Madda,
        Rule::Dagger,
        Rule::WaslSpoken,
        Rule::WaslDropped,
        Rule::Still,
        Rule::Assimilated,
        Rule::Seat,
        Rule::Fariqa,
        Rule::Shortened,
        Rule::Joined,
        Rule::Saturated,
        Rule::Sila,
    ];

    /// The rule's id in `spec/orthography/kitaba-v1.md`, or the entry's id in
    /// `spec/orthography/lexicon-v1.md`.
    pub const fn id(self) -> &'static str {
        match self {
            Rule::Haraka => "K01",
            Rule::Sukun => "K02",
            Rule::Shadda => "K03",
            Rule::Tanwin => "K04",
            Rule::Madd => "K05",
            Rule::Implied => "K06",
            Rule::Madda => "K07",
            Rule::Dagger => "K08",
            Rule::WaslSpoken => "K09",
            Rule::WaslDropped => "K10",
            Rule::Still => "K11",
            Rule::Assimilated => "K12",
            Rule::Seat => "K13",
            Rule::Fariqa => "K14",
            Rule::Shortened => "K15",
            Rule::Joined => "K16",
            Rule::Saturated => "K17",
            Rule::Sila => "K18",
            Rule::Lexical(entry) => entry.id,
        }
    }
}

/// One rule applied to one written letter: the bytes `start..end` of the
/// input, and the beat it gives, if any.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Step {
    pub rule: Rule,
    pub start: usize,
    pub end: usize,
    pub beat: Option<Beat>,
}

/// A place where the marks allow two readings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    /// An ا after a fatha on one of أ و ف ب ك ل at the front of a word, and
    /// before a doubled letter. Option 0 reads همزة الوصل (وَاتَّقى); option 1
    /// reads a long vowel (كَافَّة).
    Wasl,
    /// The last vowel of the hemistich. Option 0 lengthens it; option 1 leaves
    /// it short.
    End,
    /// A ه with a damma or kasra that ends a word, after a متحرك letter and
    /// before a word that does not open with همزة الوصل. Option 0 lengthens
    /// its vowel, as هاء الضمير is read; option 1 leaves it short.
    Ha,
}

impl Choice {
    /// Every choice, in the order of the spec's table.
    pub const ALL: [Choice; 3] = [Choice::Wasl, Choice::End, Choice::Ha];

    /// How many options the choice has: a site takes an option below this.
    /// Every choice of this revision has two.
    pub const fn options(self) -> u8 {
        2
    }

    /// The choice's id in `spec/orthography/kitaba-v1.md`.
    pub const fn id(self) -> &'static str {
        match self {
            Choice::Wasl => "C1",
            Choice::End => "C2",
            Choice::Ha => "C3",
        }
    }
}

/// A [`Choice`] met at the letter in bytes `start..end`, and the option taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Site {
    pub choice: Choice,
    pub start: usize,
    pub end: usize,
    pub taken: u8,
}

/// The revision of the tables [`convert`] applies. Revision 1 was
/// `kitaba-v1` alone, which refused every word of [`SHORT`] and [`ODD`];
/// revision 2 adds [`LEXICON`]. A [`Reading`] names its revision, and
/// [`check`] replays only a reading of this one.
pub const REVISION: u16 = 2;

/// The trace of one hemistich.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Reading {
    /// The [`REVISION`] that gave the reading.
    pub revision: u16,
    /// In text order. Every written letter has at least one step.
    pub steps: Vec<Step>,
    /// In text order.
    pub sites: Vec<Site>,
}

impl Reading {
    /// The prosodic letters, in order.
    pub fn beats(&self) -> Vec<Beat> {
        self.steps.iter().filter_map(|s| s.beat).collect()
    }

    /// The choice vector that gives this reading again.
    pub fn choices(&self) -> Vec<u8> {
        self.sites.iter().map(|s| s.taken).collect()
    }
}

/// Why a text has no reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    /// A character outside the alphabet of the spec.
    Unknown,
    /// A mark with no letter, a repeated mark, or marks the rules do not read
    /// together.
    Marks,
    /// A letter with no mark where the rules need one.
    Unmarked,
    /// A spelling the table does not cover yet, a word of [`SHORT`] or
    /// [`ODD`] that [`LEXICON`] does not match, or two ساكن letters where the
    /// language has none.
    Unsupported,
    /// A choice vector that is longer than the sites met, or names an option
    /// a site does not have.
    Choices,
}

/// A [`Fault`] at bytes `start..end` of the input. For [`Fault::Choices`] the
/// span is empty.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Error {
    pub fault: Fault,
    pub start: usize,
    pub end: usize,
}

/// True if `reading` is what [`convert`] gives for `text` under the reading's
/// own choices, in this [`REVISION`].
pub fn check(text: &str, reading: &Reading) -> bool {
    convert(text, &reading.choices()).as_ref() == Ok(reading)
}

/// Reads one hemistich. `choices[k]` picks the option at the k-th [`Site`];
/// sites past the end of `choices` take option 0.
pub fn convert(text: &str, choices: &[u8]) -> Result<Reading, Error> {
    let mut letters = letters(text)?;
    lexicon(&mut letters);
    refuse(&letters)?;
    // A letter the lexical table silences is not seen by the rules; its step
    // joins the trace at the end.
    let (silent, letters): (Vec<_>, Vec<_>) = letters
        .into_iter()
        .partition(|l| matches!(l.lexical, Lexical::Silent(_)));
    let mut pass = Pass {
        letters: &letters,
        choices,
        prev: Prev::Open,
        out: Reading {
            revision: REVISION,
            ..Reading::default()
        },
        places: Vec::new(),
    };
    for i in 0..letters.len() {
        if i > 0 && letters[i - 1].word != letters[i].word {
            pass.prev = Prev::Open;
        }
        pass.letter(i)?;
        if let Lexical::Added(entry) = letters[i].lexical {
            // A read letter follows every added letter of an entry (a unit
            // test checks), so this one is never shortened or joined.
            pass.still(i, Rule::Lexical(entry), true);
            pass.prev = Prev::Still;
        }
    }
    pass.end()?;
    meeting(&pass.out, &pass.places)?;
    for l in silent {
        if let Lexical::Silent(entry) = l.lexical {
            pass.out.steps.push(Step {
                rule: Rule::Lexical(entry),
                start: l.start,
                end: l.end,
                beat: None,
            });
        }
    }
    // Stable: the steps of one letter keep their order.
    pass.out.steps.sort_by_key(|s| s.start);
    if choices.len() > pass.out.sites.len() {
        return Err(Error {
            fault: Fault::Choices,
            start: 0,
            end: 0,
        });
    }
    Ok(pass.out)
}

const FATHATAN: char = '\u{64B}';
const DAMMATAN: char = '\u{64C}';
const KASRATAN: char = '\u{64D}';
const FATHA: char = '\u{64E}';
const DAMMA: char = '\u{64F}';
const KASRA: char = '\u{650}';
const SHADDA: char = '\u{651}';
const SUKUN: char = '\u{652}';
const DAGGER: char = '\u{670}';
const TATWEEL: char = '\u{640}';
const WASLA: char = 'ٱ';

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Vowel {
    Fatha,
    Damma,
    Kasra,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mark {
    None,
    Vowel(Vowel),
    Sukun,
    Tanwin(Vowel),
}

#[derive(Debug, Clone, Copy)]
struct Letter {
    base: char,
    start: usize,
    end: usize,
    /// Letters between the same two spaces share a number.
    word: usize,
    mark: Mark,
    shadda: bool,
    dagger: bool,
    lexical: Lexical,
}

/// What the lexical table says of a letter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Lexical {
    /// Nothing: the rules read it.
    No,
    /// It is not read.
    Silent(&'static Entry),
    /// A ساكن letter that is not written is read after it.
    Added(&'static Entry),
}

impl Letter {
    fn bare(&self) -> bool {
        self.mark == Mark::None && !self.shadda && !self.dagger
    }

    fn fault(&self, fault: Fault) -> Error {
        Error {
            fault,
            start: self.start,
            end: self.end,
        }
    }

    /// An unmarked ا or ى.
    fn alif(&self) -> bool {
        self.bare() && matches!(self.base, 'ا' | 'ى')
    }

    /// همزة الوصل when it opens a word: ٱ, or an unmarked ا.
    fn wasl(&self) -> bool {
        self.bare() && matches!(self.base, 'ا' | WASLA)
    }
}

/// A letter of the input alphabet.
fn letter(c: char) -> bool {
    matches!(c, 'ء'..='غ' | 'ف'..='ي' | WASLA)
}

/// The letters of `text` with their marks. Tanwin fath written on its ا or ى
/// is moved to the letter before.
fn letters(text: &str) -> Result<Vec<Letter>, Error> {
    let mut out: Vec<Letter> = Vec::new();
    let mut word = 0;
    let mut open = false;
    for (start, c) in text.char_indices() {
        let end = start + c.len_utf8();
        let fault = |fault| Error { fault, start, end };
        if c == ' ' {
            word += 1;
            open = false;
            continue;
        }
        if c == TATWEEL {
            continue;
        }
        if letter(c) {
            out.push(Letter {
                base: c,
                start,
                end,
                word,
                mark: Mark::None,
                shadda: false,
                dagger: false,
                lexical: Lexical::No,
            });
            open = true;
            continue;
        }
        let mark = match c {
            FATHA => Mark::Vowel(Vowel::Fatha),
            DAMMA => Mark::Vowel(Vowel::Damma),
            KASRA => Mark::Vowel(Vowel::Kasra),
            SUKUN => Mark::Sukun,
            FATHATAN => Mark::Tanwin(Vowel::Fatha),
            DAMMATAN => Mark::Tanwin(Vowel::Damma),
            KASRATAN => Mark::Tanwin(Vowel::Kasra),
            SHADDA | DAGGER => Mark::None,
            _ => return Err(fault(Fault::Unknown)),
        };
        let Some(letter) = out.last_mut().filter(|_| open) else {
            return Err(fault(Fault::Marks));
        };
        letter.end = end;
        let slot = match c {
            SHADDA => &mut letter.shadda,
            DAGGER => &mut letter.dagger,
            _ if letter.mark == Mark::None => {
                letter.mark = mark;
                continue;
            }
            _ => return Err(fault(Fault::Marks)),
        };
        if *slot {
            return Err(fault(Fault::Marks));
        }
        *slot = true;
    }
    for i in 0..out.len() {
        let seat = out[i];
        if !matches!(seat.base, 'ا' | 'ى') || seat.mark != Mark::Tanwin(Vowel::Fatha) {
            continue;
        }
        let before = i.checked_sub(1).map(|b| out[b]);
        let carries = before.is_some_and(|b| {
            b.word == seat.word
                && !b.dagger
                && matches!(b.mark, Mark::None | Mark::Vowel(Vowel::Fatha))
        });
        if !carries || seat.shadda || seat.dagger {
            return Err(seat.fault(Fault::Marks));
        }
        out[i - 1].mark = seat.mark;
        out[i].mark = Mark::None;
    }
    Ok(out)
}

/// A word of the lexical table: a word whose spelling misstates how it is
/// read. [`Entry::id`] is its stable name in `spec/orthography/lexicon-v1.md`.
#[derive(Debug, PartialEq, Eq, Hash)]
pub struct Entry {
    pub id: &'static str,
    /// The word as written, with its marks. After a letter and its marks,
    /// `*` means that the text may give that letter any marks (its ending),
    /// `-` that the letter is not read, and `+` that a ساكن letter is read
    /// after it that is not written.
    pub written: &'static str,
}

/// The lexical table of `spec/orthography/lexicon-v1.md`. A word matches an
/// entry when its letters and marks are those of [`Entry::written`], by
/// itself or behind one or more of أ و ف ب ك ل, and no dagger alif is
/// written anywhere in the word, its clitics included. Behind ل, an entry
/// that opens with the article also matches without its ا (لِلرَّحْمَنِ).
pub const LEXICON: [Entry; 23] = [
    entry("L01", "هَ+ذَا"),
    entry("L02", "هَ+ذِه*"),
    entry("L03", "هَ+ذَان*"),
    entry("L04", "هَ+ذَيْن*"),
    entry("L05", "هَ+ؤُلَاء*"),
    entry("L06", "هَ+كَذَا"),
    entry("L07", "ذَ+لِك*"),
    entry("L08", "لَ+كِن*"),
    entry("L09", "اللَّ+ه*"),
    entry("L10", "لِلَّ+ه*"),
    entry("L11", "اللَّ+هُم*"),
    entry("L12", "إِلَ+ه*"),
    entry("L13", "الرَّحْمَ+ن*"),
    entry("L14", "دَاوُ+د*"),
    entry("L15", "طَاوُ+س*"),
    entry("L16", "عَمْر*و-"),
    entry("L17", "مِا-ئَة*"),
    entry("L18", "مِا-ئَتَان*"),
    entry("L19", "أُو-لَ+ئِك*"),
    entry("L20", "أُو-لُو"),
    entry("L21", "أُو-لِي"),
    entry("L22", "أُو-لَات*"),
    entry("L23", "أُو-لَاء*"),
];

const fn entry(id: &'static str, written: &'static str) -> Entry {
    Entry { id, written }
}

/// A letter of [`Entry::written`]: the letter with its marks, whether the
/// text chooses its marks, and whether it is read.
#[derive(Debug, Clone, Copy)]
struct Mold {
    letter: Letter,
    free: bool,
    edit: Edit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Edit {
    Read,
    Silent,
    Added,
}

/// The letters of `written`. A form that does not parse has none, and so
/// matches no word.
fn molds(written: &str) -> Vec<Mold> {
    let mut plain = String::new();
    let mut flags: Vec<(bool, Edit)> = Vec::new();
    for c in written.chars() {
        match (c, flags.last_mut()) {
            ('*', Some(flag)) => flag.0 = true,
            ('-', Some(flag)) => flag.1 = Edit::Silent,
            ('+', Some(flag)) => flag.1 = Edit::Added,
            _ => {
                if letter(c) {
                    flags.push((false, Edit::Read));
                }
                plain.push(c);
            }
        }
    }
    let letters = letters(&plain).unwrap_or_default();
    letters
        .into_iter()
        .zip(flags)
        .map(|(letter, (free, edit))| Mold { letter, free, edit })
        .collect()
}

/// True if `word` is the letters of `molds`, with their marks where the
/// entry fixes them.
fn fits(word: &[Letter], molds: &[Mold]) -> bool {
    let base = |l: &Letter| if l.base == WASLA { 'ا' } else { l.base };
    word.len() == molds.len()
        && word.iter().zip(molds).all(|(l, m)| {
            let marks = (l.mark, l.shadda) == (m.letter.mark, m.letter.shadda);
            base(l) == base(&m.letter) && (m.free || marks)
        })
}

/// The entry `word` matches after its first `at` letters, which are
/// [`clitic`] letters, and the letters of the entry that it matches. A word
/// with a dagger alif anywhere in it, on a clitic too, matches none:
/// kitaba-v1 reads it as written.
fn find(word: &[Letter]) -> Option<(usize, &'static Entry, Vec<Mold>)> {
    if word.iter().any(|l| l.dagger) {
        return None;
    }
    for at in 0..word.len() {
        let before = at.checked_sub(1).map(|b| word[b].base);
        if before.is_some_and(|c| !clitic(c)) {
            return None;
        }
        let rest = &word[at..];
        for entry in &LEXICON {
            let molds = molds(entry.written);
            if fits(rest, &molds) {
                return Some((at, entry, molds));
            }
            // Behind لِ the article loses its ا: لِلرَّحْمَنِ.
            let article = molds.first().is_some_and(|m| m.letter.base == 'ا');
            if before == Some('ل') && article && fits(rest, &molds[1..]) {
                return Some((at, entry, molds[1..].to_vec()));
            }
        }
    }
    None
}

/// Marks the letters of each word that matches an entry of [`LEXICON`].
fn lexicon(letters: &mut [Letter]) {
    for word in letters.chunk_by_mut(|a, b| a.word == b.word) {
        if let Some((at, entry, molds)) = find(word) {
            for (l, m) in word[at..].iter_mut().zip(molds) {
                l.lexical = match m.edit {
                    Edit::Read => Lexical::No,
                    Edit::Silent => Lexical::Silent(entry),
                    Edit::Added => Lexical::Added(entry),
                };
            }
        }
    }
}

/// Words read with an ا that their spelling leaves out, by their letters.
/// Each is refused, alone or behind أ و ف ب ك ل, unless a dagger alif is
/// written in it or [`LEXICON`] matches it. A word that opens with the
/// article is also refused behind ل without its ا (للرحمن). The list is not
/// complete.
pub const SHORT: [&str; 34] = [
    "هذا",
    "هذه",
    "هذان",
    "هذين",
    "هؤلاء",
    "هكذا",
    "ههنا",
    "ذلك",
    "ذلكم",
    "ذلكما",
    "ذلكن",
    "لكن",
    "لكنه",
    "لكنها",
    "لكنهم",
    "لكنهما",
    "لكنهن",
    "لكني",
    "لكنني",
    "لكنك",
    "لكنكم",
    "لكنا",
    "لكننا",
    "الله",
    "لله",
    "تالله",
    "اللهم",
    "إله",
    "إلها",
    "إلهي",
    "إلهنا",
    "إلهكم",
    "الإله",
    "الرحمن",
];

/// Words written with a letter that is not read, or read with a letter the
/// marks cannot show, by their letters. Each is refused, alone or behind
/// أ و ف ب ك ل, unless [`LEXICON`] matches it. The list is not complete.
pub const ODD: [&str; 11] = [
    "أولئك",
    "أولئكم",
    "أولو",
    "أولي",
    "أولات",
    "أولاء",
    "عمرو",
    "داود",
    "طاوس",
    "مائة",
    "مائتان",
];

/// Refuses the words of [`SHORT`] and [`ODD`] that [`LEXICON`] did not
/// match.
fn refuse(letters: &[Letter]) -> Result<(), Error> {
    for word in letters.chunk_by(|a, b| a.word == b.word) {
        if word.iter().all(|l| l.lexical == Lexical::No) && refused(word) {
            return Err(Error {
                fault: Fault::Unsupported,
                start: word[0].start,
                end: word[word.len() - 1].end,
            });
        }
    }
    Ok(())
}

/// True if the letters of `word`, by themselves or behind one or more of
/// أ و ف ب ك ل, are a word of [`ODD`], or of [`SHORT`] with no dagger alif
/// written in `word`. The marks are not read.
fn refused(word: &[Letter]) -> bool {
    let dagger = word.iter().any(|l| l.dagger);
    let bases: String = word
        .iter()
        .map(|l| if l.base == WASLA { 'ا' } else { l.base })
        .collect();
    let refused = |rest: &str| ODD.contains(&rest) || (SHORT.contains(&rest) && !dagger);
    let mut rest = bases.as_str();
    // Behind لِ the article loses its ا: لِلرَّحْمَنِ.
    let mut lam = false;
    loop {
        if refused(rest) || (lam && refused(&format!("ا{rest}"))) {
            return true;
        }
        match rest.chars().next() {
            Some(c) if clitic(c) => {
                rest = &rest[c.len_utf8()..];
                lam = c == 'ل';
            }
            _ => return false,
        }
    }
}

/// Two ساكن letters meet only where a doubled letter follows a long vowel of
/// its own word (دابّة) and at the end of the hemistich. Anywhere else the
/// text was not vocalized as the rules expect (مِنْ رَّبِّ, غَفُورٌ رَّحِيمٌ),
/// and the second letter is refused. `places` has one entry for each step.
fn meeting(reading: &Reading, places: &[Place]) -> Result<(), Error> {
    let read: Vec<_> = reading
        .steps
        .iter()
        .zip(places)
        .filter(|(s, _)| s.beat.is_some())
        .collect();
    for (i, pair) in read.windows(2).enumerate() {
        let [(_, before), (step, place)] = [pair[0], pair[1]];
        let still = pair.iter().all(|(s, _)| s.beat == Some(Beat::Sakin));
        let doubled = step.rule == Rule::Shadda && before.long && before.word == place.word;
        if still && !doubled && i + 2 < read.len() {
            return Err(Error {
                fault: Fault::Unsupported,
                start: step.start,
                end: step.end,
            });
        }
    }
    Ok(())
}

/// Where a step stands, for [`meeting`].
#[derive(Debug, Clone, Copy)]
struct Place {
    /// The word of its letter.
    word: usize,
    /// A ساكن long vowel: an ا or ى, a و after a damma, or a ي after a kasra.
    long: bool,
}

/// What the letter before did, within the same word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Prev {
    /// No letter yet in this word.
    Open,
    /// متحرك, with its vowel if the text names it.
    Moving(Option<Vowel>),
    Still,
    /// Tanwin.
    Noon(Vowel),
    /// همزة الوصل.
    Wasl,
    /// The لام of the article, not read.
    Lam,
    /// A silent letter that ends its word.
    Closed,
}

struct Pass<'a> {
    letters: &'a [Letter],
    choices: &'a [u8],
    prev: Prev,
    out: Reading,
    /// One for each step of `out`.
    places: Vec<Place>,
}

/// Letters that can be joined to the front of a word: أ و ف ب ك ل.
fn clitic(base: char) -> bool {
    matches!(base, 'أ' | 'و' | 'ف' | 'ب' | 'ك' | 'ل')
}

impl Pass<'_> {
    fn push(&mut self, i: usize, rule: Rule, beat: Option<Beat>) {
        let l = self.letters[i];
        self.out.steps.push(Step {
            rule,
            start: l.start,
            end: l.end,
            beat,
        });
        self.places.push(Place {
            word: l.word,
            long: false,
        });
    }

    fn moving(&mut self, i: usize, rule: Rule) {
        self.push(i, rule, Some(Beat::Mutaharrik));
    }

    /// The letter after `i` in the same word.
    fn next(&self, i: usize) -> Option<Letter> {
        let next = *self.letters.get(i + 1)?;
        (next.word == self.letters[i].word).then_some(next)
    }

    /// True if letter `i` is the last one read in its word and the next word
    /// opens with همزة الوصل.
    fn joins(&self, i: usize) -> bool {
        let mut after = i + 1;
        if let Some(next) = self.next(i) {
            // A ساكن letter is followed in its word only by a silent ا or ى
            // that ends the word; anything else after it is an error later.
            if !next.alif() {
                return false;
            }
            after += 1;
        }
        self.letters.get(after).is_some_and(Letter::wasl)
    }

    /// A ساكن letter under `rule`, unless the next word opens with همزة
    /// الوصل: then a long vowel is dropped and any other letter moves.
    fn still(&mut self, i: usize, rule: Rule, long: bool) {
        if !self.joins(i) {
            self.push(i, rule, Some(Beat::Sakin));
            if let Some(place) = self.places.last_mut() {
                place.long = long;
            }
        } else if long {
            self.push(i, Rule::Shortened, None);
        } else {
            self.moving(i, Rule::Joined);
        }
    }

    fn choose(&mut self, i: usize, choice: Choice) -> Result<u8, Error> {
        let l = self.letters[i];
        let taken = self.choices.get(self.out.sites.len()).map_or(0, |c| *c);
        if taken >= choice.options() {
            return Err(Error {
                fault: Fault::Choices,
                start: 0,
                end: 0,
            });
        }
        self.out.sites.push(Site {
            choice,
            start: l.start,
            end: l.end,
            taken,
        });
        Ok(taken)
    }

    /// True if every letter of the word before `i`, and at least one, is a
    /// [`clitic`]. With `marked`, each must also carry a plain vowel.
    fn clitics(&self, i: usize, marked: bool) -> bool {
        let word = self.letters[i].word;
        let mut before = self.letters[..i]
            .iter()
            .rev()
            .take_while(|l| l.word == word)
            .peekable();
        before.peek().is_some()
            && before.all(|l| {
                let plain = matches!(l.mark, Mark::Vowel(_)) && !l.shadda && !l.dagger;
                clitic(l.base) && (plain || !marked)
            })
    }

    /// True if the و or ي at `i` follows its own vowel, so that it is a long
    /// vowel and not a و or ي after a fatha.
    fn long(&self, i: usize) -> bool {
        match self.letters[i].base {
            'و' => self.prev == Prev::Moving(Some(Vowel::Damma)),
            'ي' => self.prev == Prev::Moving(Some(Vowel::Kasra)),
            _ => false,
        }
    }

    fn letter(&mut self, i: usize) -> Result<(), Error> {
        let l = self.letters[i];
        match (self.prev, l.base) {
            (Prev::Noon(Vowel::Fatha), _) if l.alif() => {
                self.push(i, Rule::Seat, None);
                self.prev = Prev::Closed;
                Ok(())
            }
            (Prev::Noon(_) | Prev::Closed, _) => Err(l.fault(Fault::Unsupported)),
            (_, WASLA) if l.bare() => {
                self.wasl(i);
                Ok(())
            }
            (_, WASLA) => Err(l.fault(Fault::Marks)),
            (_, 'ا') => self.alif(i),
            (_, 'آ') if l.bare() => {
                self.moving(i, Rule::Madda);
                self.still(i, Rule::Madda, true);
                self.prev = Prev::Still;
                Ok(())
            }
            (_, 'آ') => Err(l.fault(Fault::Marks)),
            (_, 'ى') if l.mark != Mark::None || l.shadda => Err(l.fault(Fault::Marks)),
            (Prev::Moving(_), 'ى') => {
                let rule = if l.dagger { Rule::Dagger } else { Rule::Madd };
                self.still(i, rule, true);
                self.prev = Prev::Still;
                Ok(())
            }
            (_, 'ى') => Err(l.fault(Fault::Unsupported)),
            _ => self.consonant(i),
        }
    }

    fn wasl(&mut self, i: usize) {
        if i == 0 {
            self.moving(i, Rule::WaslSpoken);
        } else {
            self.push(i, Rule::WaslDropped, None);
        }
        self.prev = Prev::Wasl;
    }

    fn madd(&mut self, i: usize) {
        self.still(i, Rule::Madd, true);
        self.prev = Prev::Still;
    }

    /// An ا.
    fn alif(&mut self, i: usize) -> Result<(), Error> {
        let l = self.letters[i];
        if !l.bare() {
            return Err(l.fault(Fault::Marks));
        }
        let last = self.next(i).is_none();
        match self.prev {
            Prev::Open => self.wasl(i),
            Prev::Still if last && self.letters[i - 1].base == 'و' => {
                self.push(i, Rule::Fariqa, None);
                self.prev = Prev::Closed;
            }
            Prev::Moving(vowel) if self.clitics(i, true) => match vowel {
                Some(Vowel::Fatha) => return self.open(i),
                _ => self.wasl(i),
            },
            Prev::Moving(Some(Vowel::Fatha) | None) => self.madd(i),
            _ => return Err(l.fault(Fault::Unsupported)),
        }
        Ok(())
    }

    /// An ا after a fatha on fronted [`clitic`] letters: همزة الوصل if the
    /// next letter is ساكن, a long vowel if it is متحرك, and a
    /// [`Choice::Wasl`] if it is doubled.
    fn open(&mut self, i: usize) -> Result<(), Error> {
        let Some(next) = self.next(i) else {
            self.madd(i);
            return Ok(());
        };
        let wasl = if next.shadda {
            self.choose(i, Choice::Wasl)? == 0
        } else {
            match next.mark {
                Mark::Sukun => self.next(i + 1).is_some(),
                Mark::None => {
                    let moves = next.dagger || self.next(i + 1).is_some_and(|l| l.alif());
                    next.base == 'ل' && !moves
                }
                Mark::Vowel(_) | Mark::Tanwin(_) => false,
            }
        };
        if wasl {
            self.wasl(i);
        } else {
            self.madd(i);
        }
        Ok(())
    }

    /// Any letter but ا, ٱ, آ and ى.
    fn consonant(&mut self, i: usize) -> Result<(), Error> {
        let l = self.letters[i];
        match l.mark {
            Mark::None if l.shadda => Err(l.fault(Fault::Unmarked)),
            Mark::None => self.unmarked(i),
            Mark::Sukun if l.shadda || l.dagger => Err(l.fault(Fault::Marks)),
            Mark::Sukun => {
                self.still(i, Rule::Sukun, self.long(i));
                self.prev = Prev::Still;
                Ok(())
            }
            Mark::Vowel(vowel) => {
                if l.dagger && vowel != Vowel::Fatha {
                    return Err(l.fault(Fault::Marks));
                }
                if l.shadda {
                    self.push(i, Rule::Shadda, Some(Beat::Sakin));
                }
                self.moving(i, Rule::Haraka);
                // هاء الضمير: a ه that ends its word after a متحرك letter, with
                // a word after it that does not open with همزة الوصل.
                let sila = l.base == 'ه'
                    && vowel != Vowel::Fatha
                    && matches!(self.prev, Prev::Moving(_))
                    && self.next(i).is_none()
                    && self.letters.get(i + 1).is_some_and(|n| !n.wasl());
                self.prev = Prev::Moving(Some(vowel));
                if l.dagger {
                    self.still(i, Rule::Dagger, true);
                    self.prev = Prev::Still;
                }
                if sila && self.choose(i, Choice::Ha)? == 0 {
                    self.push(i, Rule::Sila, Some(Beat::Sakin));
                }
                Ok(())
            }
            Mark::Tanwin(_) if l.dagger => Err(l.fault(Fault::Marks)),
            Mark::Tanwin(vowel) => {
                if l.shadda {
                    self.push(i, Rule::Shadda, Some(Beat::Sakin));
                }
                self.moving(i, Rule::Haraka);
                self.still(i, Rule::Tanwin, false);
                self.prev = Prev::Noon(vowel);
                Ok(())
            }
        }
    }

    /// True if the unmarked ل at `i` is the لام of the article after لِ or لَ.
    fn article(&self, i: usize) -> bool {
        let before = i.checked_sub(1).map(|b| self.letters[b]);
        self.letters[i].base == 'ل'
            && matches!(self.prev, Prev::Moving(Some(Vowel::Kasra | Vowel::Fatha)))
            && before.is_some_and(|b| b.base == 'ل')
            && self.clitics(i, true)
    }

    /// A consonant with no vowel, sukun, tanwin or shadda.
    fn unmarked(&mut self, i: usize) -> Result<(), Error> {
        let l = self.letters[i];
        let next = self.next(i);
        let weak = matches!(l.base, 'و' | 'ي');
        let vowel = matches!(self.prev, Prev::Moving(Some(_)));
        // The و of the plural, with its silent ا: قالُوا.
        let plural = l.base == 'و'
            && vowel
            && next.is_some_and(|n| n.alif() && n.base == 'ا')
            && self.next(i + 1).is_none();
        if l.dagger {
            match (weak, self.prev) {
                (false, _) => self.moving(i, Rule::Implied),
                (true, Prev::Moving(_)) => {}
                (true, _) => return Err(l.fault(Fault::Unsupported)),
            }
            self.still(i, Rule::Dagger, true);
            self.prev = Prev::Still;
        } else if self.prev == Prev::Wasl || self.article(i) {
            if l.base == 'ل' && next.is_some_and(|n| n.shadda) {
                self.push(i, Rule::Assimilated, None);
                self.prev = Prev::Lam;
            } else {
                self.still(i, Rule::Still, false);
                self.prev = Prev::Still;
            }
        } else if l.base == 'إ' {
            self.moving(i, Rule::Implied);
            self.prev = Prev::Moving(Some(Vowel::Kasra));
        } else if let Some(alif) = next.filter(|n| n.alif() && !plural) {
            // Before an ا that is not the last letter, أ و ف ب ك ل must carry
            // their marks: the ا may be همزة الوصل.
            let wasl = alif.base == 'ا' && self.next(i + 1).is_some();
            if wasl && clitic(l.base) && (self.prev == Prev::Open || self.clitics(i, false)) {
                return Err(l.fault(Fault::Unmarked));
            }
            self.moving(i, Rule::Implied);
            self.prev = Prev::Moving(None);
        } else if weak && vowel {
            self.still(i, Rule::Madd, self.long(i));
            self.prev = Prev::Still;
        } else {
            return Err(l.fault(Fault::Unmarked));
        }
        Ok(())
    }

    /// The end of the hemistich: a last letter with a written vowel is a
    /// [`Choice::End`].
    fn end(&mut self) -> Result<(), Error> {
        let Some(last) = self.out.steps.iter().rposition(|s| s.beat.is_some()) else {
            return Ok(());
        };
        if self.out.steps[last].rule != Rule::Haraka || last + 1 != self.out.steps.len() {
            return Ok(());
        }
        let i = self.letters.len() - 1;
        if self.choose(i, Choice::End)? == 0 {
            self.push(i, Rule::Saturated, Some(Beat::Sakin));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The entry id and clitic letters `find` gives for `text`.
    fn found(text: &str) -> Option<(usize, &'static str)> {
        let word = letters(text).unwrap();
        find(&word).map(|(at, entry, _)| (at, entry.id))
    }

    #[test]
    fn the_article_drops_its_alif_behind_lam_only() {
        // The rules refuse بِلرَّحْمَنِ whether or not it matches, so only
        // the matcher shows that it does not.
        assert_eq!(found("لِلرَّحْمَنِ"), Some((1, "L13")));
        assert_eq!(found("بِالرَّحْمَنِ"), Some((1, "L13")));
        assert_eq!(found("بِلرَّحْمَنِ"), None);
        assert_eq!(found("وَلِلرَّحْمَنِ"), Some((2, "L13")));
        // Only an entry that opens with the article loses its first letter:
        // L20 does not match behind ل without its أ.
        assert_eq!(found("لِولُو"), None);
    }

    #[test]
    fn a_dagger_alif_on_a_clitic_matches_no_entry() {
        assert_eq!(found("فَهَذَا"), Some((1, "L01")));
        assert_eq!(found("فَٰهَذَا"), None);
        assert_eq!(found("وَٰلَكِنْ"), None);
    }

    #[test]
    fn a_read_letter_follows_every_added_letter() {
        // `convert` reads an added letter as never shortened or joined, so
        // it must not be the last letter of the word that is read.
        for entry in &LEXICON {
            let molds = molds(entry.written);
            for (i, m) in molds.iter().enumerate() {
                if m.edit == Edit::Added {
                    let read = molds[i + 1..].iter().any(|n| n.edit == Edit::Read);
                    assert!(read, "{}", entry.id);
                }
            }
        }
    }
}
