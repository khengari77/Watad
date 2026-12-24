//! Typed snapshot of the live catalog for the explorer.
//!
//! Every index in the snapshot is zero-based. The edge sets are the
//! projection of the verified `watad_checker::expand::assignments` onto
//! adjacent feet, and the per-pair witness flag comes from the verified
//! `watad_checker::obligations::check_requirements`, so the browser draws
//! permissions and evaluates none.
use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde::Serialize;
use watad_checker::{
    expand, language,
    morphology::Action,
    obligations::{Requirements, check_requirements},
    structured::FootSlot,
    verse::BindingPolicy,
};
use watad_daira::{CircleId, MeterName};
use watad_lugha::{catalog, meter::MeterProfile, program::Change};

/// Bumped whenever a consumer would have to change.
pub const SCHEMA: u32 = 3;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Profile(#[from] watad_lugha::meter::Error),
    #[error("{meter:?} form {form}: {what}")]
    Shape {
        meter: MeterName,
        form: usize,
        what: &'static str,
    },
    #[error("{meter:?}: the {layer} has {found} forms, the definition {expected}")]
    Forms {
        meter: MeterName,
        layer: &'static str,
        found: usize,
        expected: usize,
    },
    #[error("context {0} carries flags the explorer cannot name")]
    Context(u16),
}

#[derive(Serialize)]
pub struct Snapshot {
    pub schema: u32,
    pub contexts: Vec<Context>,
    pub circles: Vec<Circle>,
    pub meters: Vec<Meter>,
}

/// Names for each context value used by some group, built from the
/// catalog's own flag bits.
#[derive(Serialize)]
pub struct Context {
    pub value: u16,
    pub name: String,
    pub ridf: bool,
}

#[derive(Serialize)]
pub struct Circle {
    pub id: usize,
    pub name: &'static str,
}

#[derive(Serialize)]
pub struct Meter {
    pub id: usize,
    pub name: &'static str,
    pub circle: usize,
    pub feet: Vec<&'static str>,
    pub rotation: usize,
    pub used: bool,
    #[serde(flatten)]
    pub usage: Option<Usage>,
}

#[derive(Serialize)]
pub struct Usage {
    pub profile: [u16; 2],
    pub source: &'static str,
    /// Whether a poem must keep one darb class throughout.
    pub binding: Binding,
    /// Number of source rows in the catalog definition.
    pub count: usize,
    /// Distinct half templates; rows refer to them by index.
    pub halves: Vec<Half>,
    pub groups: Vec<Group>,
    pub requirements: Vec<Vec<usize>>,
}

#[derive(Serialize, PartialEq, Eq, Hash, Clone)]
pub struct Half {
    pub slots: Vec<Slot>,
    /// The lowered per-half exclusion rules, as the kernel enforces them.
    pub rules: Vec<Rule>,
    /// `edges[k]` lists the permitted `[choice at k, choice at k + 1]` pairs:
    /// exactly the pairs that occur together in a complete assignment.
    pub edges: Vec<Vec<[usize; 2]>>,
}

#[derive(Serialize, PartialEq, Eq, Hash, Clone)]
pub struct Slot {
    pub base: &'static str,
    pub choices: Vec<Choice>,
}

#[derive(Serialize, PartialEq, Eq, Hash, Clone)]
pub struct Choice {
    /// Beats: `/` mutaharrik, `0` sakin.
    pub word: String,
    /// Original letters of the base foot this alternative deletes, the
    /// positions the exclusion rules name.
    pub deleted: Vec<usize>,
    pub operations: Vec<Operation>,
}

#[derive(Serialize, PartialEq, Eq, Hash, Clone)]
pub struct Operation {
    pub name: &'static str,
    pub kind: Kind,
}

#[derive(Serialize, PartialEq, Eq, Clone, Copy, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Binding {
    FixedDarbClass,
    Unconstrained,
}

impl From<BindingPolicy> for Binding {
    fn from(policy: BindingPolicy) -> Self {
        match policy {
            BindingPolicy::FixedDarbClass => Binding::FixedDarbClass,
            BindingPolicy::Unconstrained => Binding::Unconstrained,
        }
    }
}

#[derive(Serialize, PartialEq, Eq, Hash, Clone, Copy, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Sound,
    Zihaf,
    Illa,
    NonbindingIlla,
}

