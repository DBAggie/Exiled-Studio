# Vendored community dat schema

`schema.min.json` is the community schema for the game's `.datc64` tables, from
[`poe-tool-dev/dat-schema`](https://github.com/poe-tool-dev/dat-schema). It is MIT
licensed; the license is in `LICENSE-dat-schema.txt` and applies to that file only.
Vendoring it was approved by the maintainer on 2026-11-08 (Spike A, PR A3). It was updated on 2026-11-28 for PoE1 3.30.0.1 (Steam build 26856720), the 1.0 data run (`dev/active/data-run-3-30/`). The schema of 2026-11-05 read 10 of that build's tables with the wrong row size and failed on 5 more.

| Field | Value |
| --- | --- |
| Source | release `latest`, asset `schema.min.json` |
| Source commit | `3feb69da17a8a3222e35edef46080d61243f05ee` (2026-11-25, "Added DisplayGrantedEffects to Mods") |
| Built by | upstream workflow run `Publish` 45694284377 on that commit |
| Schema `version` / `createdAt` | 7 / 1795638139 (2026-11-25 20:22:19 UTC) |
| Size | 2,553,769 bytes |
| SHA-256 | `1f8972786360a86ae6db4f27ff39a028e2d56480ae0e67e1e8e993d56a9c1600` |

The copy before it, used for every bundle from Steam build 26530219: commit `717d788d6ec081821c33473b2a0ec35629144826` (2026-11-05), run 42056729237, 2,494,228 bytes, SHA-256 `e8e7e4c858924655bcfd56c23b275101f0321f435f90b19f8267bf43344ea16a`.

Upstream has no version tags: `latest` is a rolling release whose assets are
rebuilt on every commit. The source commit and the hash above pin the copy.

`loom-extractor` embeds the file at compile time (`src/schema.rs`, `VENDORED`), and
a unit test checks the SHA-256 above, so a changed file fails CI until this table
and the constant are updated together.

## Updating
1. Download `schema.min.json` from the `latest` release and note the commit of the
   `Publish` run that uploaded it.
2. Replace the file, update this table and `VENDORED_SHA256` in `src/schema.rs`.
3. Run the install check (`tests/install_dat.rs`) on both games and record the
   row-size results in `docs/spikes/spike-a-extraction.md`.
