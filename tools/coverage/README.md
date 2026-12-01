# Coverage probes

This tool checks how much of the game the engine calculates. It belongs to the full-coverage plan, step F0 (`dev/active/full-coverage/`), which 1.0 includes since 2026-12-01.

It does three things:
- builds one synthetic build for each gem, support, unique variant, mod, passive and mastery effect, and config option PoB knows;
- runs every build through the engine;
- sorts each gap into a work class using PoB's own reading of the line.

Its allowlist (`allowed.json`) is the plan's gate 1. A maintainer or an agent runs it; it is not run in CI.

## Run it
From the repository root, in Git Bash:

```sh
cargo build --release --locked -p loom-parity-cli
CORPUS="/d/Documents/Path of Building/Builds" sh tools/coverage/run.sh local/coverage/run1 <bundle>
python tools/coverage/coverage.py check local/coverage/run1
```

- `<bundle>` is a data bundle folder, for example `local/dr30/r4-3_25` (3.30.0.1).
- `TREE` picks the tree version. The default is `3_30`, PoB's latest at the pin.
- `CORPUS` is optional. The private builds are read only as counts: no line, name, or file of theirs reaches an output (ADR-007).
- A run takes about ten minutes.

`run.sh` does these steps in order:
1. `coverage.py gen` writes the probe builds.
2. `calc-run` runs each probe folder, the public builds, and the corpus.
3. `coverage.py texts` collects the PoB text of every unmapped stat:
   - for items, the probe's own item line, taken from PoB's data. A hybrid mod's lines are searched for the stat's own line, and a line is also tried joined with the next, as `Item.lua` does;
   - for passives, PoB's node lines, split and joined the way `PassiveTree.lua` does.

   Each stat is matched to its own line through the bundle's stat descriptions.
4. `tools/oracle/data/pob_parse_lines.lua` gets PoB's parse of those lines from the pinned PoB.
5. `coverage.py tables` writes `tables/`.

## The probes
| Probe | Builds |
|---|---|
| `gem` | each active gem as the main skill, with a weapon it can use |
| `gem-other-nofull` | each active gem in a second group beside Fireball, outside the full DPS pass |
| `support` | each support on the first host skill its types allow |
| `unique` | each unique and current variant, as PoB's export writes it, in its slot (jewels in a socket). Legacy variants ("Pre 3.x") are left out (plan Q7) |
| `mod` | PoB's mod tables as rare items, on a base each mod rolls on |
| `tree` | per ascendancy, every node of the current tree, and each mastery's effects in rounds |
| `config` | each config option of the UI's catalogue, set on its own |

Each reason goes to its subject: the gem, unique, mod, node, or option.
- **Support:** keeps any reason from its own gem, plus any reason its host skill does not have on its own.
- **Gem beside Fireball:** keeps the same, against Fireball.

## The tables (`tables/`)
| File | What it holds |
|---|---|
| `stats.tsv` | each unmapped stat: its class, origin, slots, real-build counts, a sample text, PoB's parse, modifiers and tags, the variables the engine lacks, and its subjects |
| `gems.tsv` | what each gem needs (G1 to G5, S1 to S3) |
| `config.tsv` | each option the engine does not read, by what PoB's `apply` does (C1 to C3) |
| `other.tsv` | every other reason kind, per probe and in real builds |
| `outputs.tsv` | F14a's output list: PoB's sidebar (player and minion) and Calcs sections in the plan's order (Q3), each output with its kind, the modifiers PoB's row names, its slice field, and whether it is in the slice, to add, or out (PvP). A stat whose PoB modifier feeds an output is a row, not W1 |
| `game-checks.tsv` | F13's check list: each line PoB does not calculate (W6, W7), by stat and the subject to look at in the game, with the lines real builds use first. The follow-up ID is `GC:<stat>` |
| `summary.json` | the counts, and the manifest: bundle hash, game build, PoB pin, tree, and commit |

The stat classes:

| Class | Meaning | Owner |
|---|---|---|
| W1 | PoB parses it, and it reaches no slice field: a `NoEffect` row, checked against PoB | F2 |
| W2 | a mapping row | F4 |
| W3 | a row with a state the engine lacks | F5 |
| W4 | a PoB system | F9 |
| W5 | a gem's own stat | F6 or F7 |
| W6 | PoB does not parse it: a game check, not in 1.0 | F13 |
| W7 | PoB parses part of it: the part goes to its owner, the rest is a game check | F13 |
| W8 | no PoB text found: looked at by hand | F0 |
| W9 | PoB parses it to nothing on purpose: a `NoEffect` row | F2 |

## The allowlist (gate 1)
`allowed.json` holds one entry per probe, subject, and reason. Each entry has its class and its owning plan step.

`coverage.py check` fails in two cases:
- a probe reports a reason that is not on the list;
- `--base` is given (the list on `dev`), and an entry added since that list lacks the maintainer's `approved` tag.

`--freeze` rewrites the list from the run. Do this after a step to shrink it, never to grow it.