#[derive(Serialize, PartialEq, Eq, Hash, Clone)]
pub struct Rule {
    pub left: usize,
    pub left_letter: usize,
    pub right: usize,
    pub right_letter: usize,
}

#[derive(Serialize)]
pub struct Group {
    pub feet: usize,
    pub context: u16,
    pub class: u16,
    pub initial: bool,
    pub single: bool,
    /// `[source row, sadr half, ajuz half]`.
    pub rows: Vec<[usize; 3]>,
    /// Distinct `(sadr, ajuz)` half pairs, in order of first appearance.
    pub pairs: Vec<Pair>,
    /// Every sadr half of the group pairs with every ajuz half.
    pub cartesian: bool,
}

#[derive(Serialize)]
pub struct Pair {
    pub sadr: usize,
    pub ajuz: usize,
    /// Source rows with exactly these halves.
    pub rows: Vec<usize>,
    /// These rows alone satisfy the profile's poem-level requirements.
    pub witness: bool,
}

pub fn kind(change: &Change) -> Kind {
    match change {
        Change::Unchanged => Kind::Sound,
        Change::Zihaf(_) => Kind::Zihaf,
        Change::Illa(_) => Kind::Illa,
        Change::NonbindingIlla(_) | Change::Tashith => Kind::NonbindingIlla,
    }
}

fn context(value: u16) -> Result<Context, Error> {
    if value & !catalog::TASRI & !catalog::RIDF != 0 {
        return Err(Error::Context(value));
    }
    let ridf = value & catalog::RIDF != 0;
    let mut name = String::from(if value & catalog::TASRI != 0 {
        "تصريع"
    } else {
        "بلا تصريع"
    });
    if ridf {
        name.push_str(" · مع ردف");
    }
    Ok(Context { value, name, ridf })
}

/// Distinct half pairs of `rows`, each with the rows it stands for.
fn pairs(rows: &[[usize; 3]], requirements: &Requirements) -> Vec<Pair> {
    let mut pairs: Vec<Pair> = Vec::new();
    for &[row, sadr, ajuz] in rows {
        match pairs.iter_mut().find(|p| (p.sadr, p.ajuz) == (sadr, ajuz)) {
            Some(pair) => pair.rows.push(row),
            None => pairs.push(Pair {
                sadr,
                ajuz,
                rows: vec![row],
                witness: false,
            }),
        }
    }
    for pair in &mut pairs {
        pair.witness = check_requirements(requirements, &pair.rows);
    }
    pairs
}

/// Whether `pairs` holds every combination of its sadr and ajuz halves.
fn cartesian(pairs: &[Pair]) -> bool {
    let sadr: BTreeSet<_> = pairs.iter().map(|p| p.sadr).collect();
    let ajuz: BTreeSet<_> = pairs.iter().map(|p| p.ajuz).collect();
    pairs.len() == sadr.len() * ajuz.len()
}

/// Edges between adjacent feet that some complete assignment uses.
pub fn edges(slots: &[FootSlot], assignments: &[Vec<usize>]) -> Vec<Vec<[usize; 2]>> {
    (0..slots.len().saturating_sub(1))
        .map(|k| {
            assignments
                .iter()
                .map(|a| [a[k], a[k + 1]])
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect()
        })
        .collect()
}

