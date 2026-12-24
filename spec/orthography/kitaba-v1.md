# الكتابة العروضية, revision 1

This table says which letters of a fully vocalized hemistich are read, and
whether each is متحرك (`/`) or ساكن (`0`). `watad-kitaba` applies it;
`crates/kitaba/tests/spec_sync.rs` runs every vector below, so a row here that
the code does not reproduce fails the build.

The principle is the classical one: «ما ينطق يكتب، ما لا ينطق لا يكتب» [A1],
and «أن تنظر إلى نفوس الحركات مطلقة، دون أحوالها» [Z1]: the rules ask whether a
letter moves, not which vowel moves it. Two rules are exceptions and do read
the vowel: K05 and K15 tell a long vowel from a و or ي after a fatha, and an ا
after a kasra or damma is never a long vowel.

## What this revision covers

Input is one hemistich, vocalized as it is recited. Not covered, and reported
as an error or listed under Limits:

- words read with a letter that is not written, or written with a letter that
  is not read (هذا، ذلك، لكن، الله، عمرو، مائة) [A2]: the next revision's
  lexical table;
- the poet's licences (صلة هاء الضمير, ميم الجمع, صرف الممنوع and the rest);
- text with missing marks.

## Input

- Letters: U+0621–U+063A, U+0641–U+064A and ٱ (U+0671), in NFC.
- Marks: fatha, damma, kasra, sukun, shadda, the three tanwin, and the dagger
  alif (U+0670). A mark belongs to the letter before it.
- Spaces separate words. The tatweel (U+0640) is skipped. Any other character
  is an error.
- Tanwin fath may sit on the letter (كتابًا) or on its ا or ى (كتاباً).

Every متحرك letter must carry its vowel, with two exceptions: إ, and the letter
before an ا or ى. A letter with no mark is otherwise a long vowel, a silent
letter, or the ساكن letter after همزة الوصل. A و ف ب ك ل or أ that opens a
word must carry its mark when an ا follows that is not the word's last letter,
because that ا may be همزة الوصل.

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
| K11 | Still | `0` | An unmarked letter after همزة الوصل, and the unmarked لام of the article after لِ or لَ. | [A4] |
| K12 | Assimilated | none | That لام when the next letter is doubled. | [A4] |
| K13 | Seat | none | The ا or ى after tanwin fath. | [A1] |
| K14 | Fariqa | none | The ا that ends a word after a ساكن و (قالوا، دعَوْا). | [A1] |
| K15 | Shortened | none | A long vowel that ends a word, before همزة الوصل. | [A5] [F1] |
| K16 | Joined | `/` | Any other ساكن that ends a word, before همزة الوصل: it takes a vowel. | [F1] |
| K17 | Saturated | `0` | The last vowel of the hemistich, lengthened (choice C2). | [A2] |

همزة الوصل is ٱ, an unmarked ا that opens a word, and an unmarked ا after one or
more of أ و ف ب ك ل (each with a plain vowel) at the front of a word, when:

- the letter before it has a kasra or damma (بِالقمر); or
- the letter before it has a fatha and the letter after it is ساكن and is not
  the last letter of the hemistich (وَاسْمع), or is an unmarked ل that is not
  itself before an ا or ى (وَالقمر).

After a fatha and before a متحرك letter the ا is a long vowel (وَالِد). Before
a doubled letter both readings exist, and that is choice C1.

In K15, a long vowel is an ا or ى, a و after a damma, or a ي after a kasra.
A و or ي after a fatha falls under K16.

## Choices

A reading names the option it took at each choice, in text order. Option 0 is
the default.

| Id | Name | Where | Option 0 | Option 1 |
| --- | --- | --- | --- | --- |
| C1 | Wasl | An ا that could be همزة الوصل, after a fatha and before a doubled letter. | همزة الوصل (وَاتَّقى) | A long vowel (كَافَّة) |
| C2 | End | The last letter of the hemistich, when it has a written vowel. | Lengthen it (K17) | Leave it short |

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
| E12 | عَمْرٌو | Unsupported | 6 |
| E13 | مِائَةٌ | Unsupported | 2 |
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

`Unknown`: a character outside the input alphabet. `Marks`: a mark with no
letter, a repeated mark, or marks the rules do not read together. `Unmarked`:
a letter that needs a mark. `Unsupported`: a spelling this revision does not
cover.

## Limits

- **The table is a reading of its sources, not a proof.** Whether it matches
  how poetry is recited can only be measured, and no measurement exists yet.
- **K09 at the start of the second hemistich is one permitted reading.** [S1]
  allows a hemistich to begin with همزة الوصل because the first hemistich ends
  in a pause. A verse recited without that pause is not modelled.
- **K16 is not tied to a vowel.** The sources give the vowel that is added;
  the beat does not depend on it.
- **C1 defaults to همزة الوصل.** The other reading puts two ساكن letters
  together, which the meters admit only at the end of a hemistich.
- **Words such as هذا and الله are read as written**, so they come out a letter
  short unless the dagger alif is written (هٰذا).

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
  المنونين عندما يليهما ساكن».
- **[Z1]** الزمخشري، «القسطاس في علم العروض»،
  [ص ٥٣](https://shamela.ws/book/658/40): «أن تَتَّبع اللفظ، وما يؤدّيه
  اللسان ... فلا يُلغى التنوين، ولا الحرف المدغم ... وتلغى ألفاتُ الوصل
  الواقعة في الدَّرج ... وأن تنظر إلى نفوس الحركات مطلقة، دون أحوالها».
- **[F1]** السيرافي، «شرح كتاب سيبويه»،
  [٥/ ٢٢](https://shamela.ws/book/17726/2026): «فإن كان الساكن من حرف المدّ
  واللين التي ذكرت لك سقط في اللفظ ... وأما غير هذه الحروف فإنه يحرّك لالتقاء
  الساكنين».
- **[S1]** ابن السراج، «الأصول في النحو»،
  [٣/ ٤٤٥](https://shamela.ws/book/7365/1493)–[٤٤٦](https://shamela.ws/book/7365/1494):
  «يجوزُ ابتداءُ الأَنصافِ بأَلفِ الوصلِ لأّنَّ التقديرَ الوقفُ علَى الأنصافِ التي
  هيَ الصدور ثُمَّ تستأنفُ ما بعدَها».
