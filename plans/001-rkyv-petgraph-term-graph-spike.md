# Plan 001: Prototype a canonical rkyv term graph

> **Executor instructions**: Follow this plan step by step. Run every
> verification command and confirm the expected result before moving to the
> next step. If anything in the "STOP conditions" section occurs, stop and
> report; do not improvise. When done, update the status row for this plan in
> `plans/README.md`.
>
> **Drift check (run first)**:
>
> ```bash
> git diff --stat 76f7ad8a..HEAD -- \
>   crates/odict/Cargo.toml \
>   crates/odict/src/lib.rs \
>   crates/odict/src/schema/dictionary.rs \
>   crates/odict/src/schema/entry.rs \
>   crates/odict/src/schema/entry_ref.rs \
>   crates/odict/src/schema/form.rs \
>   crates/odict/src/schema/sense.rs \
>   crates/odict/src/core/compile.rs \
>   crates/odict/src/core/lookup.rs \
>   crates/odict/src/core/resolve.rs \
>   crates/odict/src/odict.rs \
>   crates/odict/tests \
>   crates/odict/benches
> ```
>
> If any in-scope or current-state file changed since this plan was written,
> compare the "Current state" excerpts against the live code before proceeding.
> A semantic mismatch is a STOP condition.

## Status

- **Priority**: P1
- **Effort**: L
- **Risk**: MED
- **Depends on**: none
- **Category**: direction
- **Planned at**: commit `76f7ad8a`, 2026-07-29

## Feasibility verdict

The goal is feasible, but not by deriving rkyv directly on a petgraph type.
Petgraph 0.8.3 supports Serde for `Graph`, `StableGraph`, and `GraphMap`; it
does not expose an rkyv feature. Its graph containers also have private
representation fields. The viable design is:

1. Build and manipulate a `petgraph::Graph<NodePayload, Relation, Directed,
u32>`.
2. Keep every distinct lexical term exactly once in an `IndexSet<String>`.
   The term's set index is also its graph `NodeIndex<u32>`.
3. Archive the petgraph field through a custom rkyv `ArchiveWith` adapter into
   a stable ODict-owned adjacency representation.
4. Perform exact lookup as
   `terms.get_index_of(query) -> node[index]`, which remains average O(1).
5. Represent `see`, sense-level `lemma`, and sense-level forms as distinct,
   typed, directed graph edges whose endpoints are compact term IDs rather than
   strings.

This stores each term string once while retaining a real graph model and a
hash-based lookup path. The map is a secondary index over the graph's node
positions, not a duplicate copy of entry payloads or term strings.

`petgraph::Graph` is preferred over `GraphMap`:

- `Graph` accepts arbitrary node payloads and compact `u32` indices.
- `Graph` supports parallel edges, which are required when the same pair of
  terms has multiple relationships or relationships from different senses.
- `GraphMap` requires `Copy + Ord + Hash` node identifiers, duplicates those
  identifiers in several internal locations, and disallows parallel edges.

The spike must prove the custom archive, lookup parity, lossless reconstruction,
and size/performance results before any production migration is proposed.

## Why this matters

ODict currently models relationships as string-valued fields nested inside
entries and senses. Its rkyv interner shares repeated `EntryRef` strings with
one another, but the headword in `Entry.term` is not part of that shared pool.
The structure also makes reverse or multi-hop lexical relationship queries
awkward even though `see`, `lemma`, and forms describe a graph naturally.

A canonical term graph would make those relationships explicit, replace
repeated term references with compact IDs, and preserve fast exact lookup. The
main risks are format compatibility, preserving the authored location and order
of sense-scoped relationships, and adding graph overhead that Brotli may
compress less effectively than repeated strings. Those risks are why this plan
is a measured spike, not a production rewrite.

## Current state

### Repository and verification conventions

- ODict is a Rust workspace. `mise test` runs nextest for `odict`,
  `odict-cli`, and `internal` with all features.
- Rust formatting uses `cargo fmt`; linting uses Clippy.
- Integration tests live in `crates/odict/tests/`.
- Criterion benchmarks live in `crates/odict/benches/`.
- Errors use the crate's central `Error` and `Result` types.
- Follow `AGENTS.md`: do not add comments that merely narrate obvious code.