fn half(profile: &MeterProfile, form: usize, sadr: bool) -> Result<Half, Error> {
    let d = profile.definition();
    let shape = |what| Error::Shape {
        meter: d.meter,
        form,
        what,
    };
    let source = &d.forms[form];
    let recipes = if sadr { &source.sadr } else { &source.ajuz };
    let kernel = &profile.kernel().forms[form];
    let words: &[language::Slot] = if sadr { &kernel.sadr } else { &kernel.ajuz };
    let structured = &profile.structured().forms[form];
    let (programs, rules) = if sadr {
        (&structured.sadr, &structured.sadr_constraints)
    } else {
        (&structured.ajuz, &structured.ajuz_constraints)
    };
    if recipes.len() != words.len() {
        return Err(shape("kernel half length differs"));
    }
    if recipes.len() != programs.len() {
        return Err(shape("structured half length differs"));
    }
    let feet = d.meter.feet();
    let mut slots = Vec::with_capacity(recipes.len());
    for (i, ((recipes, slot), programs)) in recipes.iter().zip(words).zip(programs).enumerate() {
        if recipes.len() != slot.words.len() {
            return Err(shape("kernel slot length differs"));
        }
        if recipes.len() != programs.programs.len() {
            return Err(shape("structured slot length differs"));
        }
        let base = feet.get(i).ok_or_else(|| shape("more slots than feet"))?;
        let choices = recipes
            .iter()
            .zip(&slot.words)
            .zip(&programs.programs)
            .map(|((recipe, word), program)| Choice {
                word: word
                    .iter()
                    .map(|b| if *b == 1 { '/' } else { '0' })
                    .collect(),
                deleted: program
                    .actions
                    .iter()
                    .enumerate()
                    .filter_map(|(k, a)| (*a == Action::Delete).then_some(k))
                    .collect(),
                operations: recipe
                    .iter()
                    .map(|change| Operation {
                        name: change.name_ar(),
                        kind: kind(change),
                    })
                    .collect(),
            })
            .collect();
        slots.push(Slot {
            base: base.name_ar(),
            choices,
        });
    }
    let assignments = expand::assignments(programs, rules);
    Ok(Half {
        edges: edges(programs, &assignments),
        rules: rules
            .iter()
            .map(|r| Rule {
                left: r.left,
                left_letter: r.left_letter,
                right: r.right,
                right_letter: r.right_letter,
            })
            .collect(),
        slots,
    })
}

fn intern(half: Half, pool: &mut Vec<Half>, ids: &mut HashMap<Half, usize>) -> usize {
    *ids.entry(half.clone()).or_insert_with(|| {
        pool.push(half);
        pool.len() - 1
    })
}

fn usage(profile: &MeterProfile) -> Result<Usage, Error> {
    let d = profile.definition();
    for (layer, found) in [
        ("kernel", profile.kernel().forms.len()),
        ("structured profile", profile.structured().forms.len()),
    ] {
        if found != d.forms.len() {
            return Err(Error::Forms {
                meter: d.meter,
                layer,
                found,
                expected: d.forms.len(),
            });
        }
    }
    let requirements = Requirements {
        groups: d.requirements.clone(),
    };
    let mut halves = Vec::new();
    let mut ids = HashMap::new();
    let mut groups: BTreeMap<(usize, u16, u16, bool, bool), Group> = BTreeMap::new();
    for (i, f) in d.forms.iter().enumerate() {
        let s = intern(half(profile, i, true)?, &mut halves, &mut ids);
        let a = intern(half(profile, i, false)?, &mut halves, &mut ids);
        let single = f.ajuz.is_empty();
        groups
            .entry((f.feet, f.context, f.class.0, f.initial_only, single))
            .or_insert_with(|| Group {
                feet: f.feet,
                context: f.context,
                class: f.class.0,
                initial: f.initial_only,
                single,
                rows: Vec::new(),
                pairs: Vec::new(),
                cartesian: false,
            })
            .rows
            .push([i, s, a]);
    }
    let mut groups: Vec<Group> = groups.into_values().collect();
    for group in &mut groups {
        group.pairs = pairs(&group.rows, &requirements);
        group.cartesian = cartesian(&group.pairs);
    }
    Ok(Usage {
        profile: [d.id.family, d.id.revision],
        source: d.source,
        binding: d.binding.into(),
        count: d.forms.len(),
        halves,
        groups,
        requirements: d.requirements.clone(),
    })
}

pub fn snapshot() -> Result<Snapshot, Error> {
    let mut meters = Vec::new();
    let mut contexts = BTreeSet::new();
    for meter in catalog::meters() {
        let usage = catalog::hashimi(meter)?.map(|p| usage(&p)).transpose()?;
        if let Some(usage) = &usage {
            contexts.extend(usage.groups.iter().map(|g| g.context));
        }
        meters.push(Meter {
            id: meter.id(),
            name: meter.name_ar(),
            circle: meter.circle().id(),
            feet: meter.feet().iter().map(|f| f.name_ar()).collect(),
            rotation: meter.rotation(),
            used: usage.is_some(),
            usage,
        });
    }
    Ok(Snapshot {
        schema: SCHEMA,
        contexts: contexts
            .into_iter()
            .map(context)
            .collect::<Result<_, _>>()?,
        circles: (0..)
            .map_while(CircleId::try_from_id)
            .map(|c| Circle {
                id: c.id(),
                name: c.name_ar(),
            })
            .collect(),
        meters,
    })
}

