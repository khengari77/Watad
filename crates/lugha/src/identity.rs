//! Content identity of a profile, beside its hand-set [`ProfileId`].
//!
//! A revision number names a definition by convention; after an edit, the same
//! number can name different content. The content hash names what replay
//! actually reads: the lowered kernel (`MeterProfile::kernel`) and the poem
//! requirement groups, written as the canonical text of
//! `spec/certificate-v1.md` §1 and hashed with 64-bit FNV-1a.
//!
//! FNV-1a is not collision-resistant. It detects an edit to a profile; it
//! does not stop someone who wants two different profiles with one hash, and
//! it is no signature. Nothing sound rests on it: a certificate is accepted
//! only after replay against the verifier's own profile.
//!
//! [`ProfileId`]: crate::meter::ProfileId

use crate::meter::MeterProfile;
use core::fmt::{self, Write as _};
use watad_checker::{choice::Rule, language::Slot, verse::BindingPolicy};

/// The first line of the canonical text, with its version.
pub const HEADER: &str = "watad-profile 1";

/// A profile's content hash: 64-bit FNV-1a of its canonical text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ContentHash(pub u64);

/// Written `fnv1a64:` and sixteen lowercase hexadecimal digits.
impl fmt::Display for ContentHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "fnv1a64:{:016x}", self.0)
    }
}

/// 64-bit FNV-1a (offset basis `0xcbf29ce484222325`, prime `0x100000001b3`).
pub fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// The canonical text of `p`'s lowered profile (`spec/certificate-v1.md` §1).
///
/// The id is left out, so identity follows content: two ids with equal
/// content share a hash, and a certificate names both. Named recipes, the
/// source string and the circle origin are left out too: replay does not
/// read them.
pub fn canonical(p: &MeterProfile) -> String {
    let k = p.kernel();
    let mut s = String::new();
    let _ = writeln!(s, "{HEADER}");
    let _ = writeln!(
        s,
        "binding {}",
        match k.binding {
            BindingPolicy::FixedDarbClass => "fixed",
            BindingPolicy::Unconstrained => "free",
        }
    );
    for f in &k.forms {
        let _ = writeln!(
            s,
            "form context={} initial-only={} class={}",
            f.context,
            u8::from(f.initial_only),
            f.class.0
        );
        slots(&mut s, "sadr", &f.sadr);
        slots(&mut s, "ajuz", &f.ajuz);
        rules(&mut s, "sadr-rule", &f.sadr_rules);
        rules(&mut s, "ajuz-rule", &f.ajuz_rules);
    }
    for group in &p.definition().requirements {
        s.push_str("requirement");
        for i in group {
            let _ = write!(s, " {i}");
        }
        s.push('\n');
    }
    s
}

/// The hash of [`canonical`].
pub fn content_hash(p: &MeterProfile) -> ContentHash {
    ContentHash(fnv1a64(canonical(p).as_bytes()))
}

/// `key` then one field per slot, each its words joined by `,`, each word its
/// kernel codes as digits.
fn slots(s: &mut String, key: &str, slots: &[Slot]) {
    s.push_str(key);
    for slot in slots {
        s.push(' ');
        for (i, word) in slot.words.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            digits(s, word.iter().copied());
        }
    }
    s.push('\n');
}

/// One line per rule: `key left right left-flags right-flags`.
fn rules(s: &mut String, key: &str, rules: &[Rule]) {
    for r in rules {
        let _ = write!(s, "{key} {} {} ", r.left, r.right);
        digits(s, r.left_deleted.iter().map(|d| u8::from(*d)));
        s.push(' ');
        digits(s, r.right_deleted.iter().map(|d| u8::from(*d)));
        s.push('\n');
    }
}

/// Codes back to back, one digit each. The canonical text is injective only
/// because every code is `0` or `1` (`adapter::beat_code`, deletion flags) and
/// slots and words are non-empty (`slots_valid`); a wider code alphabet needs
/// a separator here.
fn digits(s: &mut String, codes: impl Iterator<Item = u8>) {
    for c in codes {
        debug_assert!(c <= 1, "kernel code {c} is not one digit of 0/1");
        let _ = write!(s, "{c}");
    }
}