The focused baseline passed at the planned commit:

```text
cargo test -p odict --test lookup --test form --test dump --test resolve
13 passed; 0 failed

cargo fmt --all -- --check
exit 0
```

### Current archive root and lookup container

`crates/odict/src/schema/dictionary.rs:8-25`:

```rust
pub type EntrySet = IndexSet<Entry>;

serializable! {
  #[derive(Default)]
  #[serde(rename = "dictionary")]
  pub struct Dictionary {
      #[serde(default, rename = "@id")]
      pub id: ID,

      #[serde(rename = "@name")]
      #[rkyv(with = rkyv::with::Map<crate::intern::Intern>)]
      #[serde(skip_serializing_if = "Option::is_none")]
      pub name: Option<String>,

      #[serde(default, rename = "entry")]
      pub entries: EntrySet
  }
}
```

rkyv 0.8.16 archives that `IndexSet` as a Swiss-table-backed
`ArchivedIndexSet`. Its `get`, `get_index_of`, and `get_index` APIs provide
hash lookup and indexed access without deserializing the collection.

`crates/odict/src/core/lookup.rs:429-440`:

```rust
if let Some(entry) = self.entries.get(query) {
    if *follow && entry.etymologies.is_empty() {
        if let Option::Some(also) = &entry.see_also.as_ref() {
            if also.len() > 0 {
                let result = self.find_entry(
                    follow,
                    insensitive,
                    also,
                    directed_from.or(Some(entry)),
                    path,
                );
```

`crates/odict/src/core/resolve.rs:91-103` documents and implements average
O(1) exact lookup:

```rust
pub fn resolve<'a>(&'a self, term: &str) -> Option<&'a $ret> {
    self.entries.get(term)
}
```

### Current relationship and string representation

`crates/odict/src/schema/entry.rs:42-63`:

```rust
serializable! {
  #[derive(Default)]
  #[serde(rename = "entry")]
  pub struct Entry {
    #[serde(rename = "@term")]
    pub term: String,

    #[serde(rename = "@see")]
    #[rkyv(with = MapNiche<AsBox>)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub see_also: Option<EntryRef>,

    #[serde(default, rename = "ety")]
    pub etymologies: Vec<Etymology>,

    #[serde(default, rename = "media")]
    pub media: Vec<MediaURL>,

    #[serde(rename = "@rank")]
    #[rkyv(with = MapNiche<AsBox>)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rank: Option<u32>,
  }
}
```

`Entry.term` is an ordinary archived string. `EntryRef`, by contrast, uses the
custom rkyv interner (`crates/odict/src/schema/entry_ref.rs:5-10`):

```rust
serializable! {
  #[derive(Default)]
  pub struct EntryRef(
      #[rkyv(with = crate::intern::Intern)]
      pub String
  );
}
```

The interner is a real existing optimization, not something the spike should
replace indiscriminately. `crates/odict/src/intern/interner.rs:14-23` stores
value-to-archive-position mappings, and
`crates/odict/src/intern/mod.rs:87-105` describes `Intern` as pooling copies of
the same value.

`crates/odict/src/schema/sense.rs:51-77` keeps lemma and forms inside a sense:

```rust
serializable! {
  #[derive(Default)]
  #[serde(rename = "sense")]
  pub struct Sense {
    #[serde(rename = "@pos", default)]
    pub pos: PartOfSpeech,

    #[serde(rename = "@lemma")]
    #[rkyv(with = MapNiche<AsBox>)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lemma: Option<EntryRef>,

    // definitions, tags, and translations omitted

    #[serde(default, rename = "form")]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub forms: Vec<Form>,
  }
}
```

`crates/odict/src/schema/form.rs:7-23` gives each form a target term plus
relationship metadata:

```rust
serializable! {
  #[serde(rename = "form")]
  pub struct Form {
    #[serde(rename = "@kind")]
    #[rkyv(with = MapNiche<AsBox>)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<FormKind>,

    #[serde(rename = "@term")]
    pub term: EntryRef,

    #[serde(default, rename = "tag")]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
  }
}
```

