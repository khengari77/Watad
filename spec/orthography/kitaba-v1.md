# الكتابة العروضية, rule table 1

This table says which letters of a fully vocalized hemistich are read, and
whether each is متحرك (`/`) or ساكن (`0`). `watad-kitaba` applies it, with
the lexical table [lexicon-v1](lexicon-v1.md) for words whose spelling does
not show how they are read.

The converter's revision is 2 (`watad_kitaba::REVISION`): these rules with
lexicon-v1. Revision 1 was these rules alone, and refused every word under
Refused words. A reading records its revision, and `check` replays only a
reading of revision 2. No rule of this file changed between the two; the
error rows E12, E13, E40–E45, E58 and E59, whose words lexicon-v1 now reads,
were given misspelled forms that are still refused.
`crates/kitaba/tests/spec_sync.rs` runs the tables below against the code:
the id, name and beat of every rule, the id and name of every choice, every
vector, every error row and every refused word. The prose around the tables
is not tested.

The principle is the classical one: «ما ينطق يكتب، ما لا ينطق لا يكتب» [A1],
and «أن تنظر إلى نفوس الحركات مطلقة، دون أحوالها» [Z1]: the beat of a letter
depends on whether it moves, not on which vowel moves it. The rules still
read the vowel to decide what an unmarked letter is:

- a و after a damma and a ي after a kasra are long vowels (K15); after a
  fatha they are not (K16);
- an ا after a kasra or damma is never a long vowel;
- the dagger alif is read only on a letter with a fatha or with no vowel;
- the لام of the article is recognised after لِ and لَ only (K11).

## What this revision covers

Input is one hemistich, vocalized as it is recited. Not covered:

- **Words whose spelling does not show how they are read**, beyond
  lexicon-v1. هذا، ذلك، لكن and الله are read with an ا that is not written
  [A2]; عمرو [A5] and أولئك [Q1] are written with a و that is not read.
  lexicon-v1 reads the forms it lists. Any other word listed under Refused
  words is an error, so that none of them is read wrongly in silence.
- **The poet's licences:** dropping صلة هاء الضمير [F2], lengthening ميم
  الجمع, صرف الممنوع and the rest.
- **A verse whose halves share a word** (المدوَّر), and a verse recited
  without a pause between its halves.
- **Text with missing marks**, in `convert`. The section Missing marks
  below gives a separate mode that bounds what such text may give, without
  reading it.

## Input

- Letters: U+0621–U+063A, U+0641–U+064A and ٱ (U+0671), in NFC.
- Marks: fatha, damma, kasra, sukun, shadda, the three tanwin, and the dagger
  alif (U+0670). A mark belongs to the letter before it.
- A space (U+0020) separates words. The tatweel (U+0640) is skipped. Any
  other character is an error, including a tab and a line break.
- Tanwin fath may sit on the letter (كتابًا) or on its ا or ى (كتاباً، فتىً),
  and the letter may also keep its fatha (كتابَاً).
- همزة القطع must be written (أ، إ، آ). An ا that opens a word is always read
  as همزة الوصل.
- The rhyme word must be vocalized as it is recited: a tanwin that is written
  is read as a nun.

Every متحرك letter must carry its vowel, with two exceptions: إ, and the letter
before an ا or ى. A letter with no mark is otherwise a long vowel, a silent
letter, or the ساكن letter after همزة الوصل. One of أ و ف ب ك ل at the front
of a word, alone or after others of them, must carry its mark when an ا
follows that is not the word's last letter, because that ا may be همزة الوصل.

An unmarked و before an ا that ends the word is the و of the plural (K05 or
K16, with K14): دَعَوا is read as دَعَوْا. The dual دَعَوَا needs its fatha.

Printed vocalization often leaves out more than this: the vowel before a long
vowel (يَقولُ), the sukun, or the hamza. Such text is outside this contract.
Much of it is rejected, and some of it is read wrongly without an error. The
section Missing marks takes such text in another way.

## Rules

Source `-` means the rule is a convention of the script that this table
adopts; no source is claimed for it.

