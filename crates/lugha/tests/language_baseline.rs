//! Finite-language regression check for the usage catalog.
//!
//! For every semantic group of a usage profile, keyed by meter, feet per half,
//! context, darb class, initial-only and single-line layout, the test lists
//! each complete beat pair the source relation permits. Half choices come
//! from the verified `watad_checker::expand::assignments` over the structured
//! profile's per-half exclusions, applied to original letters before any
//! surface is formed. Beat words come from the compiled kernel. Foot
//! boundaries and duplicate recipes are then discarded. The pairs are sorted,
//! encoded as `sadr|ajuz\n` in UTF-8 and hashed with FNV-1a.
//!
//! The table pins the language as it stood before exact-duplicate compaction
//! of the catalog: this test passes unchanged against the catalog at commit
//! 1ec625a. It pins the source relation, not the kernel's compiled rules.
//! That the kernel enforces the same relation is held elsewhere: by Verus
//! through the `ensures` of the rule compiler, and by the lowering tests in
//! `compact_profiles.rs`, which no Verus lemma replaces. This is regression
//! evidence for a finite language. It is neither a Verus proof nor a claim of
//! historical completeness.
use std::collections::{BTreeMap, BTreeSet};
use watad_checker::{expand::assignments, language::Slot};
use watad_lugha::catalog;

