# The lexical table, revision 1

Some words are spelled in a way that misstates how they are read: a letter
is written that is not read (عمرو), or a letter is read that is not written
(هذا). The rules of [kitaba-v1](kitaba-v1.md) cannot see that from the
marks, so this table lists such words one form at a time, and
`watad-kitaba` reads a word that matches an entry as the entry says. With
kitaba-v1 it makes revision 2 of the converter (`watad_kitaba::REVISION`).
`crates/kitaba/tests/lexicon.rs` runs the tables below against the code:
every entry's id, written form, example, reading and class, every vector
and every near miss. The prose around the tables is not tested.

The ا that ends a word after the و of the plural (قالوا) is written and not
read too, but kitaba-v1 reads it by a rule (K14), so it is not listed here.

## How a word matches

- A word matches an entry when its letters, and the marks of those letters,
  are the entry's written form, by itself or behind one or more of
  أ و ف ب ك ل. ٱ counts as ا.
- In the written form, `*` after a letter and its marks means that the text
  may give that letter any marks: its ending, such as the case vowel of
  اللَّهُ، اللَّهَ، اللَّهِ. Every other letter must carry exactly the marks
  shown, so لَكُنَّا (لَ + كُنَّا) does not match لَكِنْ.
- Behind ل, an entry that opens with the article also matches without its ا:
  لِلرَّحْمَنِ. لله is spelled without the article's ل as well, so it is an
  entry of its own (L10).
- A word with a dagger alif written in it, on a clitic letter too, matches
  no entry. The dagger already shows the ا (هٰذا، اللّٰه), and kitaba-v1
  reads it.
- A word that matches no entry is read as kitaba-v1 says: refused if its
  letters are on kitaba-v1's list of Refused words, and read as written
  otherwise. The near misses below show both.

## What an entry does

- `-` after a letter: the letter is **not read**. Its step names the entry
  and has no beat. The rules do not see the letter, so the letters on either
  side of it are read as if it were not written (عَمْرٌو ابْنُ: the tanwin
  takes a vowel before همزة الوصل, K16).
- `+` after a letter: a ساكن letter that is **not written is read** after
  it, a long vowel. Its step names the entry and spans the letter it
  follows, as K08 does for the dagger alif. No entry adds a letter at the
  end of a word.

The steps of the other letters are kitaba-v1's. The Read as column spells
the word as it is read; kitaba-v1 alone gives that spelling the same beats,
and the test checks it.

## Entries

Beats are those of the example by itself, with the default choices: a
hemistich of one word, whose last vowel is lengthened (K17).