| Id | Name | Beat | Rule | Source |
| --- | --- | --- | --- | --- |
| K01 | Haraka | `/` | A letter with a fatha, damma or kasra. | [Z1] |
| K02 | Sukun | `0` | A letter with a sukun. | [Z1] |
| K03 | Shadda | `0` | The first of the two letters a shadda stands for; the second follows its own mark. | [A2] |
| K04 | Tanwin | `0` | The nun of tanwin, after the letter's own `/`. | [A2] |
| K05 | Madd | `0` | An unmarked ا or ى after a متحرك letter; an unmarked و or ي after a letter with a written vowel. | - |
| K06 | Implied | `/` | إ with no mark; an unmarked letter before an unmarked ا or ى; a letter that carries only the dagger alif. | - |
| K07 | Madda | `/` `0` | آ: a hamza and an alif. | - |
| K08 | Dagger | `0` | The dagger alif, after its letter. On a و, ي or ى with no other mark, the letter itself is not read. | - |
| K09 | WaslSpoken | `/` | همزة الوصل as the first letter of the hemistich. | [A3] [S1] |
| K10 | WaslDropped | none | همزة الوصل anywhere else. | [A3] [Z1] |
| K11 | Still | `0` | An unmarked letter after همزة الوصل, and the unmarked لام of the article after لِ or لَ. | [A3] [A4] |
| K12 | Assimilated | none | That لام when the next letter is doubled. | [A4] |
| K13 | Seat | none | The ا or ى after tanwin fath. | [A1] |
| K14 | Fariqa | none | The ا that ends a word after a ساكن و (قالوا، دعَوْا). | [A1] |
| K15 | Shortened | none | A long vowel that ends a word, before همزة الوصل. | [A5] [F1] |
| K16 | Joined | `/` | Any other ساكن that ends a word, before همزة الوصل: it takes a vowel. | [F1] |
| K17 | Saturated | `0` | The last vowel of the hemistich, lengthened (choice C2). | [A2] for the rhyme; `-` for the first half |
| K18 | Sila | `0` | The vowel of هاء الضمير after a متحرك letter, lengthened (choice C3). | [F2] |

همزة الوصل is ٱ, an unmarked ا that opens a word, and an unmarked ا after one or
more of أ و ف ب ك ل (each with a plain vowel) at the front of a word, when:

- the letter before it has a kasra or damma (بِالقمر); or
- the letter before it has a fatha and the letter after it is ساكن and is not
  the last letter of its word (وَاسْمع), or is an unmarked ل that is not
  itself before an ا or ى (وَالقمر).

After a fatha and before a متحرك letter the ا is a long vowel (وَالِد). Before
a doubled letter both readings exist, and that is choice C1.

In K15, a long vowel is an ا or ى, a و after a damma, or a ي after a kasra.
A و or ي after a fatha falls under K16.

Two ساكن letters may meet only where a doubled letter follows a long vowel of
its own word (دابّة) and at the end of the hemistich. Anywhere else the second
is an error: the text was not vocalized as these rules expect (يَابْنَ for
يَا ابْنَ). This includes a doubled letter that opens a word after a ساكن or a
tanwin (مِنْ رَّبِّ، غَفُورٌ رَّحِيمٌ), the way some texts mark a nun merged into
the next word: this revision does not read that spelling.

## Choices

A reading names the option it took at each choice, in text order. Option 0 is
taken when the caller names none.

| Id | Name | Where | Option 0 | Option 1 |
| --- | --- | --- | --- | --- |
| C1 | Wasl | An ا that could be همزة الوصل, after a fatha and before a doubled letter. | همزة الوصل (وَاتَّقى) | A long vowel (كَافَّة) |
| C2 | End | The last letter of the hemistich, when it has a written vowel. | Lengthen it (K17) | Leave it short |
| C3 | Ha | A ه with a damma or kasra that ends a word, after a متحرك letter, when the next word does not open with همزة الوصل. | Lengthen it (K18) | Leave it short |

C3 cannot tell هاء الضمير from a ه that belongs to the word (شَبَهُ): it is a
choice for that reason. After a ساكن letter (مِنْهُ، فِيهِ) the ه is read short
[F2], and lengthening it there is a licence this revision does not offer.

Every choice has two options (`Choice::options`). `watad-taqti` reads a verse
under every combination of the options at its sites, up to a cap of 12 sites
(`watad_taqti::CAP`), and reports which meters the readings fit. A صلة written
as a letter (لَهُو) is read as written and makes no site.