The documented semantics must remain distinct:

- `see`: an entry-level redirect, followed by lookup only when `follow` is
  enabled and the source entry has no etymologies.
- `lemma`: sense-level metadata pointing from a derived/inflected sense to its
  canonical headword; it does not redirect lookup.
- `form`: sense-level metadata pointing from a lemma/headword to a related
  inflected or derived term, with optional kind and tags.

### Current format compatibility hazard

`crates/odict/src/odict.rs:42-46` always accesses decompressed bytes as
`ArchivedDictionary`:

```rust
pub fn contents(&self) -> crate::Result<&crate::schema::ArchivedDictionary> {
    Ok(rkyv::access::<
        crate::schema::ArchivedDictionary,
        rkyv::rancor::Error,
    >(&self.bytes[..])?)
}
```

`crates/odict/src/core/version.rs:135-137` considers files compatible when the
major version and prerelease marker match:

```rust
pub fn is_compatible(&self, other: &Self) -> bool {
    self.major == other.major && self.prerelease.as_deref() == other.prerelease.as_deref()
}
```

Changing the archived root layout under the current 3.x header would therefore
be unsafe. The spike must not replace the production archive or emit graph
bytes under the v3 format header.

## Target model

Use the following conceptual split. Exact names may change to match Rust
constraints, but changing the ownership or identity rules requires stopping
for review.

```rust
type TermGraph =
    petgraph::Graph<NodePayload, Relation, petgraph::Directed, u32>;

struct ExperimentalCompiledDictionary {
    id: ID,
    name: Option<String>,
    terms: IndexSet<String>,
    #[rkyv(with = PetGraphArchive)]
    graph: TermGraph,
}

struct NodePayload {
    entries: Vec<EntryPayload>,
}

struct EntryPayload {
    rank: Option<u32>,
    etymologies: Vec<EtymologyPayload>,
    media: Vec<MediaURL>,
}

enum Relation {
    Redirect {
        entry_ordinal: u32,
    },
    Lemma {
        entry_ordinal: u32,
        etymology_ordinal: u32,
        sense_ordinal: u32,
    },
    Form {
        entry_ordinal: u32,
        etymology_ordinal: u32,
        sense_ordinal: u32,
        form_ordinal: u32,
        kind: Option<FormKind>,
        tags: Vec<String>,
    },
}
```

The exact payload factoring may use existing ODict types where that does not
retain `EntryRef` term strings. The following invariants are mandatory:

1. `terms` is the only owner of lexical term strings in the experimental
   compiled representation.
2. `terms.get_index_of(term) == graph NodeIndex::new(index)` for every term.
3. `terms.get_index(index)` reverses any graph node ID to its term in O(1).
4. Entry payloads never repeat their owning term.
5. Relationship payloads never store source or target term strings.
6. Referenced terms without their own `<entry>` still receive nodes. Their
   `NodePayload.entries` is empty, and normal lookup must continue to return no
   entry for them.
7. Multiple source `<entry>` records with the same term, if accepted by the
   current parser, share a term node and retain source order in
   `NodePayload.entries`.
8. Parallel relationships are retained, including multiple form or lemma
   relationships between the same term pair.
9. Authored direction is retained:
   - redirect: alias term -> redirect target;
   - lemma: owning entry term -> canonical lemma term;
   - form: owning lemma/headword term -> form term.
10. No inverse edge is synthesized merely because one direction exists in the
    source.

### Stable archived graph representation

Do not make the file layout depend on petgraph private fields. Implement a
custom `PetGraphArchive` adapter using rkyv's `ArchiveWith`, `SerializeWith`,
and, only if needed for test round-trips, `DeserializeWith`.

The archived type should be an ODict-owned portable adjacency layout with
compact explicit IDs. A faithful shape is:

```rust
struct PortableGraph<N, E> {
    nodes: Vec<PortableNode<N>>,
    edges: Vec<PortableEdge<E>>,
}

struct PortableNode<N> {
    weight: N,
    first_outgoing: Option<u32>,
    first_incoming: Option<u32>,
}

struct PortableEdge<E> {
    weight: E,
    source: u32,
    target: u32,
    next_outgoing: Option<u32>,
    next_incoming: Option<u32>,
}
```

This mirrors the useful adjacency properties of `petgraph::Graph` without
making petgraph's internal layout part of the ODict format. Populate it through
public petgraph APIs such as node/edge indices, node/edge weights, endpoints,
and directed edge iteration. Preserve node and edge index order.

The archived graph only needs the operations exercised by this spike:

- O(1) node payload access by `u32` index;
- O(out-degree) outgoing relationship traversal;
- O(in-degree) incoming relationship traversal;
- ordered iteration over node and edge IDs;
- checked conversion between `usize` and `u32`.

Implementing petgraph visit traits directly on the archived graph is optional
for the spike. Do it only if a concrete petgraph algorithm in the test plan
requires it and the implementation remains small. The core objective is to
prove that a petgraph-built model can be archived and queried zero-copy.

## Commands you will need

| Purpose              | Command                                                                    | Expected on success                 |
| -------------------- | -------------------------------------------------------------------------- | ----------------------------------- |
| Focused baseline     | `cargo test -p odict --test lookup --test form --test dump --test resolve` | 13 tests pass                       |
| Experimental tests   | `cargo test -p odict --features experimental-term-graph term_graph`        | all term-graph tests pass           |
| ODict tests          | `cargo nextest run -p odict --all-features`                                | all tests pass                      |
| Core workspace tests | `mise test`                                                                | odict, CLI, and internal tests pass |
| Benchmarks           | `cargo bench -p odict --bench term_graph -- --noplot`                      | current and graph cases complete    |
| Lint                 | `cargo clippy -p odict --all-targets --all-features -- -D warnings`        | exit 0, no warnings                 |
| Format               | `cargo fmt --all -- --check`                                               | exit 0                              |
| Patch hygiene        | `git diff --check`                                                         | exit 0                              |

## Suggested executor toolkit

- Read the official petgraph 0.8.3 `Graph` documentation before coding:
  <https://docs.rs/petgraph/0.8.3/petgraph/graph/struct.Graph.html>.
- Read the petgraph feature list and do not enable `serde-1` unless a test
  explicitly needs it:
  <https://docs.rs/petgraph/0.8.3/petgraph/#crate-features>.
- Read rkyv 0.8's `ArchiveWith` documentation:
  <https://docs.rs/rkyv/0.8.16/rkyv/with/trait.ArchiveWith.html>.
- Reuse the existing serializer adapter pattern in
  `crates/odict/src/intern/`; do not introduce a second serialization
  framework.

## Scope

### In scope

- `crates/odict/Cargo.toml`
  - Add petgraph as an optional dependency.
  - Add an `experimental-term-graph` feature.
  - Register a separate local Criterion benchmark if required.
- `Cargo.lock`
  - Only dependency resolution caused by the petgraph addition.
- `crates/odict/src/lib.rs`
  - Gate and expose the experimental module only under the new feature.
- `crates/odict/src/experimental/mod.rs` (create)
- `crates/odict/src/experimental/term_graph.rs` (create)
  - Experimental model, source conversion, archived representation, adapter,
    lookup, relationship traversal, and reconstruction.
- `crates/odict/tests/term_graph.rs` (create)
- `crates/odict/tests/fixtures/term_graph.xml` (create if a fixture is clearer
  than inline XML)
- `crates/odict/benches/term_graph.rs` (create)
  - Local deterministic benchmarks only; no remote dictionary downloads.
- `plans/001-rkyv-petgraph-term-graph-spike.md`
  - Append the measured results and final verdict.
- `plans/README.md`
  - Update status.

### Read-only reference files

Do not modify these during the spike:

- `crates/odict/src/schema/**`
- `crates/odict/src/core/**`
- `crates/odict/src/odict.rs`
- `crates/odict/src/intern/**`
- Existing integration tests, examples, CLI, Node, Python, docs, generated XSD,
  and release configuration.

### Explicitly out of scope