| Id | Written | Example | Read as | Beats | Class | Source |
| --- | --- | --- | --- | --- | --- | --- |
| L01 | `هَ+ذَا` | هَذَا | هَاذَا | `/0/0` | Added | [A2] |
| L02 | `هَ+ذِه*` | هَذِهِ | هَاذِهِ | `/0//0` | Added | [A2] |
| L03 | `هَ+ذَان*` | هَذَانِ | هَاذَانِ | `/0/0/0` | Added | [A2] |
| L04 | `هَ+ذَيْن*` | هَذَيْنِ | هَاذَيْنِ | `/0/0/0` | Added | [A2] |
| L05 | `هَ+ؤُلَاء*` | هَؤُلَاءِ | هَاؤُلَاءِ | `/0//0/0` | Added | [A2] |
| L06 | `هَ+كَذَا` | هَكَذَا | هَاكَذَا | `/0//0` | Added | pending |
| L07 | `ذَ+لِك*` | ذَلِكَ | ذَالِكَ | `/0//0` | Added | [A2] |
| L08 | `لَ+كِن*` | لَكِنَّ | لَاكِنَّ | `/0/0/0` | Added | [A2] |
| L09 | `اللَّ+ه*` | اللَّهُ | اللَّاهُ | `/0/0/0` | Added | [A2] |
| L10 | `لِلَّ+ه*` | لِلَّهِ | لِلَّاهِ | `/0/0/0` | Added | [A2] |
| L11 | `اللَّ+هُم*` | اللَّهُمَّ | اللَّاهُمَّ | `/0/0/0/0` | Added | pending |
| L12 | `إِلَ+ه*` | إِلَهٌ | إِلَاهٌ | `//0/0` | Added | pending |
| L13 | `الرَّحْمَ+ن*` | الرَّحْمَنُ | الرَّحْمَانُ | `/0/0/0/0` | Added | pending |
| L14 | `دَاوُ+د*` | دَاوُدُ | دَاوُودُ | `/0/0/0` | Added | [A2] |
| L15 | `طَاوُ+س*` | طَاوُسٌ | طَاوُوسٌ | `/0/0/0` | Added | [A2] |
| L16 | `عَمْر*و-` | عَمْرٌو | عَمْرٌ | `/0/0` | Silent | [A5] |
| L17 | `مِا-ئَة*` | مِائَةٌ | مِئَةٌ | `///0` | Silent | pending |
| L18 | `مِا-ئَتَان*` | مِائَتَانِ | مِئَتَانِ | `///0/0` | Silent | pending |
| L19 | `أُو-لَ+ئِك*` | أُولَئِكَ | أُلَائِكَ | `//0//0` | Silent Added | [Q1] for the و; pending for the ا |
| L20 | `أُو-لُو` | أُولُو | أُلُو | `//0` | Silent | [Q1] |
| L21 | `أُو-لِي` | أُولِي | أُلِي | `//0` | Silent | pending |
| L22 | `أُو-لَات*` | أُولَاتُ | أُلَاتُ | `//0/0` | Silent | [Q1] |
| L23 | `أُو-لَاء*` | أُولَاءِ | أُلَاءِ | `//0/0` | Silent | pending |

`pending` means: standard orthography; quotation pending. No source
available to this revision's author states the entry, so none is quoted.
[Q1] lists أولئك، أولو and أولات «ونحوها» (and the like); أولي and أولاء are
left pending rather than read into that word.

Every entry is also tested behind each of أَ وَ فَ بِ كَ لِ: the clitic adds
one `/` in front, except before an entry that opens with همزة الوصل, whose
`/` it replaces. Behind لِ such an entry loses its ا (لِلرَّحْمَنِ).

## Vectors

| Id | Text | Beats | Rules |
| --- | --- | --- | --- |
| X01 | ٱللَّهُ | `/0/0/0` | K09 K12 K03 K01 L09 K01 K17 |
| X02 | بِاللَّهِ | `/0/0/0` | K01 K10 K12 K03 K01 L09 K01 K17 |
| X03 | قَالَ اللَّهُ | `/0/0/0/0` | K01 K05 K01 K10 K12 K03 K01 L09 K01 K17 |
| X04 | رَبِّي اللَّهَ | `/0/0/0/0` | K01 K03 K01 K15 K10 K12 K03 K01 L09 K01 K17 |
| X05 | لِلرَّحْمَنِ | `/0/0/0/0` | K01 K12 K03 K01 K02 K01 L13 K01 K17 |
| X06 | لَكِنْ | `/0/0` | K01 L08 K01 K02 |
| X07 | وَلَكِنَّ | `//0/0/0` | K01 K01 L08 K01 K03 K01 K17 |
| X08 | عَمْرُو | `/0/0` | K01 K02 K01 K17 L16 |
| X09 | عَمْرٌو ابْنُ | `/0//0/0` | K01 K02 K01 K16 L16 K10 K02 K01 K17 |
| X10 | أَأُولَئِكَ | `///0//0` | K01 K01 L19 K01 L19 K01 K01 K17 |
| X11 | هَذِهِ نَاقَةٌ | `/0//0/0//0` | K01 L02 K01 K01 K18 K01 K05 K01 K01 K04 |
| X12 | اللَّهُ أَكْبَرُ | `/0/0//0//0` | K09 K12 K03 K01 L09 K01 K01 K02 K01 K01 K17 |
| X13 | إِلَهُ قَوْمٍ | `//0//0/0` | K01 K01 L12 K01 K01 K02 K01 K04 |