## Vectors

Rule ids are written without the `K`. Every written letter has at least one
step, so the rules column also shows the letters that are not read.

| Id | Text | Choices | Beats | Rules | Sites |
| --- | --- | --- | --- | --- | --- |
| V01 | قِفَا نَبْكِ مِنْ ذِكْرَى حَبِيبٍ وَمَنْزِلِ | - | `//0/0//0/0/0//0/0//0//0` | 01 01 05 01 02 01 01 02 01 02 01 05 01 01 05 01 04 01 01 02 01 01 17 | End |
| V02 | بِسِقْطِ اللِّوَى بَيْنَ الدَّخُولِ فَحَوْمَلِ | - | `//0/0//0/0/0//0///0//0` | 01 01 02 01 10 12 03 01 01 05 01 02 01 10 12 03 01 01 05 01 01 01 02 01 01 17 | End |
| V03 | قَالَ | 1 | `/0/` | 01 05 01 | End |
| V04 | قالَ | - | `/0/0` | 06 05 01 17 | End |
| V05 | لَمْ يَقُلْ | - | `/0//0` | 01 02 01 01 02 | - |
| V06 | حَقٌّ | - | `/0/0` | 01 03 01 04 | - |
| V07 | كِتَابًا | - | `//0/0` | 01 01 05 01 04 13 | - |
| V08 | كِتَاباً | - | `//0/0` | 01 01 05 01 04 13 | - |
| V09 | فَتًى | - | `//0` | 01 01 04 13 | - |
| V10 | يَقُولُ | - | `//0/0` | 01 01 05 01 17 | End |
| V11 | فِي بَيْتٍ | - | `/0/0/0` | 01 05 01 02 01 04 | - |
| V12 | رَمَى | - | `//0` | 01 01 05 | - |
| V13 | قُولُوا | - | `/0/0` | 01 05 01 05 14 | - |
| V14 | مَشَوْا | - | `//0` | 01 01 02 14 | - |
| V15 | إنَّ | - | `/0/0` | 06 03 01 17 | End |
| V16 | آمَنَ | 1 | `/0//` | 07 07 01 01 | End |
| V17 | هَٰذَا | - | `/0/0` | 01 08 01 05 | - |
| V18 | ذٰلِكَ | 1 | `/0//` | 06 08 01 01 | End |
| V19 | عَلَىٰ | - | `//0` | 01 01 08 | - |
| V20 | صَلَوٰةٌ | - | `//0/0` | 01 01 08 01 04 | - |
| V21 | الْحَمْدُ | - | `/0/0/0` | 09 02 01 02 01 17 | End |
| V22 | ٱلْحَمْدُ | - | `/0/0/0` | 09 02 01 02 01 17 | End |
| V23 | استَغْفَرَ | 1 | `/0/0//` | 09 11 01 02 01 01 | End |
| V24 | الشَّمْسُ | - | `/0/0/0` | 09 12 03 01 02 01 17 | End |
| V25 | وَالقَمَرِ | - | `/0///0` | 01 10 11 01 01 01 17 | End |
| V26 | بِالقَمَرِ | - | `/0///0` | 01 10 11 01 01 01 17 | End |
| V27 | لِلقَمَرِ | - | `/0///0` | 01 11 01 01 01 17 | End |
| V28 | لِلشَّمْسِ | - | `/0/0/0` | 01 12 03 01 02 01 17 | End |
| V29 | وَبِالْوَالِدَيْنِ | - | `//0/0//0/0` | 01 01 10 02 01 05 01 01 02 01 17 | End |
| V30 | وَاسْمَعْ | - | `/0/0` | 01 10 02 01 02 | - |
| V31 | وَالِدٌ | - | `/0//0` | 01 05 01 01 04 | - |
| V32 | وَالَى | - | `/0/0` | 01 05 01 05 | - |
| V33 | فَلَا | - | `//0` | 01 01 05 | - |
| V34 | وَلا | - | `//0` | 01 06 05 | - |
| V35 | كَانْ | - | `/00` | 01 05 02 | - |
| V36 | دَابَّةٌ | - | `/00//0` | 01 05 03 01 01 04 | - |
| V37 | وَاتَّقَى | - | `/0//0` | 01 10 03 01 01 05 | Wasl |
| V38 | وَاتَّقَى | 1 | `/00//0` | 01 05 03 01 01 05 | Wasl |
| V39 | كَالَّذِي | - | `/0//0` | 01 10 03 01 01 05 | Wasl |
| V40 | كَافَّةً | 1 | `/00//0` | 01 05 03 01 01 04 | Wasl |
| V41 | فِي البَيْتِ | - | `/0/0/0` | 01 15 10 11 01 02 01 17 | End |
| V42 | عَلَى الجَبَلِ | - | `//0///0` | 01 01 15 10 11 01 01 01 17 | End |
| V43 | يَا ابْنَ | - | `/0/0` | 01 15 10 02 01 17 | End |
| V44 | قَالُوا الْحَقَّ | - | `/0/0/0/0` | 01 05 01 15 14 10 02 01 03 01 17 | End |
| V45 | فِيْ البَيْتِ | - | `/0/0/0` | 01 15 10 11 01 02 01 17 | End |
| V46 | دَعَوْا الْقَوْمَ | - | `///0/0/0` | 01 01 16 14 10 02 01 02 01 17 | End |
| V47 | دَعَوا الْقَوْمَ | - | `///0/0/0` | 01 01 16 14 10 02 01 02 01 17 | End |
| V48 | مِنْ ابْنِكَ | - | `//0//0` | 01 16 10 02 01 01 17 | End |
| V49 | كِتَابٌ الْعِلْمِ | - | `//0//0/0/0` | 01 01 05 01 16 10 02 01 02 01 17 | End |
| V50 | فَتًى الْحَيِّ | - | `///0/0/0` | 01 01 16 13 10 02 01 03 01 17 | End |
| V51 | قَـالَ | - | `/0/0` | 01 05 01 17 | End |
| V52 | مَنْ آمَنَ | - | `/0/0//0` | 01 02 07 07 01 01 17 | End |
| V53 | قَوْلُ الْحَقِّ | - | `/0/0/0/0` | 01 02 01 10 02 01 03 01 17 | End |
| V54 | كَالا | - | `/0/0` | 01 05 06 05 | - |
| V55 | فَالٰ | - | `/0/0` | 01 05 06 08 | - |
| V56 | لَلقَمَرُ | - | `/0///0` | 01 11 01 01 01 17 | End |
| V57 | قُوى | - | `//0` | 01 06 05 | - |
| V58 | لَهُ أَيْطَلَا | - | `//0/0//0` | 01 01 18 01 02 01 01 05 | Ha |
| V59 | لَهُ أَيْطَلَا | 1 | `///0//0` | 01 01 01 02 01 01 05 | Ha |
| V60 | بِهِ فَتًى | - | `//0//0` | 01 01 18 01 01 04 13 | Ha |
| V61 | لَهُمْ قَوْلٌ | - | `//0/0/0` | 01 01 02 01 02 01 04 | - |
| V62 | مِنْهُ قَوْلٌ | - | `/0//0/0` | 01 02 01 01 02 01 04 | - |
| V63 | لَهُ الْحَمْدُ | - | `//0/0/0` | 01 01 10 02 01 02 01 17 | End |
| V64 | وَجَّهَ قَوْمًا | - | `/0///0/0` | 01 03 01 01 01 02 01 04 13 | - |
| V65 | لَهُ | - | `//0` | 01 01 17 | End |
| V66 | فَاسْمَعْ | - | `/0/0` | 01 10 02 01 02 | - |
| V67 | أَاسْتَغْفَرْتَ | - | `/0/0/0/0` | 01 10 02 01 02 01 02 01 17 | End |
| V68 | فِي ٱلْبَيْتِ | - | `/0/0/0` | 01 15 10 02 01 02 01 17 | End |
| V69 | مِنْ ٱبْنِكَ | - | `//0//0` | 01 16 10 02 01 01 17 | End |
| V70 | وَٱسْمَعْ | - | `/0/0` | 01 10 02 01 02 | - |
| V71 | فَتىً | - | `//0` | 01 01 04 13 | - |
| V72 | كِتَابَاً | - | `//0/0` | 01 01 05 01 04 13 | - |
| V73 | ابْنَيْ الْعَمِّ | - | `/0//0/0/0` | 09 02 01 16 10 02 01 03 01 17 | End |
| V74 | إيمَانٌ | - | `/0/0/0` | 06 05 01 05 01 04 | - |
| V75 | لَٰكِنَّ | - | `/0/0/0` | 01 08 01 03 01 17 | End |
| V76 | وَلَٰكِنْ | - | `//0/0` | 01 01 08 01 02 | - |
| V77 | اللَّٰهُ | - | `/0/0/0` | 09 12 03 01 08 01 17 | End |
| V78 | بِاللَّٰهِ | - | `/0/0/0` | 01 10 12 03 01 08 01 17 | End |
| V79 | الْأُولَى | - | `/0/0/0` | 09 02 01 05 01 05 | - |
| V80 | أُولَى | - | `/0/0` | 01 05 01 05 | - |