- Replacing `Dictionary`, `Entry`, `Sense`, `Form`, or `EntryRef`.
- Changing `OpenDictionary::contents()`.
- Writing graph archive bytes with the current ODict v3 header.
- Changing lookup, split, tokenize, search, merge, dump, JSON, XML, HTML,
  Markdown, SQL, CLI, Node, or Python production behavior.
- Adding a user-facing graph API.
- Bumping package or file-format versions.
- Adding automatic reverse/inferred lexical relationships.
- Optimizing repeated non-term strings beyond the existing interner.
- Pushing the branch or opening a pull request.

## Git workflow

- Work in the existing experimental worktree:
  `/Users/tjnickerson/Documents/GitHub/TheOpenDictionary/worktrees/odict/rkyv-term-graph/odict`
- Branch: `codex/rkyv-term-graph`
- Do not switch branches.
- Use the repository's conventional commit style if the operator later asks
  for a commit, for example `feat(odict): prototype archived term graph`.
- Do not commit, push, or open a PR unless the operator explicitly requests it.

## Steps

### Step 1: Add an isolated experimental feature

Add petgraph 0.8.3 as an optional dependency with only the features needed for
`Graph`. Prefer:

```toml
petgraph = { version = "0.8.3", optional = true, default-features = false, features = ["std"] }
```

Add:

```toml
experimental-term-graph = ["dep:petgraph"]
```

Gate `experimental::term_graph` behind that feature. The default build and
public production modules must not depend on petgraph.

**Verify**:

```bash
cargo check -p odict
cargo check -p odict --features experimental-term-graph
```

Expected: both exit 0; `cargo tree -p odict -e features` shows petgraph only
when the experimental feature is selected.

### Step 2: Add characterization fixtures before the graph

Create a fixture that includes all of the following:

- an entry with definitions;
- an entry-level `see` redirect;
- a redirect chain;
- a redirect cycle;
- a dangling redirect target;
- a sense-level `lemma`;
- a sense without a lemma under the same headword;
- multiple forms with different kinds and tags;
- a form target that has no entry;
- both a form and lemma relationship between the same term pair;
- repeated relationships between the same pair from different senses;
- two source `<entry>` records with the same `term` but different payloads.

Before building the experimental representation, characterize the current
parser and current lookup behavior for duplicate terms, dangling targets,
cycles, relationship ordering, and dump round-trips. Do not change current
behavior to make the graph easier.

**Verify**:

```bash
cargo test -p odict --test term_graph characterization -- --nocapture
```

Expected: all characterization assertions pass and the test output records the
observed duplicate-term behavior. If the current parser rejects the proposed
duplicate-term fixture, record that fact and remove only that invalid fixture
case; do not loosen the parser.

### Step 3: Build one canonical term index and petgraph

Implement conversion from an owned `Dictionary` into
`ExperimentalCompiledDictionary`.

Use a two-pass build:

1. Insert entry terms into `terms` in dictionary source order.
2. Visit all `see`, `lemma`, and form references in source order and append
   missing target terms.
3. Add exactly one graph node per `terms` item, in the same order.
4. Assert every returned `NodeIndex` equals the corresponding term index.
5. Populate node entry payloads without owning term strings or `EntryRef`
   relationships.
6. Add typed edges with source locators and relationship order.

Use checked `u32::try_from` conversions. A term or edge count beyond `u32`
capacity must return an ODict error, never truncate or panic.

Do not remove graph nodes after construction; the term-index/node-index
identity depends on compact stable insertion indices.

**Verify**:

```bash
cargo test -p odict --features experimental-term-graph --test term_graph build_invariants
```

Expected:

- one graph node per distinct entry/reference term;
- each term appears once in `terms`;
- node index equals term index for every node;
- dangling reference terms have empty entry payloads;
- parallel relationships remain distinct;
- no relationship payload contains a source or target string.

### Step 4: Add the stable rkyv graph adapter

Implement `PetGraphArchive` as a custom rkyv field adapter. Archive the graph
into ODict-owned portable nodes and edges using public petgraph APIs.

Requirements:

