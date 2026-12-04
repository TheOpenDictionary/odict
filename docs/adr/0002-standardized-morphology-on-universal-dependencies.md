---
status: proposed
---

# Standardized morphology on Universal Dependencies

## Decision

Replace odict's two ad-hoc grammatical mechanisms — the unstructured `<tag>` children on
`Sense`/`Form` and the 117-variant `PartOfSpeech` enum — with the **Universal Dependencies (UD)
morphology layer**, decomposed exactly as UD/CoNLL-U decomposes it, and grouped into a new
`<morphology>` container on `Sense` and `Form`:

```xml
<sense>
  <morphology pos="verb">
    <xpos scheme="https://www.edrdg.org/jmdict">v5b</xpos>   <!-- language-specific POS + its tagset -->
    <gender>Masc</gender>
    <number>Sing</number>
    <number layer="psor">Sing</number>   <!-- layered feature: Number[psor]=Sing -->
    <case>Acc</case>
    <case>Dat</case>                      <!-- multi-value: Case = {Acc, Dat} -->
    <feat k="Erg">Yes</feat>              <!-- language-specific feature (open tail) -->
  </morphology>
  <definition value="…"/>
  <tag>archaic</tag>
</sense>
```

The container holds the three CoNLL-U morphosyntactic slots (columns 4–6) and nothing else — the
`pos` attribute and the `<xpos>`/feature children mapping to UPOS, XPOS, and FEATS respectively:

- **`pos` — UPOS.** UD's **bounded 17-tag** universal part-of-speech set, frozen and never extended
  per-language. This is the anti-scaling move: adding a language never grows the core vocabulary,
  which is what the 117-variant enum could not promise (Japanese alone inflated it by ~70 variants).
  UD's `X` covers "other"; no escape hatch lives at this layer.