V01 and V02 are the two hemistichs of امرئ القيس's «قفا نبك»; the profiles of
`watad-lugha` accept the pair as الطويل and as no other meter
(`crates/kitaba/tests/verse.rs`).

## Errors

Position is the index of the character where the error's span starts.

| Id | Text | Fault | Position |
| --- | --- | --- | --- |
| E01 | قَالَ x | Unknown | 6 |
| E02 | َقال | Marks | 0 |
| E03 | قَ َالَ | Marks | 3 |
| E04 | قََالَ | Marks | 2 |
| E05 | قَّّ | Marks | 3 |
| E06 | قَٰٰ | Marks | 3 |
| E07 | ولد | Unmarked | 0 |
| E08 | كان | Unmarked | 0 |
| E09 | قَلّ | Unmarked | 2 |
| E10 | قَلّْ | Marks | 2 |
| E11 | قَلْٰ | Marks | 2 |
| E12 | عَمُرٌو | Unsupported | 0 |
| E13 | مَائَةٌ | Unsupported | 0 |
| E14 | رأَى | Unmarked | 0 |
| E15 | اً | Marks | 0 |
| E16 | كِتَابِاً | Marks | 7 |
| E17 | قَاًّ | Marks | 2 |
| E18 | آَ | Marks | 0 |
| E19 | ٱَ | Marks | 0 |
| E20 | رَمَىَ | Marks | 4 |
| E21 | قَاَ | Marks | 2 |
| E22 | كِتَابٌا | Unsupported | 7 |
| E23 | قْا | Unsupported | 2 |
| E24 | ى | Unsupported | 0 |
| E25 | قْى | Unsupported | 2 |
| E26 | هِٰ | Marks | 0 |
| E27 | بًٰ | Marks | 0 |
| E28 | قْوٰ | Unsupported | 2 |
| E29 | قٌّٰ | Marks | 0 |
| E30 | هَٰاً | Marks | 3 |
| E31 | قَ اً | Marks | 3 |
| E32 | بًبَ | Unsupported | 2 |
| E33 | وَام | Unmarked | 3 |
| E34 | قَوّ | Unmarked | 2 |
| E35 | بِلقَ | Unmarked | 2 |
| E36 | لُلقَ | Unmarked | 2 |
| E37 | يَابْنَ عَمِّ | Unsupported | 3 |
| E38 | وَالاسْمُ | Unsupported | 5 |
| E39 | قَالْ قَ | Unsupported | 3 |
| E40 | أَولَئِكَ | Unsupported | 0 |
| E41 | وَأَولُو | Unsupported | 0 |
| E42 | عَمْرُوْ | Unsupported | 0 |
| E43 | لَكُنَّ | Unsupported | 0 |
| E44 | اللَهُ | Unsupported | 0 |
| E45 | بِاللَهِ | Unsupported | 0 |
| E46 | بًاب | Unsupported | 3 |
| E47 | رَمَىّ | Marks | 4 |
| E48 | قِال | Unsupported | 2 |
| E49 | قُال | Unsupported | 2 |
| E50 | قَلِلقَ | Unmarked | 4 |
| E51 | وَكان | Unmarked | 2 |
| E52 | قَ ّ | Marks | 3 |
| E53 | مِنْ رَّبِّ | Unsupported | 5 |
| E54 | قُلْبَّ قَ | Unsupported | 4 |
| E55 | غَفُورٌ رَّحِيمٌ | Unsupported | 8 |
| E56 | قَالُوا رَّبَّنَا | Unsupported | 8 |
| E57 | فَاتْ قَالَ | Unsupported | 3 |
| E58 | لِلرَّحْمِنِ | Unsupported | 0 |
| E59 | ٱللَهُ | Unsupported | 0 |

