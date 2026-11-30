# Passive tree parity with PoB

Passive tree plan, gate item 1 (layout), gate item 2 (allocation, on the bundle's own tree version), and T7's read-back. PoB is the pinned oracle (v2.67.2), run headless on the oracle runtime. These are maintainer-run records: they need the real bundle and the oracle checkout, which CI does not have.

## How it runs

```sh
tools/tree/parity.sh [bundle-dir]      # default local/tree/bundle-poe1-tree-a
```

The script verifies the oracle and runs three comparisons. It writes the records to `docs/tree/records/` and its working files to `local/tree/pob/`, and exits 0 when every record matches. PoB's side comes from `tools/oracle/data/pob_tree.lua`, which follows the pattern of `pob_data.lua`: it starts PoB with its own `HeadlessWrapper.lua`, writes only to its output (the oracle's write guard; any write it refuses is listed in the output), and with `zlib=` installs the oracle's inflate shim. Loom's side is `loom-parity-cli tree-parity`. The plan named an adapter protocol 5 for this. Instead, the script stays outside the adapter and its protocol, as `pob_data.lua` does, because it reads trees and specs, not calculations.

| Mode | PoB | loom |
|---|---|---|
| `layout` | `PassiveTree` as PoB builds it: each node's position (`ProcessNode`), links (`linkedId`), class and ascendancy starts, and the nodes its tree file has that the class removed | `loom_tree::Tree` from the bundle with the layout file |
| `alloc` | for each request: `ImportFromNodeList` with the class, ascendancy, and allocated set, then the target's `path` or `depends`, the allocated set after the import, and `CountAllocNodes` | `poe1::path`, `poe1::deallocate`, `poe1::points` on the same spec |
| `readback` | PoB loads a build loom exported (`loadBuildFromXML`), and each spec's class, ascendancy, nodes, mastery effects, and socketed jewels | the same file read by loom's PoB XML reader |

`alloc-requests` makes the requests from a seed: a class, perhaps an ascendancy, up to five allocations by loom's rules, then one target, either allocated (a deallocation case) or not. Because PoB starts from the same connected spec, its import keeps the allocated set unchanged, and the record checks that.

## Records (2026-11-15, bundle manifest `65952be5…`, tree 3_29)

**Layout** (`records/layout.json`): every one of the bundle's 2,987 nodes is accounted for. Their links are equal (2,943 nodes; the other 44 are below), and the 28 starts are equal (7 classes, 21 ascendancies).
- **2,884 nodes within 0.01** of PoB's position. Every main-tree node is in this group except two cluster jewel proxies.
- **59 within the export's rounding (up to 0.06).** GGG's export, which PoB's `tree.lua` carries, writes group centres rounded: 116 of 3_29's groups have one decimal. The game's psg, which the bundle carries, has them in full. These 59 are ascendancy, bloodline, and proxy nodes.
- **Ascendancies are compared under one offset each.** PoB's `fix_ascendancy_positions.py` moves every group of an ascendancy by one offset, to a point of PoB's choosing, because GGG's ascendancy positions "look scrambled". Loom draws GGG's positions, which sit outside the main tree, at least 564 units from its nearest node. The record lists each offset.
- **44 nodes PoB removes**: the legacy alternate ascendancies Primalist (11), Warden (15), and Warlock (18), which PoB's `PassiveTree.lua` drops. The bundle carries them, and loom keeps them as nodes it does not edit.
- PoB has 409 nodes the bundle lacks. These include cluster jewels' generated nodes and the seven ascendancy nodes PoB's script adds.

Gate item 1 asked for every node within 0.01. This record meets that for the main tree. Elsewhere it allows 0.1, because the export rounds, and it names each such node.