X04 is the عجز of the Alfiyya's first verse in the evaluation seed. X08 puts
the lengthened rhyme vowel (K17) on the ر, before the step of the silent و.
X11 lengthens the ه of هذه before a متحرك letter, as C3 does by default.
X12 and X13 put الله and إله before a متحرك word: the letter the table adds
is ساكن, so their ه follows a ساكن letter and C3 does not lengthen it.

## Near misses

A near miss is a word that looks like an entry and does not match it. It is
read as kitaba-v1 says, with no lexical step, or refused (`Unsupported`).

| Id | Text | Outcome |
| --- | --- | --- |
| N01 | هَٰذَا | `/0/0` |
| N02 | هَاذَا | `/0/0` |
| N03 | دَاوُودُ | `/0/0/0` |
| N04 | عَمْرًا | `/0/0` |
| N05 | أُولَى | `/0/0` |
| N06 | لَكُنَّا | Unsupported |
| N07 | اللَهُ | Unsupported |
| N08 | مَائَةٌ | Unsupported |
| N09 | إلَهٌ | Unsupported |
| N10 | الرَّحْمِنُ | Unsupported |
| N11 | تَاللَّهِ | Unsupported |
| N12 | فَٰهَذَا | `/0//0` |

N01 writes the dagger alif, N02 and N03 write out the letter that is read,
and kitaba-v1 reads all three correctly. N04 is عمرو in the accusative,
spelled without its و. N05 is أُولى, whose و is read. N06 is لَ + كُنَّا, and
its letters are on the refused list. N07 to N09 lack a mark the entry fixes:
the shadda, the kasra of م, the kasra of إ. N10 has a kasra on م where the
entry fixes a fatha. N11 is تالله, which this table
does not list: ت is not one of the letters taken off the front of a word.
N12 writes a dagger alif on the clitic ف, so the word matches no entry and
kitaba-v1 reads it as written: فَا + هَذَا, with no ا after the ه.

## Limits

- **The table is a list.** A word of the same kind that is not on it is read
  as kitaba-v1 says: refused if its letters are on kitaba-v1's refused list
  (لكنه، ذلكم، تالله، الإله …), read as written otherwise, and so possibly
  read wrongly.
- **Exact marks.** A form written with a mark the entry does not expect, or
  without one it does (إلَهٌ for إِلَهٌ), is not matched. That keeps a near
  spelling of another word from being read as the entry, at the cost of
  refusing some correct texts.
- **One reading per form.** Where a form has two readings in recitation, the
  table gives one. No such form is listed.
- **Many sources are pending.** Entries marked `pending` follow the standard
  orthography; a quotation should be added when one can be checked.

## Sources

The ids are those of [kitaba-v1](kitaba-v1.md#sources).

- **[A2]** عبد العزيز عتيق، «علم العروض والقافية»،
  [ص ١٤](https://shamela.ws/book/11298/9): «تزاد ألف في بعض أسماء الإشارة،
  نحو: هذا، وهذه، وهذان، وهذين، وهؤلاء، وذلك، فتكتب عروضيًّا: هاذا، وهاذه،
  وهاذان، وهاذين، وهاؤلاء، وذالك»؛ «كذلك تزاد ألف في لفظ الجلالة، وفي لكن
  المخففة والمشددة»، «تكتب عروضيًّا هكذا: اللاه، ولاكن، ولاكنن»؛ «تزاد واو في
  بعض الأسماء كما في: داود، وطاوس، وناوس، فتكتب عروضيًّا: داوود، وطاووس،
  وناووس».
- **[A5]** the same, [ص ١٦](https://shamela.ws/book/11298/11): «تحذف واو عمرو
  رفعًا وجرًا». In the accusative عمرًا has no و (N04).
- **[Q1]** القلقشندي، «صبح الأعشى»،
  [٣/ ١٦٦](https://shamela.ws/book/9429/1256): «أما الزيادة، فمثل أولئك، وأولو،
  وأولات ونحوها».