`Unknown`: a character outside the input alphabet. `Marks`: a mark with no
letter, a repeated mark, or marks the rules do not read together. `Unmarked`:
a letter that needs a mark. `Unsupported`: a spelling this revision does not
cover, a refused word, or two ساكن letters where the language has none.

## Refused words

A word that matches an entry of [lexicon-v1](lexicon-v1.md) is read by that
entry and is not refused. Any other word is matched here by its letters
alone, without marks, by itself or behind one or more of أ و ف ب ك ل. Behind
ل, a word that opens with the article is also matched without its ا
(لِلرَّحْمَنِ). A `Short` word is read with an ا
that is not written, and is refused unless a dagger alif is written in it
(هٰذا، لٰكنّ، اللّٰه). An `Odd` word is always refused. The error spans the
whole word.

| Id | Word | Kind |
| --- | --- | --- |
| W01 | هذا | Short |
| W02 | هذه | Short |
| W03 | هذان | Short |
| W04 | هذين | Short |
| W05 | هؤلاء | Short |
| W06 | هكذا | Short |
| W07 | ههنا | Short |
| W08 | ذلك | Short |
| W09 | ذلكم | Short |
| W10 | ذلكما | Short |
| W11 | ذلكن | Short |
| W12 | لكن | Short |
| W13 | لكنه | Short |
| W14 | لكنها | Short |
| W15 | لكنهم | Short |
| W16 | لكنهما | Short |
| W17 | لكنهن | Short |
| W18 | لكني | Short |
| W19 | لكنني | Short |
| W20 | لكنك | Short |
| W21 | لكنكم | Short |
| W22 | لكنا | Short |
| W23 | لكننا | Short |
| W24 | الله | Short |
| W25 | لله | Short |
| W26 | تالله | Short |
| W27 | اللهم | Short |
| W28 | إله | Short |
| W29 | إلها | Short |
| W30 | إلهي | Short |
| W31 | إلهنا | Short |
| W32 | إلهكم | Short |
| W33 | الإله | Short |
| W34 | الرحمن | Short |
| W35 | أولئك | Odd |
| W36 | أولئكم | Odd |
| W37 | أولو | Odd |
| W38 | أولي | Odd |
| W39 | أولات | Odd |
| W40 | أولاء | Odd |
| W41 | عمرو | Odd |
| W42 | داود | Odd |
| W43 | طاوس | Odd |
| W44 | مائة | Odd |
| W45 | مائتان | Odd |

