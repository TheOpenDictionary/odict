---
status: proposed
---

# Editions: one versioning stack for conformance

## Decision

odict pins the entire standards stack a dictionary was canonicalized against — UD, Unicode, CLDR,
IANA, TEI Lex-0, LexInfo — behind a single declared **edition**. An edition is an **opaque ISO 8601
year-month** (`YYYY-MM`): *opaque* because nothing is computed from it — it is only compared and
sorted — and a *date* because that is naturally chronological, never runs out of room, and is
human-legible (the date-based shape Rust editions, `YYYY`, and the IANA registry's `File-Date`,
`YYYY-MM-DD`, both use — month granularity sits between them, and editions are never cut twice in a
month). It is decoupled from both the odict **toolchain** release (`CARGO_PKG_VERSION`) and the rkyv
binary-compatibility stamp, and selects which generation of odict's own canonicalization rules a
source document is interpreted under. The month resolves, via an odict-shipped **edition→stack
manifest**, to a fixed bundle of standard versions and odict's own rule snapshot — it encodes nothing
but *when the edition was cut*. The author writes one month, not a per-standard table; the per-axis
ADRs (0001–0007) defer their version pinning here — each standard's version is a contract the edition
carries.

```xml
<!-- rejected: a freeform, hand-authored per-standard table — unvalidatable -->
<conformance ud="2.14" unicode="15.1" cldr="45" iana="2024-06-04" tei-lex0="0.9.x" lexinfo="3.0"/>

<!-- chosen: one declared edition (an opaque ISO 8601 year-month); the stack is a published function of it -->
<dictionary edition="2026-06" …>
```

The motivation is twofold. First, the freeform block let an author write a **nonsensical or
unsupported stack** (`unicode="99"`, a UD version odict never canonicalized against) — a value the
compiler cannot meaningfully validate. An edition is a closed, validatable set (odict knows its own
editions), and in the common case the author does not write the standards at all. Second — and the
deeper reason — the standards stack is **not the author's to assert**: canonicalization (UPOS
folding, bcp47 canonicalization, value→URI resolution) is odict's act, performed at compile against
versions baked into the release doing the compiling. The author expresses *intent*; the compiler
produces the *canonical fact*. The edition names the contract that act conforms to.

This imposes a **sole-canonicalizer contract on all producers**: a document declaring an edition
*means* "my canonical output matches what that edition's rules produce." Divergence is not something the
format lets you record — it is simply non-conformance. That is what makes a single pin sound.

## Two orthogonal axes

A version can do two unrelated jobs; we split them and never conflate them again:

| Axis | Question it answers | Mechanism | Bumped by |
|---|---|---|---|
| **Edition** | *Which rules interpret this source?* | declared `edition`, this ADR | a breaking **reinterpretation** of existing source |
| **Binary-compat** | *Can a reader read these bytes?* | rkyv stamp + `is_compatible` (exists) | a breaking **layout** change |

The edition is **advisory provenance, never a read-gate** (ADR-0002 was right about this): because
data is stored canonical, a reader never needs the edition to read — it records *which rules produced
the canonical form*. Refusal of unreadable archives is the binary axis's job, and stays there.

## What an edition pins — and what it deliberately does not

An edition pins **only odict-owned behaviour that, if changed, would reinterpret existing source**:

- implicit defaults (omitted-`@kind` ⇒ `relatedTerm`; the `@valueDatcat` resolution cascade);
- legacy-token aliasing (ADR-0001/0002);
- removed or renamed constructs.

It is **additive-agnostic**. A new `kind` value, a new usage sub-axis, a new relation element are
*available in every edition* — they do not bump it:

- a new **value** (open string/URI in the well-known registry) is free on both axes;
- a new **element/field** changes the rkyv layout, so it rides the **binary** axis, never the edition.

This is the payoff of splitting the axes: adding `<descendant>` (ADR-0005) bumps the binary version;
it has nothing to do with editions. New capability is available everywhere; only *reinterpretation of
existing source* is gated. This is the Rust-edition rule, for the Rust reasons — bumping per addition
would proliferate editions and force an author who merely wants a new relation type to re-opt into an
edition's *unrelated* behaviour changes.