- no Serde bridge;
- no nested opaque byte vector;
- no unsafe access to petgraph private fields;
- no duplicate owned petgraph plus portable graph inside the archive;
- preserve node indices, edge endpoints, edge weights, and directed adjacency;
- validate all indices while building and while rkyv checks the archive;
- allow zero-copy node and edge access from the archived root.

The existing `serialize_interned` serializer may still intern non-term strings
inside node/edge payloads. Term strings in `terms` are already unique and need
not be interned with one another.

**Verify**:

```bash
cargo test -p odict --features experimental-term-graph --test term_graph archive
```

Expected:

- rkyv checked access succeeds;
- archived term lookup works without deserializing the root;
- outgoing and incoming traversal returns the same typed relationships as the
  source petgraph;
- corrupt/out-of-range IDs are rejected by validation tests where practical;
- no test uses Serde to encode or decode the petgraph.

### Step 5: Reproduce current lookup behavior over the archived graph

Implement experimental exact lookup as:

```text
query
  -> archived terms.get_index_of(query)
  -> archived graph node at the same index
  -> first entry payload, if one exists
```

Preserve these behaviors:

- exact case-sensitive lookup by default;
- one lowercase retry when insensitive lookup is enabled;
- redirects followed only when `follow` is true and the source entry has no
  etymologies;
- redirect-loop detection and the current error shape;
- a dangling term node without an entry is not a successful lookup;
- query order and result order match the current implementation.

Use term IDs in the redirect path to avoid allocating a `String` per hop. Only
materialize term strings when constructing a public-facing error or result.

Do not implement split lookup in the experimental API unless exact lookup and
redirect parity cannot otherwise be benchmarked. Split behavior is a
production-migration concern.

**Verify**:

```bash
cargo test -p odict --features experimental-term-graph --test term_graph lookup_parity
```

Expected: table-driven current-versus-experimental results are identical for
exact matches, misses, insensitive retries, direct redirects, chains, cycles,
and dangling targets.

### Step 6: Prove lossless relationship reconstruction

Implement an experimental reconstruction from the graph representation back to
the owned schema `Dictionary`. This is a spike-only proof that moving
relationships to edges does not lose XML/JSON semantics.

Reconstruction must:

- restore entry order;
- restore duplicate-term entry order if current parsing permits it;
- restore `see` on the correct entry ordinal;
- restore `lemma` on the correct entry/etymology/sense;
- restore forms on the correct entry/etymology/sense in original form order;
- restore form kinds and tags;
- retain dangling references exactly as authored;
- avoid inferring missing inverse relationships.

Compare owned `Dictionary` values and XML round-trips, not raw XML whitespace.

**Verify**:

```bash
cargo test -p odict --features experimental-term-graph --test term_graph reconstruction
```

Expected: source -> graph -> rkyv archive -> reconstructed `Dictionary` is
equal to the normalized source `Dictionary`, and its XML reparses to the same
value.

### Step 7: Benchmark size, lookup, traversal, and construction

Add deterministic Criterion cases for both current and experimental
representations. Do not download dictionaries in the benchmark.

Measure at least:

- owned-to-rkyv serialization time;
- uncompressed rkyv root size;
- Brotli-compressed content size using the same compression options;
- exact-hit lookup;
- exact-miss lookup;
- redirect-chain lookup;
- outgoing form traversal;
- incoming lemma/form traversal;
- source-to-compiled-graph construction time.

Use three deterministic datasets:

1. the small comprehensive relationship fixture;
2. a generated relationship-heavy dictionary where each lemma has several
   forms and aliases;
3. a generated definition-heavy dictionary with few relationships, to expose
   graph overhead in the unfavourable case.

Use fixed content and fixed seeds. Do not include random UUID generation inside
timed regions.

Record raw counts alongside bytes:

- entry records;
- distinct terms;
- reference-only terms;
- redirect edges;
- lemma edges;
- form edges.

**Verify**:

```bash
cargo bench -p odict --bench term_graph -- --noplot
```

Expected: all cases complete and print current-versus-graph measurements.

### Step 8: Apply explicit go/no-go gates

