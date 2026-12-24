//! Text to meter, end to end, and the replay of a reading.

use watad_kitaba::{Choice, Error, Fault, Rule, Site, check, convert};
use watad_lugha::{catalog, meter::Scope};
use watad_types::Beat;

const SADR: &str = "قِفَا نَبْكِ مِنْ ذِكْرَى حَبِيبٍ وَمَنْزِلِ";
const AJUZ: &str = "بِسِقْطِ اللِّوَى بَيْنَ الدَّخُولِ فَحَوْمَلِ";

#[test]
fn the_first_verse_of_the_muallaqa_is_tawil_and_nothing_else() {
    let sadr = convert(SADR, &[]).unwrap().beats();
    let ajuz = convert(AJUZ, &[]).unwrap().beats();
    // The beats issue #1 gives for this verse.
    let parse = |beats: &str| watad_matcher::parse(beats).unwrap();
    assert_eq!(sadr, parse("//0/0 //0/0/0 //0/0 //0//0"));
    assert_eq!(ajuz, parse("//0/0 //0/0/0 //0/ //0//0"));
    let profiles: Vec<_> = catalog::meters()
        .filter_map(|m| catalog::hashimi(m).unwrap())
        .collect();
    assert_eq!(profiles.len(), 16);
    let scope = Scope {
        context: 0,
        initial: false,
    };
    let found = watad_matcher::recognize(&profiles, scope, &sadr, &ajuz).unwrap();
    let names: Vec<_> = found
        .iter()
        .map(|m| profiles[m.profile].definition().meter.name_ar())
        .collect();
    assert_eq!(names, ["الطويل"]);
}

#[test]
fn a_reading_replays_and_a_changed_one_does_not() {
    let reading = convert(SADR, &[]).unwrap();
    assert!(check(SADR, &reading));
    assert!(!check(AJUZ, &reading));
    let mut other = reading.clone();
    other.steps[0].rule = Rule::Implied;
    assert!(!check(SADR, &other));
    let mut short = reading.clone();
    short.sites[0].taken = 1;
    assert!(!check(SADR, &short));
    assert!(check(SADR, &convert(SADR, &[1]).unwrap()));
}

#[test]
fn a_site_records_its_letter_and_the_option_taken() {
    let text = "وَاتَّقَى رَبَّهُ";
    let reading = convert(text, &[1, 1]).unwrap();
    assert_eq!(reading.choices(), [1, 1]);
    let alif = text.find('ا').unwrap();
    let ha = text.find('ه').unwrap();
    assert_eq!(
        reading.sites,
        [
            Site {
                choice: Choice::Wasl,
                start: alif,
                end: alif + 2,
                taken: 1
            },
            Site {
                choice: Choice::End,
                start: ha,
                end: text.len(),
                taken: 1
            },
        ]
    );
    let last = reading.steps.last().unwrap();
    assert_eq!((last.start, last.end), (ha, text.len()));
    assert_eq!(last.beat, Some(Beat::Mutaharrik));
    // The default at both sites, given in part or not at all.
    let default = convert(text, &[]).unwrap();
    assert_eq!(default.choices(), [0, 0]);
    assert_eq!(convert(text, &[0]).unwrap(), default);
    assert_eq!(default.steps.last().unwrap().rule, Rule::Saturated);
}

#[test]
fn a_choice_vector_must_fit_the_sites() {
    let choices = Err(Error {
        fault: Fault::Choices,
        start: 0,
        end: 0,
    });
    assert_eq!(convert("قَالَ", &[2]), choices);
    assert_eq!(convert("قَالَ", &[0, 0]), choices);
    assert_eq!(convert("كَافَّةً", &[2]), choices);
    assert_eq!(convert("", &[0]), choices);
    assert!(convert("", &[]).unwrap().steps.is_empty());
    // Every choice of this revision has two options, 0 and 1.
    for choice in Choice::ALL {
        assert_eq!(choice.options(), 2, "{choice:?}");
    }
}

#[test]
fn only_a_space_separates_words() {
    for (text, bad) in [
        ("قَالَ\nقَالَ", '\n'),
        ("قَالَ\tقَالَ", '\t'),
        ("قَالَ\u{a0}قَالَ", '\u{a0}'),
    ] {
        let start = text.find(bad).unwrap();
        let unknown = Err(Error {
            fault: Fault::Unknown,
            start,
            end: start + bad.len_utf8(),
        });
        assert_eq!(convert(text, &[]), unknown, "{text:?}");
    }
    assert_eq!(convert("  قَالَ   قَالَ ", &[1]).unwrap().beats().len(), 6);
}