## Three roles

1. **Provenance** — advisory, recorded; the only edition stamped into the archive (the date).
2. **Compiler input** — the declared edition selects which rule generation interprets the source, so
   a *current* toolchain compiles an *old* document faithfully when behaviour has since diverged.
3. **Authoring lint** — a soft warning when a source relies on a default a *later* edition changed,
   so a future `odict upgrade-edition` will not silently reinterpret it.

## Bump policy

An edition bumps **only** on:

- an odict-owned **breaking reinterpretation** (a changed default or canonicalization of an existing
  construct) or a **removal** — including the final removal of a renamed construct's old name (see
  *Renames & removals* below), **or**
- a **breaking external-vocabulary change** — a subtag/locale/feature *removed or renamed* upstream,
  which reinterprets a value a source could legitimately have used.

It does **not** bump on additive features (binary axis) or on subtle, non-breaking external drift
(NFC/case-fold stability), which would change behaviour uniformly across all editions anyway.

## Renames & removals: the deprecation lifecycle

Renaming or removing a construct (e.g. `see_also` → `alias`) is a public-schema change, handled as a
three-step lifecycle rather than an atomic break — the same machinery as ADR-0001's legacy-token
aliases:

1. **Introduce + deprecate — additive, no edition bump.** The new name (`alias`) is added as the
   canonical spelling; the old name (`see_also`) becomes a **deprecated input alias** (a serde alias,
   no rkyv layout change — archives untouched). Both are accepted as input in *every* edition; the
   lint warns on the old name.
2. **Window.** Several releases where both inputs are accepted and the lint nudges migration.
3. **Remove — the edition bump.** A later edition drops the old name as valid input: a source
   declaring *that edition or later* that still uses it is a hard error, while a source declaring an
   *earlier* edition keeps compiling (the compiler retains each edition's alias rules — editions never
   break old documents). Removal restricts only new sources.

Two invariants keep this consistent with the rest of the model:

- **Canonical output always uses the current name**, regardless of the source's declared edition — the
  edition governs which names are *accepted as input*, not what is *emitted* (the same stance as
  external normalization tracking current libs). Recompiling an old-edition `see_also` source emits
  `alias`.
- **The binary axis is untouched by a pure rename** (rkyv stores layout, not field names); a rename
  rides the binary/major bump only if it is bundled with an actual struct change.

Autocomplete tracks this for free, since the schema is generated from the current model: during the
window it suggests the new name and accepts the old as deprecated; after removal, only the new.

## External standards: delta detection, not reproduction

The toolchain does **not** bundle historical ICU/CLDR/UD datasets — too costly for fast-moving
libraries, and rejected. External normalization always runs against the toolchain's *current*
libraries. The manifest's external versions are therefore used for **delta detection, not
reproduction**: the compiler diffs the *declared* edition's nominal stack against its current libs
and **guards the breaking deltas** rather than silently emitting an invalid value. The guard:

1. **defer to the standard's own canonicalization first** — BCP47/IANA mark deprecated tags with a
   `Preferred-Value`, which odict's existing bcp47 canonicalization already applies; most renames
   resolve for free, with no odict-owned migration table (which would re-create the global-table
   anti-pattern ADR-0002 rejected);
