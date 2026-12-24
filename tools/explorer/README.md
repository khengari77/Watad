# Internal meter explorer

Run from the repository root:

```sh
cargo run -p watad-explorer --locked --offline
```

Open **http://127.0.0.1:3030**. Stop with Ctrl-C. Choose another port with
`-- --port 3031`. This is an internal local development server. It binds only
to loopback and answers only requests whose `Host` is a loopback name. It
serves at most 64 connections at once and closes the rest unanswered; with a
descriptor limit below that (`ulimit -n`), new connections wait in the backlog
instead. No Node build, external assets, CDN or account is needed.

The Arabic graph starts with the five circles. Click a circle or meter, then
select a layout/context/terminal class. Choose permitted half paths or display
all of them. Within a path, follow connected arrows and choose one alternative
per foot. Disconnected arrows do not authorize a transition. A compact template
is not a complete selected rhythm until a full connected path is chosen. Do not
combine feet from different paths. Non-Cartesian half pairings remain filtered.

## Where the data comes from

Everything is read from `watad_lugha::catalog` when the server starts: source
recipes, compiled beat words, profile metadata, provenance, context flag names,
the lowered per-half exclusion rules and poem requirements. Restart after
catalog changes.

The browser evaluates no permission. For each half, the snapshot carries the
allowed edges between adjacent feet. Rust computes them as the projection of
the verified `watad_checker::expand::assignments` onto adjacent pairs. The
explorer's tests check that the complete paths through those edges are exactly
the verified assignments. They also check that every exported deletion agrees
with the kernel's own rule flags.

Each group also lists its distinct sadr/ajuz pairs. Rust marks whether the
pairs form a full product, and whether one pair's rows alone satisfy the poem
requirements; the second flag comes from the verified
`watad_checker::obligations::check_requirements`. The page prints both flags
and computes neither. Only the contexts some group uses are exported, and the
page refuses a snapshot that names any other.

Ordinary/tasri/ridf contexts and binding classes remain distinct. Exact
duplicate half templates share display nodes, while every original form index
and permitted half pairing remains in the JSON. Counts in the viewer are
catalog rows, not independently attested historical terminal pairs.

Unused rotations can be shown as structural nodes. They have no invented usage
recipes. Mashṭur/manhuk forms have no fabricated second hemistich. The selected
catalog's historical scope and competing source readings remain those
documented in `spec/profiles/classical-v1.md`.

## Snapshot

`GET /api/catalog` returns the complete snapshot (`schema` 3; every index in it
is zero-based). Each used meter carries its profile's `binding` policy, and the
page states the poem-level rule from it. `GET /health` returns `ok`. To export
without starting the server:

```sh
cargo run -p watad-explorer --locked --offline -- --export-json > target/watad-graph.json
```

The accepted finite language of the catalog is pinned by
`crates/lugha/tests/language_baseline.rs`, which runs with `cargo test`. It is
regression evidence, not a historical completeness claim, and no substitute for
poem constraints or Verus contracts.

The HTTP server is intentionally small and read-only. It is meant for local
development, not production hosting. Neither this viewer nor its JSON adds to
the Verus proof boundary.