pub fn catalog() -> Result<String, Box<dyn std::error::Error>> {
    Ok(serde_json::to_string(&snapshot()?)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(beats: &[u8]) -> String {
        beats
            .iter()
            .map(|b| if *b == 1 { '/' } else { '0' })
            .collect()
    }

    /// Every complete path through the drawn edges, as choice tuples: any
    /// choice of the first foot, then only along drawn edges.
    fn paths(half: &Half) -> BTreeSet<Vec<usize>> {
        let mut paths = BTreeSet::from([Vec::new()]);
        for (k, slot) in half.slots.iter().enumerate() {
            paths = paths
                .into_iter()
                .flat_map(|p: Vec<usize>| {
                    (0..slot.choices.len())
                        .filter(|&c| k == 0 || half.edges[k - 1].contains(&[p[k - 1], c]))
                        .map(|c| [p.clone(), vec![c]].concat())
                        .collect::<Vec<_>>()
                })
                .collect();
        }
        paths
    }

    #[test]
    fn graph_preserves_every_source_row_and_compiled_half() {
        let graph = snapshot().unwrap();
        assert_eq!(graph.schema, SCHEMA);
        for (id, circle) in graph.circles.iter().enumerate() {
            assert_eq!(circle.id, id);
            assert_eq!(circle.name, CircleId::from_id(id).name_ar());
        }
        assert_eq!(graph.meters.len(), catalog::meters().count());
        let mut contexts = BTreeSet::new();
        for (item, meter) in graph.meters.iter().zip(catalog::meters()) {
            assert_eq!(item.id, meter.id());
            assert!(item.circle < graph.circles.len());
            let Some(profile) = catalog::hashimi(meter).unwrap() else {
                assert!(!item.used && item.usage.is_none());
                continue;
            };
            let usage = item.usage.as_ref().unwrap();
            contexts.extend(usage.groups.iter().map(|g| g.context));
            assert!(item.used);
            let d = profile.definition();
            assert_eq!(usage.binding, d.binding.into());
            assert_eq!(usage.count, d.forms.len());
            assert_eq!(usage.requirements, d.requirements);
            assert_eq!(usage.source, d.source);
            assert_eq!(usage.profile, [d.id.family, d.id.revision]);
            let mut seen = vec![false; d.forms.len()];
            for group in &usage.groups {
                for &[index, s, a] in &group.rows {
                    assert!(!seen[index], "source row appears twice");
                    seen[index] = true;
                    let f = &d.forms[index];
                    assert_eq!(
                        (group.class, group.context, group.initial, group.feet),
                        (f.class.0, f.context, f.initial_only, f.feet)
                    );
                    assert_eq!(group.single, f.ajuz.is_empty());
                    let kernel = &profile.kernel().forms[index];
                    let source = &profile.structured().forms[index];
                    for (half, words, programs, constraints, rules, recipes) in [
                        (
                            &usage.halves[s],
                            &kernel.sadr,
                            &source.sadr,
                            &source.sadr_constraints,
                            &kernel.sadr_rules,
                            &f.sadr,
                        ),
                        (
                            &usage.halves[a],
                            &kernel.ajuz,
                            &source.ajuz,
                            &source.ajuz_constraints,
                            &kernel.ajuz_rules,
                            &f.ajuz,
                        ),
                    ] {
                        assert_eq!(half.slots.len(), words.len());
                        assert_eq!(half.rules.len(), constraints.len());
                        for (k, slot) in half.slots.iter().enumerate() {
                            assert_eq!(slot.base, meter.feet()[k].name_ar());
                            assert_eq!(slot.choices.len(), words[k].words.len());
                            for (j, choice) in slot.choices.iter().enumerate() {
                                assert_eq!(choice.word, word(&words[k].words[j]));
                                let kinds: Vec<_> =
                                    recipes[k][j].iter().map(|c| c.name_ar()).collect();
                                let names: Vec<_> =
                                    choice.operations.iter().map(|o| o.name).collect();
                                assert_eq!(names, kinds);
                            }
                        }
                        // The exported deletions agree with the kernel's own flags.
                        assert_eq!(rules.len(), constraints.len());
                        for (rule, (exported, kernel_rule)) in
                            constraints.iter().zip(half.rules.iter().zip(rules))
                        {
                            assert_eq!(
                                (exported.left, exported.right),
                                (kernel_rule.left, kernel_rule.right)
                            );
                            assert_eq!(exported.left_letter, rule.left_letter);
                            assert_eq!(exported.right_letter, rule.right_letter);
                            for (side, letter, flags) in [
                                (rule.left, rule.left_letter, &kernel_rule.left_deleted),
                                (rule.right, rule.right_letter, &kernel_rule.right_deleted),
                            ] {
                                // One beat per original letter of the base foot.
                                let letters: usize =
                                    programs[side].units.iter().map(|u| u.beat_count()).sum();
                                assert!(letter < letters);
                                for (choice, flag) in half.slots[side].choices.iter().zip(flags) {
                                    assert_eq!(choice.deleted.contains(&letter), *flag);
                                }
                            }
                        }
                    }
                }
            }
            assert!(seen.iter().all(|seen| *seen), "graph omitted a source row");
        }
        // Exactly the contexts some group uses, each with a name.
        let exported: Vec<u16> = graph.contexts.iter().map(|c| c.value).collect();
        assert_eq!(exported, contexts.into_iter().collect::<Vec<_>>());
    }

    #[test]
    fn pairs_partition_the_rows_and_carry_the_poem_requirements() {
        let mut witnessed = BTreeSet::new();
        for meter in catalog::meters() {
            let Some(profile) = catalog::hashimi(meter).unwrap() else {
                continue;
            };
            let usage = usage(&profile).unwrap();
            let requirements = &profile.definition().requirements;
            for group in &usage.groups {
                let mut rows: Vec<usize> = Vec::new();
                for pair in &group.pairs {
                    for &row in &pair.rows {
                        assert!(group.rows.contains(&[row, pair.sadr, pair.ajuz]));
                    }
                    rows.extend(&pair.rows);
                    // One row of every requirement set among these rows.
                    let alone = requirements
                        .iter()
                        .all(|set| set.iter().any(|r| pair.rows.contains(r)));
                    assert_eq!(pair.witness, alone, "{meter:?}");
                    if !requirements.is_empty() {
                        witnessed.insert(pair.witness);
                    }
                }
                rows.sort_unstable();
                let mut all: Vec<usize> = group.rows.iter().map(|r| r[0]).collect();
                all.sort_unstable();
                assert_eq!(rows, all, "pairs must partition the group's rows");
                let distinct: BTreeSet<_> = group.pairs.iter().map(|p| (p.sadr, p.ajuz)).collect();
                assert_eq!(distinct.len(), group.pairs.len());
                let every = group.pairs.iter().all(|p| {
                    group
                        .pairs
                        .iter()
                        .all(|q| distinct.contains(&(p.sadr, q.ajuz)))
                });
                assert_eq!(group.cartesian, every, "{meter:?}");
            }
        }
        // Both answers occur, so the flag is not a constant.
        assert_eq!(witnessed, BTreeSet::from([false, true]));
    }

    #[test]
    fn a_missing_combination_is_not_cartesian() {
        // Every catalog group is Cartesian today, so the other answer is
        // checked here: sadr 0 pairs with ajuz 1 and 2, sadr 1 only with 1.
        let rows = [[0, 0, 1], [1, 0, 2], [2, 1, 1], [3, 0, 1]];
        let none = Requirements { groups: Vec::new() };
        let mut pairs = pairs(&rows, &none);
        assert_eq!(pairs.len(), 3);
        assert_eq!(pairs[0].rows, [0, 3]);
        assert!(!cartesian(&pairs));
        pairs.push(Pair {
            sadr: 1,
            ajuz: 2,
            rows: vec![4],
            witness: true,
        });
        assert!(cartesian(&pairs));
    }

    #[test]
    fn the_page_checks_the_schema_it_was_written_for() {
        let check = format!("DATA.schema!=={SCHEMA})");
        assert!(include_str!("../web/app.js").contains(&check));
    }

    #[test]
    fn drawn_paths_are_exactly_the_verified_assignments() {
        let mut saw_cut = false;
        for meter in catalog::meters() {
            let Some(profile) = catalog::hashimi(meter).unwrap() else {
                continue;
            };
            let usage = usage(&profile).unwrap();
            for group in &usage.groups {
                for &[index, s, a] in &group.rows {
                    let source = &profile.structured().forms[index];
                    for (half, programs, constraints) in [
                        (&usage.halves[s], &source.sadr, &source.sadr_constraints),
                        (&usage.halves[a], &source.ajuz, &source.ajuz_constraints),
                    ] {
                        let verified: BTreeSet<Vec<usize>> =
                            expand::assignments(programs, constraints)
                                .into_iter()
                                .collect();
                        // Every drawn edge is used by a verified assignment and
                        // every complete drawn path is one.
                        for (k, drawn) in half.edges.iter().enumerate() {
                            let used: BTreeSet<[usize; 2]> =
                                verified.iter().map(|a| [a[k], a[k + 1]]).collect();
                            assert_eq!(drawn.iter().copied().collect::<BTreeSet<_>>(), used);
                        }
                        assert_eq!(paths(half), verified, "{meter:?} form {index}");
                        let all: usize = half
                            .slots
                            .windows(2)
                            .map(|w| w[0].choices.len() * w[1].choices.len())
                            .sum();
                        let drawn: usize = half.edges.iter().map(Vec::len).sum();
                        saw_cut |= drawn < all;
                    }
                }
            }
        }
        assert!(saw_cut, "some rule must remove a drawn edge");
    }

    #[test]
    fn an_unconstrained_profile_is_reported_as_one() {
        let built = catalog::meters()
            .find_map(|m| catalog::hashimi(m).unwrap())
            .unwrap();
        let d = built.definition();
        let profile = MeterProfile::new(watad_lugha::meter::Definition {
            id: d.id,
            meter: d.meter,
            source: d.source,
            binding: BindingPolicy::Unconstrained,
            forms: d.forms.clone(),
            requirements: d.requirements.clone(),
        })
        .unwrap();
        assert_eq!(usage(&profile).unwrap().binding, Binding::Unconstrained);
    }

    #[test]
    fn binding_policies_keep_their_names() {
        assert_eq!(
            Binding::from(BindingPolicy::FixedDarbClass),
            Binding::FixedDarbClass
        );
        assert_eq!(
            Binding::from(BindingPolicy::Unconstrained),
            Binding::Unconstrained
        );
        let names = [Binding::FixedDarbClass, Binding::Unconstrained]
            .map(|b| serde_json::to_string(&b).unwrap());
        assert_eq!(names, [r#""fixed_darb_class""#, r#""unconstrained""#]);
        // The page gives each value its own rule and refuses any other.
        let page = include_str!("../web/app.js");
        assert!(page.contains("fixed_darb_class:'تثبت"));
        assert!(page.contains("unconstrained:'لا تثبت"));
        assert!(page.contains("if(!Object.hasOwn(BINDING,b))throw"));
    }

    #[test]
    fn operation_kinds_follow_the_change_variant() {
        use watad_lugha::{Illa, Zihaf};
        assert_eq!(kind(&Change::Unchanged), Kind::Sound);
        assert_eq!(kind(&Change::Zihaf(Zihaf::Khabn)), Kind::Zihaf);
        assert_eq!(kind(&Change::Illa(Illa::Hadhf)), Kind::Illa);
        assert_eq!(
            kind(&Change::NonbindingIlla(Illa::Tadhyil)),
            Kind::NonbindingIlla
        );
        assert_eq!(kind(&Change::Tashith), Kind::NonbindingIlla);
    }

    #[test]
    fn contexts_are_named_from_the_catalog_flags() {
        let named = |v| context(v).map(|c| (c.name, c.ridf)).ok();
        assert_eq!(named(0), Some(("بلا تصريع".into(), false)));
        assert_eq!(named(catalog::TASRI), Some(("تصريع".into(), false)));
        assert_eq!(
            named(catalog::RIDF),
            Some(("بلا تصريع · مع ردف".into(), true))
        );
        assert_eq!(
            named(catalog::TASRI | catalog::RIDF),
            Some(("تصريع · مع ردف".into(), true))
        );
        assert!(matches!(context(8), Err(Error::Context(8))));
    }

    #[test]
    fn identical_halves_share_one_node() {
        for meter in catalog::meters() {
            let Some(profile) = catalog::hashimi(meter).unwrap() else {
                continue;
            };
            let usage = usage(&profile).unwrap();
            let distinct: std::collections::HashSet<_> = usage.halves.iter().collect();
            assert_eq!(distinct.len(), usage.halves.len(), "{meter:?}");
        }
    }
}