The list is not complete: a word of the same kind that is not on it is read
as written, and so read wrongly. Matching by letters also refuses a few words
that are spelled alike, such as لَكُنَّا.

## Missing marks

`watad_kitaba::skeleton` reads a hemistich whose marks may be missing, and
gives the set of beat strings its vocalizations may give: no reading, and no
guess at one. `watad_taqti::skeleton` intersects the sets of a verse with
the meter profiles (`watad scan-text --skeleton`). `convert` is unchanged:
it still refuses a letter with no mark where it needs one.

**Input contract.** The text has the alphabet of Input. The marks that are
written are right. A missing mark may be any of fatha, damma, kasra, sukun,
shadda and the tanwin, alone or in the combinations `convert` reads, but not
the dagger alif, which the mode reads where it is written (U2). Every mark
of a letter may be missing, or only some: a letter with a vowel may lack a
shadda, and a letter with a shadda may lack its vowel.

**Claim.** For every vocalization of the text that fills the missing marks
within U1–U4, and every choice vector, if `convert` reads it, its beats are in
the set. So if the sets of a verse meet only the profiles of one meter M,
every such reading that fits a selected profile fits M: a claim relative to
these constraints and to this table, not a reading of the verse. The set is
an over-approximation: most of its strings are no reading, and none of them
is printed as one.

Each constraint is sound for the reason given: U1–U3 restate the contract,
and U4–U8 hold of every reading `convert` gives.

