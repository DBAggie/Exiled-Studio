//! Numbered stat families (the 1.0 data run, Putrid Seed growth): stats the
//! game numbers `<family>1` to `<family>n` and describes with one text, so a
//! line of one reads as all of them (ambiguous). The game's own order
//! decides the number: the `k`-th such line of an item is `<family>k`.
//!
//! The one family: a Putrid Seed's anointments,
//! `local_jewel_blightcore_granted_passive_hash_1` to `_4`, each "1 added
//! passive skill is {0}" (`passive_hash`). PoB v2.69.0 reads them in the
//! item's order too (`Item.lua` 2515 to 2518: `jewelData.blightcoreNotables`
//! is the `BlightcoreNotable` list in line order; `ClusterJewels.lua`
//! `blightcoreNotableIndex` maps each grown notable to its number).

use crate::resolve::{Candidate, ResolvedStat};

/// A Putrid Seed's anointments, by prefix.
pub const PUTRID_SEED: &str = "local_jewel_blightcore_granted_passive_hash_";

/// The families, by prefix.
pub const FAMILIES: &[&str] = &[PUTRID_SEED];

/// The family every candidate of an ambiguous line belongs to: each
/// candidate one stat, `<family><n>` for a positive `n`, the numbers
/// distinct. `None` for any other set of candidates.
#[must_use]
pub fn family(cs: &[Candidate]) -> Option<&'static str> {
    let first = cs.first()?;
    let [s] = first.stats.as_slice() else {
        return None;
    };
    let family = FAMILIES.iter().find(|f| number(&s.stat, f).is_some())?;
    let mut seen = Vec::new();
    for c in cs {
        let [s] = c.stats.as_slice() else {
            return None;
        };
        let n = number(&s.stat, family)?;
        if seen.contains(&n) {
            return None;
        }
        seen.push(n);
    }
    Some(family)
}

/// The stats of the candidate numbered `k` of `family`, if one is.
#[must_use]
pub fn numbered(cs: &[Candidate], family: &str, k: u32) -> Option<Vec<ResolvedStat>> {
    cs.iter()
        .find(|c| {
            c.stats
                .first()
                .is_some_and(|s| number(&s.stat, family) == Some(k))
        })
        .map(|c| c.stats.clone())
}

/// `n` of a stat `<family><n>`, `n` positive.
fn number(stat: &str, family: &str) -> Option<u32> {
    let n: u32 = stat.strip_prefix(family)?.parse().ok()?;
    (n > 0).then_some(n)
}

#[cfg(test)]
mod tests {
    use loom_data::stat_desc::{DescRef, Hand, StatValue};

    use super::{PUTRID_SEED, family, number, numbered};
    use crate::resolve::{Candidate, RawValue, ResolvedStat};

    fn candidate(stats: &[&str]) -> Candidate {
        Candidate {
            at: DescRef {
                depth: 0,
                index: 0,
                hand: Hand::Main,
            },
            variant: 0,
            stats: stats
                .iter()
                .map(|s| ResolvedStat {
                    stat: (*s).to_owned(),
                    value: RawValue::Exact(StatValue::exact(7)),
                })
                .collect(),
            alternatives: Vec::new(),
        }
    }

    #[test]
    fn a_family_should_be_one_stat_each_numbered_once() {
        let f = PUTRID_SEED;
        let (a, b) = (format!("{f}1"), format!("{f}2"));
        let cs = vec![candidate(&[&b]), candidate(&[&a])];
        assert_eq!(family(&cs), Some(f));
        assert_eq!(
            numbered(&cs, f, 1).and_then(|s| s.first().map(|x| x.stat.clone())),
            Some(a.clone())
        );
        assert_eq!(numbered(&cs, f, 3), None);
        // Another stat among them, two stats in one, or a number twice.
        assert_eq!(family(&[candidate(&[&a]), candidate(&["other"])]), None);
        assert_eq!(family(&[candidate(&[&a, &b])]), None);
        assert_eq!(family(&[candidate(&[&a]), candidate(&[&a])]), None);
        assert_eq!(family(&[]), None);
    }

    #[test]
    fn number_should_read_the_suffix() {
        let f = PUTRID_SEED;
        assert_eq!(number(&format!("{f}3"), f), Some(3));
        assert_eq!(number(&format!("{f}0"), f), None);
        assert_eq!(number(&format!("{f}x"), f), None);
        assert_eq!(number("other_1", f), None);
    }
}
