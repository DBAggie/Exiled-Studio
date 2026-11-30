//! Putrid Seed growth (the 1.0 data run): the passives a Putrid Seed grows
//! from a Large Jewel Socket, as PoB v2.69.0 grows them
//! (`PassiveTree.lua` 680 to 700, `PassiveSpec:BuildBlightcoreSubgraph`
//! 1911 to 1966).
//!
//! 3.30's tree has 72 such passives, 12 at each of the six Large Jewel
//! Sockets: 8 small passives with their own stats and 4 notables named
//! "Mycelial Growth" with none. The game marks them by their art
//! ([`loom_data::bundle::passives::BLIGHT_ALTERNATE_TREE`]). The tree
//! ([`Layouts::read`]) cuts their links out of its graph and keeps them
//! here: each socket's passives (the links of a group of them reach one
//! socket, PoB's `proxyKey` group), their links, and each notable's number
//! (1 to 4, the passive's ID `blight_grown_notable_<n>_...`, as PoB's
//! `Export/Scripts/cluster.lua` reads it).
//!
//! [`grow`] puts a socketed seed's passives back on a copy of the tree: the
//! socket's 12 passives with their links among themselves and to the
//! socket, modelled. The notable numbered `k` takes the seed's `k`-th
//! anointment ([`Seed::notables`]): the anointed notable's name and the
//! stat "Allocates <notable>" (`mod_granted_passive_hash`, PoB's
//! `sd = { "Allocates " .. notable.dn }`); a notable without one stays a
//! "Mycelial Growth" with no stats.

use std::collections::{BTreeMap, BTreeSet};

use loom_data::bundle::passives::{Passive, StatAmount};

use crate::graph::{Kind, Node, Tree};

/// The stat "Allocates <notable>" a grown notable takes.
pub const GRANTED_PASSIVE_STAT: &str = "mod_granted_passive_hash";

/// The prefix of a grown notable's passive ID, before its number.
const NOTABLE_ID: &str = "blight_grown_notable_";

/// The grown passives of a tree (module docs); empty for a tree without
/// them (every tree before 3.30).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Layouts {
    /// Each Large Jewel Socket's grown passives, ascending.
    pub sockets: BTreeMap<u32, Vec<u32>>,
    /// Their links (among themselves and to their socket), each once,
    /// lower number first; cut from the tree's graph.
    pub links: Vec<(u32, u32)>,
    /// Each grown notable's number, 1 to 4.
    pub notables: BTreeMap<u32, u32>,
}

impl Layouts {
    /// Reads the grown passives of `nodes` (`passives` by node number) and
    /// cuts their links out of the graph. A group of linked grown passives
    /// whose links reach no socket, or more than one, is left out of
    /// [`Layouts::sockets`] (3.30 has none).
    pub(crate) fn read(
        passives: &BTreeMap<i64, &Passive>,
        nodes: &mut BTreeMap<u32, Node>,
    ) -> Self {
        let grown: BTreeSet<u32> = nodes
            .keys()
            .copied()
            .filter(|n| {
                passives
                    .get(&i64::from(*n))
                    .is_some_and(|p| p.blight_grown())
            })
            .collect();
        if grown.is_empty() {
            return Self::default();
        }
        let socket = |n: u32| {
            nodes
                .get(&n)
                .is_some_and(|x| matches!(x.kind, Kind::JewelSocket | Kind::ClusterSocket))
        };
        let mut links = BTreeSet::new();
        for &a in &grown {
            for &b in nodes.get(&a).map_or(&[][..], |x| x.neighbours.as_slice()) {
                if grown.contains(&b) || socket(b) {
                    links.insert((a.min(b), a.max(b)));
                }
            }
        }
        // Groups of linked grown passives, each by its one socket.
        let mut sockets: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        let mut seen = BTreeSet::new();
        for &start in &grown {
            if seen.contains(&start) {
                continue;
            }
            let mut group = BTreeSet::new();
            let mut queue = vec![start];
            while let Some(a) = queue.pop() {
                if !group.insert(a) {
                    continue;
                }
                for &(x, y) in &links {
                    let other = if x == a {
                        y
                    } else if y == a {
                        x
                    } else {
                        continue;
                    };
                    if grown.contains(&other) && !group.contains(&other) {
                        queue.push(other);
                    }
                }
            }
            seen.extend(group.iter().copied());
            let reached: BTreeSet<u32> = links
                .iter()
                .filter_map(|&(x, y)| {
                    if group.contains(&x) && !grown.contains(&y) {
                        Some(y)
                    } else if group.contains(&y) && !grown.contains(&x) {
                        Some(x)
                    } else {
                        None
                    }
                })
                .collect();
            if let [s] = reached.iter().copied().collect::<Vec<_>>().as_slice() {
                let to = sockets.entry(*s).or_default();
                to.extend(group);
                to.sort_unstable();
            }
        }
        let notables = grown
            .iter()
            .filter_map(|&n| {
                let id = &passives.get(&i64::from(n))?.id;
                let k: u32 = id
                    .strip_prefix(NOTABLE_ID)?
                    .split('_')
                    .next()?
                    .parse()
                    .ok()?;
                Some((n, k))
            })
            .collect();
        for node in nodes.values_mut() {
            if grown.contains(&node.id) {
                node.neighbours.clear();
            } else {
                node.neighbours.retain(|m| !grown.contains(m));
            }
        }
        Self {
            sockets,
            links: links.into_iter().collect(),
            notables,
        }
    }

