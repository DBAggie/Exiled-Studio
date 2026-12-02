# ADR-019: Derived Configuration (Character Config Set From the Build)

- Status: Proposed (2026-12-01). The maintainer asked for it and chose its timing, scope, and export on 2026-12-01; this text waits for acceptance. No code before then.
- Date: 2026-12-01

## Context
In Path of Building, the user sets most of the character's configuration by hand. These are facts the build itself already shows:
- **Charges.** "Use Frenzy Charges" with a Frenzy Charge generator linked: Frenzy Support, or Juggernaut's node that grants a maximum Endurance Charge and Endurance Charge generation.
- **Buffs from flasks.** Onslaught while a Silver Flask is equipped.
- **Buffs from skills, and conditions their sources guarantee.**

The engine reads these as config inputs, exactly as PoB does (`poe1::config`, `conditions`, `stacks`, `charges`, `buffs`), so a build whose box is unticked calculates without the effect.

The maintainer, 2026-12-01: "the information to fill out most if not all character based configurations should be identifiable from gear, gems, passive points, ect. I would like for the application to handle this for the user and only if they want to change the defaults set by their character will they need to update something. Enemy configurations will always be user driven."

The maintainer's answers, 2026-12-01:
- **Timing:** in 1.0, a step of the full-coverage plan.
- **Scope:** applied to every build, imported PoB builds included, where the input is unset.
- **Export:** PoB exports write the derived values.

## Decision
- **A derivation layer, not a calculation change.** A core module (wasm-compatible, ADR-016) reads the build and the game data and proposes a value for character config inputs, each with its source:
  - the gems and the supports linked to them;
  - the items and flasks equipped;
  - the allocated passives and ascendancy;
  - the resolved stats.

  For example, "Use Frenzy Charges: on, from Frenzy Support in group 2". The calculation reads the effective config. Its mechanics are unchanged.
- **The user's value wins.** The effective config holds the user's value where the user set one, and the derived value otherwise.
  - The build document keeps only user-set values. Derived values are recomputed with every change, so they follow edits to gems, items, and passives.
  - The user can override any derived value, including turning it off.
- **Never derived:** the enemy's configuration, and inputs with no source in the build (the user's choice of situation, such as "on full life"). Both stay user-set.
- **Rules are data, each with its source and test.**
  - Each rule is a row: config input, the value it sets, and its trigger. A trigger is a stat being present (from items, passives, or gems), a support linked to an active skill, or an item or flask equipped.
  - A rule follows the game, and PoB where PoB models the input. Each rule cites its evidence: the stat's description, or PoB's data.
  - The assumption is the sustained case the maintainer described: a generator present means its charges are kept at the maximum; a flask equipped means it is in use.
- **Parity stays a like-for-like comparison.** PoB has no derivation, so the oracle harness (`calc-run`, `calc-parity`) and the probes calculate with derivation off. Every mechanic is still checked against PoB with identical inputs (ADR-006). Derivation has its own tests: each rule, its precedence, and its sources.
- **Import and export.**
  - **Import:** an imported PoB build keeps every input PoB saved, as user-set values. Inputs PoB left unset take derived values, so the app's numbers can differ from PoB's for the same file. Each derived value is shown with its source.
  - **Export:** a PoB export writes the effective values, derived included, so PoB shows the app's numbers.
- **Shown, never hidden.**
  - **On the Configuration page:** a derived value is marked as automatic, with its source.
  - **In the calculation result:** a derived input is a source of its own (calc result v1, additive), so breakdowns say where a value came from.
  - **The UI:** it follows mockups the maintainer approves (ADR-008).

## Consequences
- The app API and calc result v1 gain the derived inputs and their sources (additive). The build document does not change: it still holds only user-set values.
- A build's numbers depend on derivation. The UI shows when they do, and export carries them to PoB.
- The rule table grows with full coverage's config work (F3, F10) and is checked like the mapping tables, each row against its evidence.
- Not decided here: derivation for PoE2, and any input not derivable from the build.