- **`xpos` — language-specific POS.** A child element, `<xpos scheme="<uri>">value</xpos>` — *not*
  an attribute. The legacy fine-grained detail (`v5b`, `adj-na`, JMdict/UniDic tags) lands here
  verbatim and lossless. UD defines this *slot* (col 5) but not its *values*; the **`scheme`** URI
  names *which tagset defines the value*, turning xpos from a preserve-only slot (a client can merely
  echo `v5b`) into one a knowledgeable client can *interpret*. It's a child, not an attribute, because
  a source-aggregating dictionary carries xpos from several tagsets — even on one sense (JMdict's
  `v5b` and UniDic's tag side by side). `scheme` is an **open URI namespace** (the xmlns model): odict
  maintains no global tagset table — authorities own their scheme URIs, and odict gates only its own
  resolvable, versionable `https://odict.org/schemes/…` namespace (e.g. the migrated legacy enum at
  `…/legacy/v2`). `scheme` is optional (absent = unknown tagset; value still preserved). `pos` stays an attribute because UPOS is
  self-interpreting at the pinned UD version, whereas xpos is scheme-relative — the shape reflects the
  semantics.
- **features — structured `Feature=Value` morphology.** A bounded universal core (Gender, Number,
  Case, Definite, Tense, Aspect, Mood, VerbForm, Voice, PronType, …) plus a documented
  language-specific tail. odict adopts UD's inventory rather than inventing its own.

We chose this over keeping the flat enum + a UPOS mapping (which doesn't cap the variant growth) and
over flattening to UPOS-and-dropping-detail (lossy). UD's coarse-UPOS + open-XPOS + features split is
the only option that both **caps the core at 17** and **keeps every existing distinction** — the
detail simply relocates from enum variants into `xpos` and features.

## Feature representation: one model, structured surface, standard at the boundary

In memory, features are **one open collection** — `Vec<Feat>` where a `Feat` is
`(name, optional layer, sorted value-set)`. This never grows a closed set, so it cannot re-create the
enum-explosion problem. The serialization is structured XML, not a packed string:

- **Universal features serialize as named-element aliases** (`<gender>`, `<number>`, …) — XSD-
  enumerable, so a future schema gives rich per-feature autocomplete. **The language-specific tail
  uses generic `<feat k="…">`.** Both parse to the same `Feat`; the named elements are *sugar over
  the one open model*, not a second data model — so an unknown feature is always expressible, and a
  feature UD later promotes to universal merely *gains* an alias without breaking existing data.
- **Multi-value is repeated elements** (`<case>Acc</case><case>Dat</case>`), not a comma list;
  **layered features are a `layer` attribute**. The UD comma form (`Case=Acc,Dat`) exists *only* at
  the CoNLL-U boundary — `to_conllu_feats()` joins on export, the importer splits — never at rest.

This is the inverse choice from ADR-0001 for a deliberate reason. bcp47 stored the standard's *own
string* because a BCP 47 tag is a single, universally-recognized value. UD FEATS is (a) a *set* of
key→value pairs — structured data, which XML represents natively — and (b) *not* a widely-recognized
notation, so packing it into a string would carry the bespoke-feel without the familiarity payoff.
Structured elements use the medium correctly and stay XSD-friendly; interop is preserved by an
explicit `to_conllu_feats()` export rather than by storing UD's serialization verbatim.

## The `xpos`/feature boundary: rich derivational morphology (Arabic)

A language with heavy root-and-pattern morphology (Semitic *awzān* — the verb "measures" I–X and the
derived nominal patterns) tests where a language-specific class belongs. The rule is the **same
bounded-core + tail discipline as features, applied to POS class**: *adopt a UD feature wherever one
exists; fall to `xpos` only for the genuine residue.* `xpos` is **not** the reflexive home for
everything language-specific — and UD reaches further into derivation than it first appears:

| Arabic derivational class | encoding |
|---|---|
| verbal noun / masdar (بَيْتُوتة) | feature `VerbForm=Vnoun` (UD defines `Vnoun` *as* "masdar") |
| active / passive participle (ism fāʕil / mafʕūl) | feature `VerbForm=Part` + `Voice=Act`/`Pass` |
| elative (ism tafḍīl, أكبر) | feature `Degree=Cmp` / `Sup` |
| verb measure I–X | **`xpos`** — no UD feature exists |
| noun of place / time / instrument / instance (ism makān/zamān/ālah/marrah) | **`xpos`** — no UD feature exists |

So the measures and the place/instrument nominals are `xpos` (with odict-owned schemes), while masdar,
participles, and elatives are ordinary UD **features** — never `xpos`. A self-contained illustration
(one entry per word; no cross-references):

```xml
<entry term="بات">                                  <!-- verb: measure is xpos (no UD feature for it) -->
  <sense>
    <morphology pos="verb">
      <xpos scheme="https://odict.org/schemes/morphology/ar/verb-form/v1">I</xpos>   <!-- wazn / Form I -->
    </morphology>
    <definition value="to pass the night; to arrive"/>
  </sense>
</entry>

<entry term="بيتوتة">                               <!-- masdar: a UD feature, NOT xpos -->
  <sense>
    <morphology pos="noun">
      <verbform>Vnoun</verbform>
    </morphology>
    <definition value="(the act of) spending the night"/>
  </sense>
</entry>

<entry term="مبات">                                  <!-- noun of place: xpos (no UD feature) -->
  <sense>
    <morphology pos="noun">
      <xpos scheme="https://odict.org/schemes/morphology/ar/noun-pattern/v1">ism-makan</xpos>
    </morphology>
    <definition value="a place to spend the night; lodging"/>
  </sense>
</entry>
```

The `xpos` value is the conventional class label (the scholarly/Wiktionary Roman numeral for measures,
the named pattern category for nominals); the literal template (`faʕala`, `mafʕal`) may ride a second
`<xpos>` since the slot is repeatable. The odict-owned schemes (`…/morphology/ar/verb-form/v1`, `…/morphology/ar/noun-pattern/v1`)
are the same standards-gap fallback the `scheme` namespace is built for — `xpos` is the POS-class
analogue of the feature open tail, and the discipline (UD core first, documented tail second) is
identical on both.

## Profile (what stops it from fragmenting)

Mirrors ADR-0001's profile, applied to features:

- **Well-formedness gates; the registry is advisory.** A feature must be *shape*-valid (UD's
  `[A-Z][A-Za-z0-9]*(\[subtype\])?` name, `[A-Z0-9][A-Za-z0-9]*` value). But an unrecognized or
  language-specific feature is **accepted, not rejected** — UD itself permits documented
  language-specific features, and rejecting them would rebuild the closed-vocabulary limitation
  #1303 removed. **Must-not-drop** carries over: an unknown feature is surfaced, never discarded.
- **Canonical at rest.** Universal features always emit as their named element (with `layer=` if
  present); generic `<feat>` is reserved for the non-universal tail; values are sorted, UD-cased.
  A universal feature written generically is normalized to its named element **with a warning**.
  Result: byte-stable storage, no client implements canonicalization.
- **Forgiving input.** Authoring accepts case-insensitive, order-independent, full-word aliases
  (`feminine` → `Gender=Fem`) normalized on compile — the same mechanism as the migration table
  (below) and ADR-0001's legacy-token aliasing.
- **`xpos` schemes: well-formed URI gates; the well-known list is normative but not exhaustive.** Any
  well-formed `scheme` URI is accepted (must-not-drop); for common tagsets odict publishes a
  **normative, non-exhaustive** "well-known schemes" list — the canonical URI for a *listed* scheme is
  fixed and a conformant client should recognize it, but the list never closes the namespace (unlisted
  tagsets use any URI). **Versioning rides in the URI itself** (`…/jmdict/v3`), so a tagset revision is
  simply a distinct scheme — no separate version machinery (and another reason URIs beat a key table,
  which can't version a bare `jmdict`). odict's own schemes live under resolvable, versionable
  `https://odict.org/schemes/…` URLs — *not* a custom `odict:` URI scheme, which would neither version
  nor resolve cleanly and would itself need IANA URI-scheme registration. Residual: cross-dictionary
  matching is best-effort for tagsets not on the well-known list — the cost of owning no global table.

## Version pinning

UD evolves, so a dictionary records the UD version it was canonicalized against. That version is one
of the standard-version contracts carried by the document's **edition** (ADR-0000) —
provenance/advisory (a reader never needs it; data is stored canonical), the concrete "link to UD": a
version-pinned normative reference, the exact analogue of bcp47's reliance on the IANA registry. The
edition likewise carries the Unicode/CLDR/IANA versions ADR-0001's bcp47 canonicalization depends on.

## `FormKind` and `<tag>`: scoped, not deleted

- **`FormKind` shrinks to relationship-type.** `Plural`/`Singular` → `Number`,
  `Comparative`/`Superlative` → `Degree` move into features. `FormKind` keeps only `Conjugation`,
  `Inflection`, `Other` — *how* a form relates to the headword, which features don't express and UD
  has no concept for.
- **`<tag>` survives, re-scoped to non-morphology.** It now means register/domain/usage/stylistic
  labels (`slang`, `archaic`, `medicine`) — what UD's morphology-only model excludes. Morphological
  tags migrate out to features; `<tag>` is also the migration safety net (below).

## Considered options

- **Keep the 117-variant enum + add a UPOS mapping** — rejected: doesn't cap variant growth, which is
  the core problem; languages would keep minting variants.
- **Flatten POS to UPOS (17) and drop the detail** — rejected: lossy; `v5b`'s distinctions vanish.
- **FEATS as a packed string** (`feats="Gender=Masc|Number=Sing"`) — rejected: stringly-typed KV in a
  structured medium; UD FEATS isn't a recognized notation, so it reads as odict-bespoke without the
  recognizability that justified bcp47's string. Interop is a wash via `to_conllu_feats()` anyway.
- **Discrete prefixed attributes** (`ud:gender="masc"`) — rejected: `[`/`]`/`,`/`:` are illegal in XML
  names so layered features can't be expressed, and dynamic prefixed attributes need a hand-written
  deserializer.
- **A named element *per feature* as a data model** (closed `<gender>`/`<number>` struct) — rejected:
  re-creates both the closed-vocabulary (#1303) and per-feature-growth problems. Kept *only* as
  enumerable sugar over the one open `Vec<Feat>`.
- **Comma multi-values** (`<case>Acc,Dat</case>`) — rejected: the same stringly-typed packing, and it
  defeats per-value XSD enumeration. Repeated elements instead; comma confined to CoNLL-U export.
- **A `<ud>` container** — rejected: overclaims, since it would wrap the non-UD `xpos` value. Named
  `<morphology>` for what it is (UD's morphology layer, excluding the syntax layer odict omits).
- **`xpos` as a bare attribute** (`xpos="v5b"`) — rejected: a value with no scheme is uninterpretable
  (a client can only echo it), it's single-valued (a source-aggregating dictionary needs several), and
  an attribute can't name its tagset. Promoted to a `<xpos scheme=…>` child.
- **An odict-controlled scheme key table** (`scheme="jmdict"`, like ADR-0001's `wd`/`gl`) — rejected:
  tagsets are per-language and effectively unbounded, so a global odict table doesn't scale. ADR-0001
  used short keys only because BCP-47's 8-char subtag limit forbade a URL; xpos has no such constraint,
  so `scheme` is an **open URI namespace** instead — well-formed URI gates, a *normative but
  non-exhaustive* "well-known schemes" list fixes canonical URIs for common tagsets, and odict gates
  only its own namespace. A key table also can't version a bare `jmdict`, whereas a URI versions in
  its path (`…/jmdict/v3`). (Consistency with ADR-0001 where the constraints match; principled
  divergence where they don't.)
- **Nesting features under `<pos>`** — rejected: features co-describe the token (siblings of POS, per
  CoNLL-U columns), forms carry features without a POS, and `pos` is a `Sense` hash key.
- **Folding usage labels into `<morphology>`** — rejected: register/domain is a different axis (TEI
  separates `<gramGrp>` from `<usg>`); it stays in `<tag>` pending its own container.

## Consequences

- **Hard, recompile-only migration / major version bump.** `Sense`/`Form` gain `<morphology>`, `pos`
  moves into it, `FormKind` loses variants, `tags` change meaning — all rkyv-layout-affecting. The
  `is_compatible` check (major + prerelease) refuses old archives; existing `.odict` files must be
  recompiled from source. Identical constraint and upgrade-tool mechanism to ADR-0001 / #1303.
  **Sources do not break:** `<sense pos="…">` stays accepted as a deprecated input alias (ADR-0000
  lifecycle step 1) and is read as `<morphology pos="…">`. A token that maps to no UPOS becomes `X`
  plus a verbatim `<xpos scheme="https://odict.org/schemes/morphology/legacy/v2">` (must-not-drop),
  and an explicit `<morphology pos>` wins over the attribute. Output always uses `<morphology>`.
- **One mapping table, reused three ways.** A source-token → slot table drives (1) migrating existing
  odict data (`plural`→`Number=Plur`; the 117 POS → `(UPOS, xpos-verbatim)`; morphological
  `FormKind` → features), (2) wiktextract import (its flat tag list — the driving data source —
  partitioned into features / `<tag>` / `xpos`), and (3) forgiving human input. The table holds only
  **unambiguous** mappings; anything ambiguous or unknown falls through to `<tag>` verbatim
  (must-not-drop). Migration is **auto + report-not-gate**, and **re-runnable**: preserved tags are
  *deferred structuring*, not loss — a future, richer table can migrate them later. The honest cost
  is that curating this table (wiktextract has hundreds of tags, many ambiguous across the
  morphology/register line) is a substantial one-time effort; must-not-drop makes an incomplete table
  *safe* rather than lossy.
- **Library as the single contract.** All clients consume odict as a library, so there is one feature
  parser/canonicalizer/matcher: `has_feature(...)`-style accessors over the structured `Vec<Feat>`,
  `to_conllu_feats()` for UD-tool interop, and a derived UPOS view for the legacy POS. Clients never
  parse raw strings or implement canonicalization.
- **New work unlocked:** faceted feature search (membership queries on structured features — e.g. all
  feminine plurals), UPOS-level cross-language POS queries, and CoNLL-U export.

## Future: adopting lexicographic standards (TEI, LexInfo)

This design deliberately scopes itself to the *morphology* axis and leaves the *lexicographic* axis
for later — and is shaped so that adopting it is additive, not a rework. The architecture is **one
container per annotation axis, each governed by the standard that actually owns it**:

| Axis | Standard | Now | Future |
|---|---|---|---|
| Morphology (grammatical properties) | **UD** | `<morphology>` | — |
| Usage (register / domain / style) | **TEI `<usg>` + LexInfo** | `<tag>` (placeholder) | `<usage>` |
| Form typology (kind of lemma→form link) | **TEI `<form>/@type` + LexInfo** | `FormKind` (placeholder) | form restructure |

`<tag>` and `FormKind` are explicitly **odict-domain placeholders** for concepts UD cannot
standardize but the TEI/LexInfo lexicographic layer can. When that layer is adopted, register/domain
labels migrate from `<tag>` into a `<usage>` *sibling* of `<morphology>` (a clean vocabulary
substitution), and `FormKind`'s relationship types map onto TEI's form typology (a larger change,
since it touches odict's form/lemma *structure*, not just a label vocabulary). The document's edition
(ADR-0000) extends to carry the TEI/LexInfo versions, exactly as it carries UD's. Nothing in this ADR
forecloses that work; it establishes the pattern the lexicographic layer will follow.