Append a `## Spike results` section to this plan with a table for every dataset
and benchmark. Include the environment, Rust version, petgraph version, rkyv
version, and exact command.

Use these gates:

- **Correctness**: all parity, reconstruction, graph invariant, and archive
  validation tests pass. Mandatory.
- **String ownership**: every distinct lexical term is owned exactly once in
  the experimental compiled model. Mandatory.
- **Exact lookup**: experimental median time is no more than 10% slower than
  current archived lookup on both hit and miss cases.
- **Relationship-heavy size**: experimental uncompressed archive is at least
  10% smaller, or the compressed content is at least 5% smaller.
- **Definition-heavy size**: experimental compressed content is no more than
  5% larger.
- **Construction**: graph construction plus serialization is no more than 25%
  slower than current serialization.
- **Traversal**: retrieving forms/lemmas through graph adjacency is O(degree)
  and does not scan all terms or edges.

Verdict rules:

- `GO`: all gates pass.
- `CONDITIONAL GO`: correctness and string ownership pass; exactly one
  performance/size gate misses by five percentage points or less, with a
  specific measured optimization to test next.
- `NO-GO`: correctness or string ownership fails, direct lookup loses its
  average O(1) path, more than one performance/size gate fails, or the archive
  requires a second opaque serialized graph.

Do not soften the gates after seeing results. If the result is `NO-GO`, mark
the plan `REJECTED` with the measured reason and retain the experiment for
review unless the operator asks for cleanup.

**Verify**:

```bash
rg -n "^## Spike results|Verdict: (GO|CONDITIONAL GO|NO-GO)" \
  plans/001-rkyv-petgraph-term-graph-spike.md
```

Expected: both the results section and exactly one verdict are present.

### Step 9: Run the full experimental verification matrix

Run:

```bash
cargo fmt --all -- --check
cargo clippy -p odict --all-targets --all-features -- -D warnings
cargo nextest run -p odict --all-features
mise test
git diff --check
git status --short
```

Expected:

- formatting, Clippy, nextest, workspace tests, and diff checks exit 0;
- modified files are limited to the "In scope" list;
- default builds remain petgraph-free;
- no generated docs or binding snapshots change.

Update the `plans/README.md` status to:

- `DONE` for `GO` or `CONDITIONAL GO`;
- `REJECTED (NO-GO: <measured reason>)` for `NO-GO`;
- `BLOCKED (<specific STOP condition>)` only when a STOP condition prevented a
  verdict.

## Test plan

Create table-driven tests in `crates/odict/tests/term_graph.rs`.

### Construction and identity

- Every entry term becomes one term node.
- Every `see`, `lemma`, and form target becomes a node.
- Repeated references share the same term ID.
- A reference-only term has no entry payload.
- Term index and graph node index are identical.
- Counts beyond `u32` are handled through checked errors where a unit-sized
  synthetic test is practical.

### Relationship semantics

- Redirect edge: alias -> target with entry locator.
- Lemma edge: owning headword -> lemma with sense locator.
- Form edge: owning headword -> form with sense locator, kind, tags, and order.
- Several typed edges can connect the same terms.
- Several same-type edges from different senses remain distinct.
- No inverse edge is synthesized.

### Archive behavior

- Checked rkyv access succeeds for a valid graph.
- Archived term-to-node and node-to-term lookup both work.
- Archived incoming and outgoing adjacency is correct.
- Deserialization/reconstruction preserves the normalized source.
- There is no Serde-encoded graph byte field.

### Lookup parity

- exact hit;
- exact miss;
- case-sensitive distinction;
- lowercase fallback;
- direct redirect without follow;
- direct redirect with follow;
- redirect chain;
- redirect loop;
- dangling redirect target;
- reference-only form term is not a lookup hit.

### Order and round-trip behavior

- entry order;
- duplicate-term payload order if valid;
- etymology and sense locators;
- form order;
- form kind and tags;
- XML value round-trip.

Model the current side of parity assertions after:

- `crates/odict/tests/lookup.rs`;
- `crates/odict/tests/form.rs`;
- `crates/odict/tests/dump.rs`;
- `crates/odict/tests/resolve.rs`.