fn fnv(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// `(meter id, feet, context, class, initial_only, single)`.
type Key = (usize, usize, u16, u16, bool, bool);

fn surfaces(slots: &[Slot], choices: Vec<Vec<usize>>) -> BTreeSet<String> {
    choices
        .into_iter()
        .map(|choice| {
            choice
                .iter()
                .enumerate()
                .flat_map(|(slot, j)| &slots[slot].words[*j])
                .map(|b| if *b == 1 { '/' } else { '0' })
                .collect()
        })
        .collect()
}

/// Every accepted `(sadr, ajuz)` surface pair, by semantic group.
fn language() -> BTreeMap<Key, BTreeSet<(String, String)>> {
    let mut out: BTreeMap<Key, BTreeSet<(String, String)>> = BTreeMap::new();
    for meter in catalog::meters() {
        let Some(p) = catalog::hashimi(meter).unwrap() else {
            continue;
        };
        let d = p.definition();
        assert_eq!(d.forms.len(), p.kernel().forms.len());
        assert_eq!(d.forms.len(), p.structured().forms.len());
        for (i, f) in d.forms.iter().enumerate() {
            let kernel = &p.kernel().forms[i];
            let source = &p.structured().forms[i];
            let sadr = surfaces(
                &kernel.sadr,
                assignments(&source.sadr, &source.sadr_constraints),
            );
            // A single-line form has an empty ajuz, whose only assignment is
            // the empty one.
            let ajuz = surfaces(
                &kernel.ajuz,
                assignments(&source.ajuz, &source.ajuz_constraints),
            );
            let key = (
                meter.id(),
                f.feet,
                f.context,
                f.class.0,
                f.initial_only,
                f.ajuz.is_empty(),
            );
            let pairs = out.entry(key).or_default();
            for s in &sadr {
                for a in &ajuz {
                    pairs.insert((s.clone(), a.clone()));
                }
            }
        }
    }
    out
}

fn canonical(pairs: &BTreeSet<(String, String)>) -> String {
    pairs.iter().map(|(s, a)| format!("{s}|{a}\n")).collect()
}

/// `(key, distinct pairs, FNV-1a of the canonical text)`.
const BASELINE: &[(Key, usize, u64)] = &[
    ((0, 4, 0, 0, false, false), 288, 10018837719344535669),
    ((0, 4, 0, 1, false, false), 288, 4279117009242830821),
    ((0, 4, 0, 2, false, false), 288, 14179721090298824773),
    ((0, 4, 1, 0, true, false), 288, 637528570461565509),
    ((0, 4, 1, 1, true, false), 288, 4279117009242830821),
    ((0, 4, 1, 2, true, false), 288, 17667411515099122053),
    ((1, 3, 0, 0, false, false), 25, 11562734577607394905),
    ((1, 3, 0, 1, false, false), 25, 13920481916792800017),
    ((1, 3, 0, 2, false, false), 25, 15460973747542882915),
    ((1, 3, 0, 3, false, false), 25, 3737486754126270762),
    ((1, 3, 0, 4, false, false), 25, 7664178484090130263),
    ((1, 3, 0, 5, false, false), 25, 11542557964815395176),
    ((1, 3, 1, 0, true, false), 25, 11562734577607394905),
    ((1, 3, 1, 1, true, false), 25, 10360873431769267527),
    ((1, 3, 1, 2, true, false), 25, 15460973747542882915),
    ((1, 3, 1, 3, true, false), 25, 17413636207669750091),
    ((1, 3, 1, 4, true, false), 25, 7664178484090130263),
    ((1, 3, 1, 5, true, false), 25, 17413636207669750091),
    ((3, 3, 0, 2, false, false), 256, 13166348908720472293),
    ((3, 3, 0, 3, false, false), 256, 17572985033209476165),
    ((3, 3, 0, 4, false, false), 256, 4189811487638142277),
    ((3, 3, 0, 5, false, false), 256, 10245918167079915173),
    ((3, 3, 1, 2, true, false), 256, 2276748211416687269),
    ((3, 3, 1, 3, true, false), 256, 17572985033209476165),
    ((3, 3, 1, 4, true, false), 256, 10245918167079915173),
    ((3, 3, 1, 5, true, false), 256, 10245918167079915173),
    ((3, 3, 2, 2, false, false), 256, 13166348908720472293),
    ((3, 3, 2, 3, false, false), 256, 17572985033209476165),
    ((3, 3, 2, 4, false, false), 256, 4189811487638142277),
    ((3, 3, 2, 5, false, false), 256, 10245918167079915173),
    ((3, 3, 3, 2, true, false), 256, 2276748211416687269),
    ((3, 3, 3, 3, true, false), 256, 17572985033209476165),
    ((3, 3, 3, 4, true, false), 256, 10245918167079915173),
    ((3, 3, 3, 5, true, false), 256, 10245918167079915173),
    ((3, 4, 0, 0, false, false), 1024, 855359572417945157),
    ((3, 4, 1, 0, true, false), 1024, 855359572417945157),
    ((3, 4, 2, 0, false, false), 1024, 855359572417945157),
    ((3, 4, 2, 1, false, false), 1024, 12564791696709450501),
    ((3, 4, 3, 0, true, false), 1024, 855359572417945157),
    ((3, 4, 3, 1, true, false), 1024, 6454585859491885093),
    ((5, 2, 0, 1, false, false), 64, 16659880046661909669),
    ((5, 2, 0, 2, false, false), 64, 11169022672441972533),
    ((5, 2, 1, 1, true, false), 32, 10485041846946847141),
    ((5, 2, 1, 2, true, false), 32, 265571028337065165),
    ((5, 3, 0, 0, false, false), 512, 13796381376211666757),
    ((5, 3, 1, 0, true, false), 512, 13796381376211666757),
    ((6, 2, 0, 5, false, false), 64, 17138874399860980597),
    ((6, 2, 0, 6, false, false), 64, 5480489095608622437),
    ((6, 2, 0, 7, false, false), 64, 5147364390383435061),
    ((6, 2, 0, 8, false, false), 64, 1258467716523252885),
    ((6, 2, 1, 5, true, false), 64, 4946174411071443189),
    ((6, 2, 1, 6, true, false), 64, 693090656544079477),
    ((6, 2, 1, 7, true, false), 64, 5147364390383435061),
    ((6, 2, 1, 8, true, false), 64, 9618602398122974277),
    ((6, 3, 0, 0, false, false), 1024, 9085381280309253413),
    ((6, 3, 0, 1, false, false), 1024, 14311438797153605157),
    ((6, 3, 0, 2, false, false), 512, 5823425731345348069),
    ((6, 3, 0, 3, false, false), 1024, 2007564248691694453),
    ((6, 3, 0, 4, false, false), 512, 17754197865121119173),
    ((6, 3, 1, 0, true, false), 1024, 9085381280309253413),
    ((6, 3, 1, 1, true, false), 1024, 10420364848996664053),
    ((6, 3, 1, 2, true, false), 256, 14950619002209867901),
    ((6, 3, 1, 3, true, false), 1024, 2007564248691694453),
    ((6, 3, 1, 4, true, false), 256, 14950619002209867901),
    ((8, 2, 0, 0, false, false), 36, 10878612039101441227),
    ((8, 2, 0, 1, false, false), 36, 14443793193614974061),
    ((8, 2, 1, 0, true, false), 18, 15915791694672647748),
    ((8, 2, 1, 1, true, false), 18, 3123151902602912540),
    ((9, 2, 0, 2, false, false), 256, 949970542397662885),
    ((9, 2, 0, 102, false, true), 16, 15040251459406942957),
    ((9, 2, 1, 2, true, false), 256, 949970542397662885),
    ((9, 3, 0, 0, false, false), 4096, 5630633277907881317),
    ((9, 3, 0, 1, false, false), 2048, 6733355161738555109),
    ((9, 3, 0, 100, false, true), 64, 4995244159531354933),
    ((9, 3, 0, 101, false, true), 32, 801610270379007205),
    ((9, 3, 1, 0, true, false), 4096, 5630633277907881317),
    ((9, 3, 1, 1, true, false), 1024, 7132492943100319397),
    ((10, 2, 0, 3, false, false), 36, 3422661008760283613),
    ((10, 2, 0, 4, false, false), 36, 1170075563209521353),
    ((10, 2, 0, 5, false, false), 36, 3676561303329459219),
    ((10, 2, 1, 3, true, false), 36, 9336232502249760577),
    ((10, 2, 1, 4, true, false), 36, 1170075563209521353),
    ((10, 2, 1, 5, true, false), 36, 14035016163288214821),
    ((10, 3, 0, 0, false, false), 324, 614651130458871063),
    ((10, 3, 0, 1, false, false), 324, 3362554394918280081),
    ((10, 3, 0, 2, false, false), 324, 3982270532376061709),
    ((10, 3, 1, 0, true, false), 324, 10791355061114124001),
    ((10, 3, 1, 1, true, false), 324, 605069158388450385),
    ((10, 3, 1, 2, true, false), 324, 3982270532376061709),
    ((11, 3, 0, 0, false, false), 256, 5155013845067330085),
    ((11, 3, 0, 1, false, false), 256, 3440058401802788613),
    ((11, 3, 0, 2, false, false), 256, 6564097189256241925),
    ((11, 3, 0, 3, false, false), 256, 13210658991482431877),
    ((11, 3, 0, 4, false, false), 256, 5800356947503630693),
    ((11, 3, 0, 100, false, true), 16, 3051456217631267933),
    ((11, 3, 0, 101, false, true), 16, 17118114733434693181),
    ((11, 3, 1, 0, true, false), 256, 4931323752122474469),
    ((11, 3, 1, 1, true, false), 256, 3440058401802788613),
    ((11, 3, 1, 2, true, false), 256, 12772053717575479141),
    ((11, 3, 1, 3, true, false), 256, 13210658991482431877),
    ((11, 3, 1, 4, true, false), 256, 12772053717575479141),
    ((14, 2, 0, 100, false, true), 3, 3533858614881570376),
    ((14, 2, 0, 101, false, true), 3, 18281723107103036142),
    ((14, 3, 0, 0, false, false), 81, 1255664988504800829),
    ((14, 3, 0, 1, false, false), 81, 14504553352240159282),
    ((14, 3, 0, 2, false, false), 81, 69691419767925563),
    ((14, 3, 1, 0, true, false), 81, 69691419767925563),
    ((14, 3, 1, 1, true, false), 81, 8548672877409817961),
    ((14, 3, 1, 2, true, false), 81, 69691419767925563),
    ((15, 2, 0, 3, false, false), 25, 15876144045745243655),
    ((15, 2, 0, 4, false, false), 10, 9007561346621764147),
    ((15, 2, 1, 3, true, false), 25, 15876144045745243655),
    ((15, 2, 1, 4, true, false), 4, 11235031489419522113),
    ((15, 3, 0, 0, false, false), 273, 17574459093146947755),
    ((15, 3, 0, 1, false, false), 169, 12641077602008764686),
    ((15, 3, 0, 2, false, false), 169, 17695978108204670871),
    ((15, 3, 1, 0, true, false), 441, 9800855985127809663),
    ((15, 3, 1, 1, true, false), 169, 17695978108204670871),
    ((15, 3, 1, 2, true, false), 169, 17695978108204670871),
    ((16, 2, 0, 0, false, false), 16, 11070801404016109169),
    ((16, 2, 1, 0, true, false), 8, 42775473595175857),
    ((17, 2, 0, 0, false, false), 4, 11497651155724191729),
    ((17, 2, 1, 0, true, false), 4, 11497651155724191729),
    ((18, 2, 0, 0, false, false), 90, 12779753124811313063),
    ((18, 2, 1, 0, true, false), 100, 9254676925754922005),
    ((20, 3, 0, 4, false, false), 32, 9006809118946560773),
    ((20, 3, 0, 5, false, false), 32, 16933261632307749861),
    ((20, 3, 1, 4, true, false), 32, 9006809118946560773),
    ((20, 3, 1, 5, true, false), 32, 16879279209654378981),
    ((20, 4, 0, 0, false, false), 384, 13896054586909468005),
    ((20, 4, 0, 1, false, false), 384, 8328531649292573509),
    ((20, 4, 0, 2, false, false), 384, 7970016758921619429),
    ((20, 4, 0, 3, false, false), 384, 579764512838247397),
    ((20, 4, 1, 0, true, false), 128, 6548023477798805621),
    ((20, 4, 1, 1, true, false), 128, 18373816900791257029),
    ((20, 4, 1, 2, true, false), 128, 15738094279890568709),
    ((20, 4, 1, 3, true, false), 128, 18174889988786232949),
    ((21, 3, 0, 1, false, false), 729, 8317548879738282061),
    ((21, 3, 0, 2, false, false), 243, 14459342005451426251),
    ((21, 3, 0, 3, false, false), 486, 16639009356404623245),
    ((21, 3, 1, 1, true, false), 729, 8317548879738282061),
    ((21, 3, 1, 2, true, false), 81, 1885737007009369995),
    ((21, 3, 1, 3, true, false), 324, 10247581748739853137),
    ((21, 4, 0, 0, false, false), 6561, 13814370373288288907),
    ((21, 4, 1, 0, true, false), 6561, 13814370373288288907),
];

#[test]
fn every_semantic_group_keeps_its_pre_compaction_language() {
    let language = language();
    let expected: BTreeMap<Key, (usize, u64)> = BASELINE
        .iter()
        .map(|(key, patterns, hash)| (*key, (*patterns, *hash)))
        .collect();
    assert_eq!(expected.len(), BASELINE.len(), "duplicate baseline key");
    let mut differences = Vec::new();
    for (key, pairs) in &language {
        let actual = (pairs.len(), fnv(canonical(pairs).as_bytes()));
        match expected.get(key) {
            Some(e) if *e == actual => {}
            Some(e) => differences.push(format!("{key:?}: expected {e:?}, found {actual:?}")),
            None => differences.push(format!("{key:?}: new group {actual:?}")),
        }
    }
    for key in expected.keys() {
        if !language.contains_key(key) {
            differences.push(format!("{key:?}: group disappeared"));
        }
    }
    assert!(
        differences.is_empty(),
        "language baseline differs in {} group(s):\n{}",
        differences.len(),
        differences.join("\n")
    );
    assert_eq!(language.len(), 145);
}

#[test]
fn global_language_totals_are_unchanged() {
    let language = language();
    let mut all = BTreeSet::new();
    let mut ordinary = BTreeSet::new();
    for (key, pairs) in &language {
        all.extend(pairs.iter().cloned());
        if !key.4 {
            ordinary.extend(pairs.iter().cloned());
        }
    }
    let single = all.iter().filter(|(_, a)| a.is_empty()).count();
    assert_eq!(
        (all.len(), all.len() - single, single, ordinary.len()),
        (33968, 33834, 134, 27777)
    );
}

/// Prints the table above after an intended language change:
/// `cargo test -p watad-lugha --test language_baseline -- --ignored --nocapture`.
#[test]
#[ignore = "regenerates BASELINE; review every changed group before committing"]
fn print_language_baseline() {
    for (key, pairs) in language() {
        println!(
            "({key:?}, {}, {}),",
            pairs.len(),
            fnv(canonical(&pairs).as_bytes())
        );
    }
}