2. **hard-error on a genuine removal with no replacement**, keyed by the edition delta and explained
   ("`sem` was valid in the declared edition's ICU X, removed in current ICU Y, no preferred value — fix the
   source"). Never silently pass.

Consequently the **archive stores no external versions** — there is no decompile path, the binary is
transport, and its canonical data is self-contained; it carries only the resolved edition date. The
edition→stack manifest is the single home for the external versions, keyed by edition.

## Omitted edition ⇒ earliest

A source that declares no edition is interpreted under the **earliest edition (the oldest date),
never the latest** — absence of a declaration means "old," matching Rust's edition-2015 default and
serving the faithful-old-document goal directly (a silent document predates our divergences). The
compiler stamps the *resolved* edition date into the archive, so provenance is always concrete.
Creation tooling (`odict new` or equivalent) writes the *current* edition into fresh documents, so new
authoring opts into latest by default and the earliest-edition default never bites a new author.

## Schema & autocomplete

The autocomplete schema (XSD, and JSON Schema for the JSON serialization) is **generated from the
toolchain's current model/registry**, the single source of truth — **not versioned per edition**.
odict already generates its XSD this way: `crates/docgen` reflects the Rust schema types into
`docs/public/odict.xsd` (#1421). Editions extend that generator rather than replacing it: it emits
`edition` as an enumeration of the manifest's known editions, and each axis's `kind` as the union
below.
Because vocabulary is additive-agnostic, the current schema is valid across editions; `kind` becomes
`union(enumeration-of-known-values, string)` so autocomplete suggests the known set while preserving
the `Other` open tail. The `edition` lives in the schema as a *validated enum attribute*, not as the
schema version. Edition-specific concerns (a removed construct, a changed default) are semantic, not
structural — unexpressible in XSD — and are enforced by the compiler and the lint, not the schema.

## The stack, by axis

This ADR is foundational; the per-axis ADRs ride it ("rides the major bump") and defer their version
pinning here. Each axis contributes the standard version(s) it canonicalizes against, and the edition
carries them as one bundle:

- **UD / Unicode / CLDR / IANA** — the morphology and bcp47 layers (ADR-0002, ADR-0001).
- **TEI Lex-0 / LexInfo** — the usage and sense-relation layers (ADR-0003, ADR-0004).
- **lemonety** — the etymology layer (ADR-0005).
- **OntoLex-FrAC / TEI `att.datable.w3c` / ICU calendars** — the attestation layer (ADR-0006).
- **lemon synsem / LexInfo / VerbNet** — the valency layer (ADR-0007).
- **odict-owned datcat URIs** — pinned by the edition itself; no external version.

## Considered options

- **Freeform per-standard pins** — rejected: hand-authored, unvalidatable, admits
  nonsensical/unsupported stacks; mislocates a compiler-determined fact as authored input.
- **Strict reproduction (edition pins exact external versions, toolchain bundles old ICU/CLDR/UD)** —
  rejected: a brutal, permanent maintenance burden for near-frozen normalization behaviour.
- **Bump the edition on every change, additions included** — rejected: proliferates editions and
  forces feature adopters to migrate editions, dragging in unrelated behaviour changes.
- **Tie the edition to the toolchain semver (`CARGO_PKG_VERSION`)** — rejected: a patch release would
  churn the edition; a non-odict producer should target "edition N," not an odict release.
- **Versioned schemas (one XSD per edition)** — rejected: near-identical duplicates (additions are
  universal), and the things an edition actually gates are not XSD-expressible anyway.
- **A monotonic integer edition id** (`1`, `2`, …) — rejected in favour of an opaque ISO 8601
  year-month: unbounded (no "what does edition 7 mean", no overflow), sorts chronologically for free,
  and human-legible — the date-based shape both Rust editions and the IANA registry chose.
- **Granularity `YYYY-MM-DD` or bare `YYYY`** — rejected in favour of **`YYYY-MM`**: day precision is
  noise (editions are never cut twice in a month), and bare year could collide if two ever landed in
  one year. Whichever is chosen, it is a single *fixed* form — never optional components — so an
  edition has one canonical spelling and equality/ordering stay unambiguous.

## Consequences

- **"Reproducible re-canonicalization" (ADR-0002) is scoped down**, honestly: reproducible for
  odict-owned rules (edition-pinned); *nominal* for external standards (current-libs normalization +
  delta-guarded). Byte-identical cross-version re-canonicalization is explicitly not guaranteed.
- **The edition→stack manifest is a maintained artifact** odict must ship and keep authoritative; it
  is the single source for resolving an edition to its standard versions.
- **Editing an old-edition document** gets best-effort autocomplete from the current schema (it will
  not offer a construct removed after that edition, and flags it); the compiler remains the source of
  truth. An on-demand `odict schema --edition N` is a possible future affordance, not built now.
- **The `edition` wire-attribute name is not yet final** (`edition` vs `odict_version`); the concept
  is settled, the spelling is a follow-up.