| Id | Constraint | Why it is sound |
| --- | --- | --- |
| U1 | A letter keeps its written marks: it is given only whole marks that contain them. | The contract: written marks are right. |
| U2 | No dagger alif is added. One that is written is read with a fatha or no vowel. | The contract. The words that are read with an ا that is not written are those of lexicon-v1 (U8). |
| U3 | A word's first letter is not given a missing sukun or shadda. | A word does not begin with a ساكن: that is what همزة الوصل is for [A3]. Written, they are kept. |
| U4 | A missing tanwin goes only on the last letter of a word, or on the letter before the ا or ى that ends it. | `convert` refuses any letter after a tanwin but that ا or ى (K13). |
| U5 | Each letter gives one of the beat strings of its row below. | The rows list what K01–K18 give for that letter, whole marks and place. |
| U6 | Before a word that opens with ا or ٱ, the last letter read in a word (also when only an unmarked ا or ى follows it) may lose its last ساكن or turn it متحرك. | K15 and K16. |
| U7 | Two ساكن beats meet only where a ساكن that may be a long vowel (an ا, ى, آ, و or ي, a dagger alif, or an added letter of U8) is followed by the ساكن half of a doubled letter of the same word, or as the last two beats of the hemistich. | `convert` refuses every other meeting (Two ساكن letters, above). |
| U8 | A word whose letters fit an entry of lexicon-v1, with each written mark among the entry's where the entry fixes it, may be read by the entry: its silent letters give nothing, an added letter adds a long ساكن. A word that is refused by its letters (Refused words) is read only that way, and is an error if it fits no entry. | `convert` reads a word by the first entry its marks fit, and refuses the rest of these words. |

The rows of U5, for a letter that is not ا, ٱ, ى or آ, by its whole marks.
"Lengthened" is the last letter of the hemistich (K17), and a ه that ends a
word that is not its first letter, before a word that does not open with ا or
ٱ (K18).

| Whole marks | Beats |
| --- | --- |
| a vowel | `/`; also `/0` where lengthened |
| a shadda and a vowel | `0/`; also `0/0` where lengthened |
| a sukun | `0` |
| a tanwin | `/0` |
| a shadda and a tanwin | `0/0` |
| none | `/` for إ and before an unmarked ا or ى; `0` after ا or ٱ, for ل after ل, and for و or ي that is not a word's first letter; nothing for ل after ا, ٱ or ل with a letter after it |
| a written dagger alif, with a fatha or none | `/0`; `0/0` with a shadda; `0` for و or ي that is not a word's first letter, with no vowel |

The other letters, which carry no mark:

| Letter | Beats |
| --- | --- |
| ا that opens a word | `/` as the first letter of the hemistich, otherwise nothing |
| any other ا | `0`; also nothing when it ends its word or follows only أ و ف ب ك ل |
| ٱ | `/` as the first letter of the hemistich, otherwise nothing |
| ى | `0`; also nothing when it ends its word |
| آ | `/0` |

A written mark that `convert` never reads on its letter, whatever is added to
it (a vowel on ا, a sukun with a shadda, a dagger alif with a damma), is an
error, as is a word refused by its letters that fits no entry.

The search through the profiles takes at most `watad_taqti::skeleton::WORK`
steps of the automaton (2^20) over a verse. Past that the result is "too
many" and no meter is named. The sixteen usage profiles hold 4,982 paths in
all, so the bound is not reached with the built-in catalogs.

The claim is tested, not proved: `crates/kitaba/tests/skeleton.rs` takes
every vector above, and random text, with the marks of one letter or of two
near letters taken away, wholly or in part, puts back every combination of
marks U1–U4 allow, and checks that every reading `convert` gives under every
choice vector is in the set. `tools/eval/tests/seed.rs` checks the same for
every hemistich of the seed with its marks taken away three ways.
`crates/kitaba/src/skeleton.rs` tests each row.

## Limits

- **The table is a reading of its sources, not a proof.** Whether it matches
  how poetry is recited can only be measured, and no measurement exists yet.
- **K09 at the start of the second hemistich is one permitted reading.** [S1]
  lists it among the poet's licences: a hemistich may begin with همزة الوصل
  because the first hemistich ends in a pause. A verse recited without that
  pause is not modelled.
- **K17 in the first hemistich has no source here.** [A2] speaks of the vowel
  of the rhyme letter. Lengthening the last vowel of the first half is this
  table's default, and option 1 of C2 leaves it short.