## Done criteria

All must hold:

- [ ] The experiment is isolated behind `experimental-term-graph`.
- [ ] The default `odict` build does not include petgraph.
- [ ] The unarchived experimental model uses
      `petgraph::Graph<_, _, Directed, u32>`, not `GraphMap`.
- [ ] One `IndexSet<String>` owns each distinct lexical term once.
- [ ] Average O(1) exact term lookup is preserved through
      `get_index_of -> node[index]`.
- [ ] Graph relationship payloads contain IDs and metadata, not endpoint
      strings.
- [ ] Redirect, lemma, and form semantics remain distinct.
- [ ] Parallel and dangling relationships are preserved.
- [ ] The custom rkyv adapter produces an ODict-owned portable graph archive
      without Serde or nested graph bytes.
- [ ] Checked zero-copy access to the archived graph passes.
- [ ] Lookup parity and lossless reconstruction tests pass.
- [ ] Deterministic current-versus-graph benchmarks complete.
- [ ] The results table and `GO`, `CONDITIONAL GO`, or `NO-GO` verdict are
      appended to this plan.
- [ ] `cargo clippy -p odict --all-targets --all-features -- -D warnings`
      exits 0.
- [ ] `cargo nextest run -p odict --all-features` exits 0.
- [ ] `mise test` exits 0.
- [ ] `cargo fmt --all -- --check` exits 0.
- [ ] `git diff --check` exits 0.
- [ ] No out-of-scope file is modified.
- [ ] `plans/README.md` reflects the final status.

## STOP conditions

Stop and report; do not improvise if:

- Current-state code no longer matches the excerpts or the archived dictionary
  root changed after commit `76f7ad8a`.
- The current parser or APIs reveal term identity semantics incompatible with
  one node per distinct term, and `Vec<EntryPayload>` cannot preserve them
  without changing public behavior.
- Lossless reconstruction requires retaining `EntryRef` endpoint strings in
  node or edge payloads.
- The term-index/node-index invariant requires node deletion, compaction, or
  independently assigned graph indices.
- The only workable archive serializes petgraph through Serde, stores graph
  bytes opaquely, or keeps both petgraph and a second full graph in the
  archive.
- The custom archived representation would require reading petgraph private
  fields or relying on their memory layout.
- A relationship cannot be assigned a stable entry/etymology/sense/form
  locator without changing ODXML semantics.
- Production code must change to obtain benchmark or parity results.
- Any graph bytes would be emitted under the current ODict v3 header.
- A verification step fails twice after a reasonable correction.
- The work expands into CLI, Node, Python, docs, schema/XSD, or release changes.

## Production follow-up if the spike passes

Do not perform this work in the spike. A separate improve plan must cover:

1. An explicit ODict v4 file-format decision and v3 read/migration policy.
2. A production compiled root distinct from the serde/ODXML source model.
3. The Rust API transition from `ArchivedDictionary`/`ArchivedEntry` while
   preserving convenient zero-copy lookup results.
4. Lookup, resolve, split, tokenize, search, index, rank, lexicon, dump, merge,
   preview, and format adapters.
5. CLI browser/serve behavior and all Node/Python binding conversions.
6. Public graph traversal APIs, if any; do not expose them merely because the
   storage is graph-shaped.
7. Format documentation, compatibility fixtures, cross-platform archives, and
   release notes.

## Maintenance notes

- Treat the portable archived graph layout as an ODict format concern, not a
  mirror of petgraph internals. Petgraph may be upgraded without silently
  changing file bytes.
- Preserve the single-source term invariant in review. Adding a convenience
  `String` field to node or edge payloads would undo the primary goal.
- The authored relationship direction is meaningful. Reverse traversal should
  use incoming adjacency, not duplicated reverse edges.
- Graph overhead may lose after Brotli compression even when raw string count
  improves. The measured compressed result is more important than a structural
  argument.
- The existing interner still benefits definitions, tags, URLs, and other
  repeated non-term strings. This experiment is complementary to it.
- A format change cannot ship inside ODict 3.x while compatibility is checked
  only by major version.
