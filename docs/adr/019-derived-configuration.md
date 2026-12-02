# ADR-019: Derived Configuration (Character Config Set From the Build)

- Status: Proposed (2026-12-01; revised the same day after the `plan-reviewer` pass). The maintainer asked for it and chose its timing, scope, and export on 2026-12-01. This text waits for acceptance; no code before then.
- Date: 2026-12-01

## Context
In Path of Building, the user sets most of the character's configuration by hand. These are facts the build itself shows:
- **Charges.** "Use Frenzy Charges" with Frenzy Support linked; "Use Endurance Charges" with Juggernaut's node that grants a maximum Endurance Charge and Endurance Charge generation.
- **Flasks.** A Silver Flask equipped and in use, which gives Onslaught.
- **Buffs from skills, and conditions their sources guarantee.**

The engine reads these as PoB does: config inputs (`poe1::config`, `conditions`, `stacks`, `charges`, `buffs`), and the item set's active flasks (`poe1::flasks::active_flasks`).

The maintainer, 2026-12-01: "the information to fill out most if not all character based configurations should be identifiable from gear, gems, passive points, ect. I would like for the application to handle this for the user and only if they want to change the defaults set by their character will they need to update something. Enemy configurations will always be user driven."

The maintainer's answers, 2026-12-01:
- **Timing:** in 1.0, a step of the full-coverage plan (F19).
- **Scope:** applied to every build, imported PoB builds included.
- **Export:** PoB exports write the derived values.

## Decision

### What is derived
Two surfaces, the same rules for both:
- **Config inputs** in PoB's character and minion sections. The enemy's inputs are never derived. Every input is classed by its section in PoB's `ConfigOptions.lua`, and a test fails a rule that targets an enemy input.
- **Flask activation.** An equipped flask counts as in use, the slot's `active` attribute, unless the user set it. PoB then applies the flask's own effects, Onslaught from a Silver Flask included, with its flask effect.

A rule never targets an input whose condition the engine already settles from the build (`UsingFlask` from active flasks, `FullLife` under Chaos Inoculation). A test enforces it.

### How it is derived
- **One pass, before the calculation, over build content only.** The pass reads:
  - the gems and the supports linked to them;
  - the items equipped;
  - the allocated passives and ascendancy;
  - the stat IDs of resolved lines.

  It never reads calculated values. A stat counts only with a non-zero value, and a stat with an unsettled condition of its own does not trigger. The result is deterministic.
- **It follows the active sets.** Derivation follows the active skill, item, and passive sets (the stage picker), and applies to each config set's inputs.
- **Where it lives:** `loom_calc::poe1::derive` (the PoE1 namespace, wasm-compatible, ADR-016). The pipeline (`loom-pipeline`) applies it through a `CalcOptions` field, `derive_config`, which is explicit. `calc-run` and the probes set it off and check that it is off.
- **Rules are data.** Each row has:
  - its target (an input, or flask activation) and value;
  - its trigger: a non-zero stat, a support linked to an active skill, or an item equipped;
  - its class: `guaranteed`, when an unconditional source grants it, or `sustained`, the maintainer's assumption, such as a generator keeping its charges at the maximum or an equipped flask in use;
  - its evidence: the stat's description, or PoB's data;
  - its test.

  Table tests check four things: each target is an input the engine models (deriving an unmodelled one would add `unmodelled-config` reasons); no target is an enemy input; no target is a condition the engine settles; and each trigger stat exists in the bundle.

### Precedence and editing
- **Precedence:** a user `Input` wins, then the derived value, then a PoB placeholder (`ConfigInputKind::Placeholder`). The enemy's placeholders are never touched.
- **The build document keeps user values only.** Derived values are recomputed with every change, so they follow edits to gems, items, and passives.
- **Two operations, never one.** Unticking a derived value writes an explicit user `false`. "Reset to automatic" removes the input. The app, the MCP tools (ADR-017), and the assistant's approved edits all have both.
- **A per-build switch:** "Automatic configuration", on by default (build v1, additive). Off, the build calculates as PoB would.

### Import and export
- **Import.** PoB writes an input only when it differs from PoB's default (`ConfigTab.lua` `Save`), so an absent input may be a user's deliberate default.
  - The import review lists every input and flask that derivation fills on the imported build, as a change from the file.
  - It offers "keep the file's values", which writes PoB's defaults as user values.
  - Inputs PoB saved are always user values.
- **Export.** A PoB export writes the effective values, derived included, so PoB shows the app's numbers. Re-importing such a file makes them user values.
  - Re-import is the one place the import review offers to treat a value equal to the derived one as derived again.
  - A round-trip test pins this.

### Shown, never hidden, and checked
- **Configuration page:** a derived value shows as automatic, with its class and source. When a user value differs from what derivation would set, the page says "your value; automatic would be X". It reads derived values from the same calculation revision as the numbers, so nothing shown is stale. The UI follows mockups the maintainer approves (ADR-008).
- **Calculation result:** a derived input or flask is a source of its own: calc result v1 `derived-config` (additive), carrying the rule ID and the triggering gem, item, or node.
- **App API and MCP:** they return the effective config: value, `user` or `derived`, rule, and trigger (additive). The assistant (ADR-017 Amendment 2) then does not ask the user to tick a box that is already on.
- **Parity:**
  - **Mechanics:** checked with derivation off; PoB has none (ADR-006).
  - **Rules:** an oracle mode calculates with derivation on, exports the effective config, runs PoB on that file, and compares. Each rule has a fixture through that path. No register entry is needed, because PoB gets the same inputs.
  - **The full-coverage gate:** adds a corpus run with derivation on, showing 0 new reasons.

## Consequences
- The app API, the MCP contract, and calc result v1 gain the effective config and its sources (additive). Build v1 gains the per-build switch (additive).
- A build's numbers depend on derivation, and the UI shows where. Builds saved by 0.9 calculate differently in 1.0 unless the switch is off, so the release notes say so.
- The rule table grows with full coverage's config work (F3, F10), checked like the mapping tables.
- Rejected: storing derived values in the build (`ConfigInputKind::Derived`). It would make older versions and MCP see them for free, but it churns undo and recovery with every edit.
- Not decided here: derivation for PoE2.