- **K16 is not tied to a vowel.** The sources give the vowel that is added;
  the beat does not depend on it.
- **C1 defaults to همزة الوصل**, which reads بَارٌّ and كَافَّة wrongly unless
  the caller picks option 1 or `watad-taqti` tries both. No source is claimed
  for the default.
- **أنا is read as written**, with its ا, also where recitation drops it.
- **Refused words are a list**, as the section above says, and so is
  lexicon-v1.
- **The Missing marks set is sound only relative to `convert` and its
  contract.** A word read with an ا that is not written and not in lexicon-v1
  (سمٰوات spelled سموات), a word that opens with a written ساكن, or a mark
  written wrongly is outside it. U1–U8 are a subset of what `convert`
  checks: the set holds many strings that no vocalization gives.

## Sources

- **[A1]** عبد العزيز عتيق، «علم العروض والقافية»،
  [ص ١٣](https://shamela.ws/book/11298/8): «والكتابة العروضية تقوم على أمرين
  أساسيين هما: ١ ما ينطق يكتب. ٢ ما لا ينطق لا يكتب».
- **[A2]** the same,
  [ص ١٤](https://shamela.ws/book/11298/9): «إذا كان الحرف مشددًا فك التشديد
  ورسم الحرف أو كتب مرتين: مرة ساكنًا ومرة متحركًا»؛ «إذا كان الحرف منونًا كتب
  التنوين نونًا»؛ «تكتب حركة حرف القافية حرفًا مجانسًا للحركة»؛ and the list of
  words written with a letter added.
- **[A3]** the same,
  [ص ١٥](https://shamela.ws/book/11298/10): «تحذف همزة الوصل، وهي الألف التي
  يتوصل بها إلى النطق بالساكن، إن كان قبلها متحرك».
- **[A4]** the same,
  [ص ١٥](https://shamela.ws/book/11298/10)–[١٦](https://shamela.ws/book/11298/11):
  the قمرية article loses only its ا, and for the شمسية «تقلب اللام حرفًا من
  جنس الحرف الأول».
- **[A5]** the same,
  [ص ١٦](https://shamela.ws/book/11298/11): «تحذف الياء والألف من أواخر حروف
  الجر المعتلة ... عندما يليها ساكن»؛ «تحذف ياء المنقوص وألف المقصور غير
  المنونين عندما يليهما ساكن»؛ and the و of عمرو.
- **[Z1]** الزمخشري، «القسطاس في علم العروض»،
  [ص ٥٣](https://shamela.ws/book/658/40): «أن تَتَّبع اللفظ، وما يؤدّيه
  اللسان ... فلا يُلغى التنوين، ولا الحرف المدغم ... وتلغى ألفاتُ الوصل
  الواقعة في الدَّرج ... وأن تنظر إلى نفوس الحركات مطلقة، دون أحوالها».
- **[F1]** السيرافي، «شرح كتاب سيبويه»،
  [٥/ ٢٢](https://shamela.ws/book/17726/2026): «فإن كان الساكن من حرف المدّ
  واللين التي ذكرت لك سقط في اللفظ ... وأما غير هذه الحروف فإنه يحرّك لالتقاء
  الساكنين».
- **[F2]** the same,
  [٥/ ٦٢](https://shamela.ws/book/17726/2066): «يريد أن الهاء التي قبلها حركة
  لا بد من أن توصل، وحذف الوصل منها إنما يجوز في الشعر»؛ and before it:
  «واختار أبو العباس حذف الصلة في منه وأصابته ... وهذا هو الصحيح».
- **[S1]** ابن السراج، «الأصول في النحو»،
  [٣/ ٤٤٥](https://shamela.ws/book/7365/1493)–[٤٤٦](https://shamela.ws/book/7365/1494):
  «يجوزُ ابتداءُ الأَنصافِ بأَلفِ الوصلِ لأّنَّ التقديرَ الوقفُ علَى الأنصافِ التي
  هيَ الصدور ثُمَّ تستأنفُ ما بعدَها».
- **[Q1]** القلقشندي، «صبح الأعشى»،
  [٣/ ١٦٦](https://shamela.ws/book/9429/1256): «أما الزيادة، فمثل أولئك، وأولو،
  وأولات ونحوها».