**Allocation** (`records/alloc.json`): 2,000 requests, seed 20261115, no differences.
- 1,364 allocations: 766 with a unique shortest path, equal node for node; 363 with tied paths, of equal length (loom's tie rule, plan T-f); 235 unreachable in both.
- 547 deallocations with equal removed sets. Requests whose target is a start are not counted, because loom never removes a start.
- 2,000 point counts equal (passive and ascendancy).

**Read-back** (`records/readback-*.json`): three community builds on 3_29 were edited through the application's commands by `crates/loom-app/tests/tree_workflow.rs` (`edited_builds_should_be_exported_for_pob_to_read_back`). The edits allocate the two nearest keystones, choose a mastery effect, remove the first keystone's path, switch to another ascendancy, allocate its nearest notable, and move a socketed jewel (not a cluster jewel) to an allocated empty socket (`SocketJewel`) where the build has one. The builds were then exported, and PoB read every spec with the same nodes, mastery effects, jewels, class, and ascendancy as loom, plus the build's class and ascendancy names: ice-nova 4 of 4 specs, Facebreaker 11 of 11, Animate Guardian 1 of 1. Facebreaker Luminary has 11 specs with cluster jewels, a bloodline, and a timeless jewel; loading it needs the inflate shim.

## Older versions (T4 and T8, 2026-11-16)

The tree packs 3_25 to 3_28 ([tree-packs.md](tree-packs.md)) were compared with PoB's tree of the same version, using `TREES="3_25 3_26 3_27 3_28" tools/tree/parity.sh <bundle>`. PoB's `pob_tree.lua` takes `tree=<version>` in both modes, and loom compares against the bundle's pack of that version. The bundle is the real one with all four packs (manifest `4814e3ac…`). The requests use the same seed, 20261115, with 2,000 per version. No record has a difference.

| Version | Nodes | Within 0.01 | PoB removes | Allocations (unique / tied / unreachable) | Deallocations | Points |
|---|---|---|---|---|---|---|
| 3_25 | 2,735 | 2,735 | 0 | 1,374 (798 / 387 / 189) | 530 | 2,000 |
| 3_26 | 2,752 | 2,752 | 0 | 1,365 (798 / 384 / 183) | 542 | 2,000 |
| 3_27 | 2,880 | 2,836 | 44 | 1,373 (769 / 409 / 195) | 540 | 2,000 |
| 3_28 | 2,935 | 2,891 | 44 | 1,373 (775 / 417 / 181) | 515 | 2,000 |

Every allocation, deallocation, and point count is equal. Links and the class and ascendancy starts are equal, with one exception, which the layout record accounts for rather than counting it as a difference:

- **3_25's mastery 49391** (Attack Mastery) has a link to 20953 in PoB's own `TreeData/3_25/tree.lua` that GGG's export does not have, at either 3.25 tag (3.25.0 and 3.25.3d). A mastery is never on a path, so no allocation can differ, and 3_25's allocation record agrees. The record lists such links under `pob_only_mastery_links`. A link difference that does not touch a mastery is still a difference.

Before 3_27, PoB's tree has no legacy alternate ascendancy to remove. From 3_27, PoB removes the same 44 nodes as on 3_29.

**Conversion** (`records/convert-<version>.json` and `convert-public-<version>.json`, gate item 2's "version-conversion drops"). `tree-parity convert` takes specs made on an older pack and converts them with `loom_tree::poe1::convert`, the function the app's `convert-tree-version` uses. PoB's side imports the same node lists on its latest tree, 3_29, through `ImportFromNodeList`, the step its `ConvertToVersion` takes (`RestoreUndoState`). The two specs after conversion are compared node for node.

| Specs | 3_25 | 3_26 | 3_27 | 3_28 |
|---|---|---|---|---|
| Seeded requests (2,000 each), equal to PoB | 2,000 | 2,000 | 2,000 | 2,000 |
| … of which lose nodes | 11 (19 nodes) | 4 (8) | 5 (9) | 0 |
| The public builds' own specs, equal to PoB | none saved | none saved | 7 of 7 | 58 of 58 |
| … of which lose nodes | | | 7 (49 nodes) | 49 (404 nodes) |

The seeded specs are small (at most five allocations), so few lose nodes. The public builds' specs are full trees: `tools/tree/spec_requests.py` takes every spec saved on an older version from the community fixtures. Their dropped nodes are all masteries, because a request carries no mastery choices and PoB allocates no mastery without one; no regular passive of theirs is gone on 3_29. A request carries no jewels either, so the nested cluster sockets are left out on both sides, as PoB's spec leaves them out without their jewels.

Two rules came from this comparison:
- A converted mastery stays only with a chosen effect the new tree gives it. PoB's import skips a mastery with no selection (`PassiveSpec.lua` 282 to 283), and `BuildAllDependsAndPaths` drops one whose effect its tree does not know (1393 to 1420). The records check only the first half, because the requests carry no mastery choices. The other two cases, a known effect kept and an unknown one dropped, follow PoB's code and are tested on the synthetic tree (`conversion_should_keep_only_what_the_tree_gives`), not against the oracle.
- `pob_tree.lua alloc` now clears the spec before each request. PoB's `ResetNodes` keeps every ascendancy start allocated, so a bloodline start from one public build carried into the next request. The seeded records are unaffected: their requests never allocate a bloodline, and `SelectClass` and `SelectAscendClass` replace class and ascendancy starts.

## What the comparison found

The first allocation run showed that loom allocated cluster jewels' position proxies and nested sockets, which PoB's spec leaves out (`PassiveSpec:Init`: proxies, proxy groups, sockets with a parent). `loom_tree::Node::cluster_area` now marks them: the nested expansion sockets, the groups holding one, and stat-less non-socket nodes linked to one. This gives exactly PoB's 78 nodes on 3_29. They are not modelled, not drawn, and kept in a spec. Allocating a cluster jewel's nodes is T3.

## Not covered

- Masteries in `alloc` and `convert`: the requests carry none, so mastery choice is checked only by the read-back, and conversion's mastery rule only for masteries without a choice.
- Radius jewels (Intuitive Leap and the like, T-f): modelled ([editor.md](editor.md)), but not in `alloc`'s requests. PoB's read-back of the Essence Drain build keeps the three nodes its jewel holds, as loom's rule does with the game's radii times the tree scale (equal to PoB's). The data-parity table `jewel_radii` checks the scaled radii: 15 values, 0 differences ([editor.md](editor.md), "The real radii").
- Cluster subgraphs in `alloc`'s requests. T3's subgraphs are checked by the tests and the `cluster_jewels` data-parity table in [cluster-jewels.md](cluster-jewels.md), "Checks". The corpus builds with cluster jewels through `calc-parity` are maintainer-run.
- Versions before 3_25, which have no pack.
- CI cannot re-run the records, because their inputs are local. `tree_parity`'s test `the_committed_tree_records_should_match_and_add_up` checks each committed record: the 3_29 ones and the `layout-<version>` and `alloc-<version>` ones alike. Each must have no differences, its counts must account for every node, request, and spec, and its hashes must be SHA-256.

## 3.30 and PoB v2.69.0 (2026-11-30)

1.0's data run (`dev/active/data-run-3-30/`, D3) re-made every record. The oracle is PoB v2.69.0 (`docs/parity/oracle-pins.md`). The bundle is the 3.30 evidence bundle, Steam build 26856720, with packs 3_29 to 3_25 (`local/dr30/r1-3_25`, manifest `6c3fb97e…`; [tree-packs.md](tree-packs.md), "3.30"). The bundle's own tree is now 3_30, and 3_29 is a pack, so `records/layout.json`, `alloc.json`, and the read-backs are 3_30's. The per-version records gain 3_29, and every conversion goes to 3_30. The command was `TREES="3_25 3_26 3_27 3_28 3_29" tools/tree/parity.sh local/dr30/r1-3_25`. Its public-spec step called `python3`, which on Windows is a stub, so it was run by hand; the script now falls back to `python`.

**Every record has no difference.**

| Version | Nodes | Links equal | PoB nodes not carried | Allocations (unique / tied / unreachable) | Deallocations | Points equal | Conversion to 3_30: specs equal (with drops, nodes dropped) |
|---|---|---|---|---|---|---|---|
| 3_25 | 2,735 | 2,734 | 407 | 1,374 (798 / 387 / 189) | 530 | 2,000 | 2,000 (11, 19) |
| 3_26 | 2,752 | 2,752 | 407 | 1,365 (798 / 384 / 183) | 542 | 2,000 | 2,000 (4, 8) |
| 3_27 | 2,880 | 2,836 | 407 | 1,373 (769 / 409 / 195) | 540 | 2,000 | 2,000 (5, 9) |
| 3_28 | 2,935 | 2,891 | 409 | 1,373 (775 / 417 / 181) | 515 | 2,000 | 2,000 (0, 0) |
| 3_29 | 2,987 | 2,943 | 409 | 1,364 (766 / 363 / 235) | 547 | 2,000 | 2,000 (0, 0) |
| 3_30 | 3,059 | 3,015 | 409 | 1,364 (766 / 363 / 235) | 547 | 2,000 | (the bundle's own) |

The public community builds' own specs converted to 3_30 all equal PoB's:
- 3_27: 7 of 7 (7 with drops, 49 nodes dropped);
- 3_28: 58 of 58 (49 with drops, 404 dropped);
- 3_29: 136 of 136 (122 with drops, 933 dropped).

PoB drops the same nodes. The three read-backs equal PoB's, every spec in each.

**The Blightcore passives.** The first run on the 3.30 bundle had 186 allocation differences. 3.30's 72 passives that a Putrid Seed grows were allocated as tree nodes; PoB leaves them out. The bundle now marks them from the game's data (`ui_art`), and the tree leaves them out ([tree-packs.md](tree-packs.md), "The Blightcore passives (3.30)").

**The read-back test** converts a fixture's 3_29 spec to the data's version before editing it, as the app asks for a spec on another version (`tree_workflow.rs`).