    /// Whether `node` is a grown passive of some socket.
    #[must_use]
    pub fn contains(&self, node: u32) -> bool {
        self.sockets.values().any(|v| v.contains(&node))
    }
}

/// What a socketed Putrid Seed's lines say: its anointments, by number
/// (`local_jewel_blightcore_granted_passive_hash_<k>`, the passive's hash;
/// the host reads them from the item's stat IDs, ADR-015).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Seed {
    /// The notable each grown notable numbered `k` allocates, by `k`.
    pub notables: BTreeMap<u32, u32>,
}

/// `tree` with the passives of each seed in `seeds` (by socket) grown
/// (module docs). A seed in a socket without grown passives grows nothing
/// (PoB's `blightcoreLayouts[parentSocket.id]` is nil); an anointment of a
/// passive the tree does not have leaves its notable ungrown into it, as
/// PoB's `notableMap` lookup does. The tree itself when no seed grows.
#[must_use]
pub fn grow(tree: &Tree, seeds: &BTreeMap<u32, Seed>) -> Option<Tree> {
    let growing: Vec<(u32, &Seed)> = seeds
        .iter()
        .filter(|(s, _)| tree.blight.sockets.contains_key(s))
        .map(|(s, seed)| (*s, seed))
        .collect();
    if growing.is_empty() {
        return None;
    }
    let mut t = tree.clone();
    for (socket, seed) in growing {
        let layout: BTreeSet<u32> = tree.blight.sockets[&socket].iter().copied().collect();
        for &id in &layout {
            let granted = tree
                .blight
                .notables
                .get(&id)
                .and_then(|k| seed.notables.get(k))
                .and_then(|h| Some((*h, tree.node(*h)?.name.clone())));
            let Some(n) = t.nodes.get_mut(&id) else {
                continue;
            };
            n.modelled = true;
            n.cluster_area = false;
            if let Some((hash, name)) = granted {
                n.name = name;
                n.stats = vec![StatAmount {
                    stat: GRANTED_PASSIVE_STAT.to_owned(),
                    value: i64::from(hash),
                }];
            }
        }
        for &(a, b) in &tree.blight.links {
            let inside = |x: u32| layout.contains(&x) || x == socket;
            if !(inside(a) && inside(b)) {
                continue;
            }
            for (x, y) in [(a, b), (b, a)] {
                if let Some(n) = t.nodes.get_mut(&x)
                    && !n.neighbours.contains(&y)
                {
                    n.neighbours.push(y);
                    n.neighbours.sort_unstable();
                }
            }
        }
    }
    Some(t)
}
