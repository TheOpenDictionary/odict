---
status: proposed
---

# Lexicographic usage labels and lexical relations on TEI Lex-0 + LexInfo

## Decision

Continue ADR-0002's "one container per annotation axis, each governed by the standard that owns
it" architecture into the two *lexicographic* axes UD cannot standardize, replacing odict's two
remaining ad-hoc mechanisms:

1. **Usage labels** — the unstructured `<tag>` children (register/domain/style/temporal/…) become a
   new `<usage>` container, a **sibling of `<morphology>`**, structured by **TEI Lex-0** and valued
   by **LexInfo**.
2. **Lexical relations** — the residual `FormKind` (`Conjugation`/`Inflection`/`Other`) becomes a
   **coarse lexical-relation typology** on odict's existing cross-reference struct, whose element is
   **renamed `<form>` → `<lexical>`** (struct `Form` → `LexicalRelation`), grounded in **OntoLex
   `vartrans`/LexInfo**, *not* TEI `<form>/@type`. The rename also retires the name collision with
   TEI's inline `<form>` that this axis spends effort disambiguating.

```xml
<sense>
  <morphology pos="NOUN">…</morphology>              <!-- ADR-0002: grammatical axis (UD) -->
  <usage>                                            <!-- this ADR: usage axis (TEI Lex-0 + LexInfo) -->
    <socioCultural>slang</socioCultural>             <!-- named alias = implicit @datcat + @valueDatcat -->
    <domain>medicine</domain>
    <domain>law</domain>                             <!-- multi-value = repeated elements -->
    <geographic bcp47="en-GB">British</geographic>   <!-- diatopic: bcp47 authoritative, text = display -->
    <usg type="someNewAxis">x</usg>                  <!-- open tail: unknown @type -->
  </usage>
  <definition value="…"/>
  <lexical kind="inflection" term="…"><morphology>…</morphology></lexical>   <!-- relation + inline cell -->
  <lexical kind="variant" term="國"/>                                          <!-- script Unicode-derived; no bcp47 -->
  <lexical kind="variant" term="温かい"><note value="体の部分・物の温度・心情について。"/></lexical>  <!-- per-variant note -->
</sense>
```

## Two standards, two layers: TEI Lex-0 for *structure*, LexInfo for *values*

TEI and LexInfo are not alternatives; they own different layers, and `<usage>` uses each for the
layer it owns — the same two-part move ADR-0002 made with UD, but split across two specs:

| Layer | Morphology (ADR-0002) | Usage (this ADR) |
|---|---|---|
| **Structure / partition** | UD's CoNLL-U column split | **TEI Lex-0** `<usg>` container + `@type` sub-axes |
| **Value identity** | UD feature-value inventory | **LexInfo** ontology individuals, addressed by URI |

The bind is TEI's own hook: **`att.datcat`** exists precisely to point an element's value at an
external Data Category Registry. `@datcat` names the *container* concept (the category — e.g. "this
is a `socioCultural` marker"); `@valueDatcat` names the *value* concept (e.g. `slang` → LexInfo
`slangRegister`). LexInfo is one such registry; the two specs were designed to compose this way.
Neither alone suffices: TEI Lex-0 deliberately does **not** standardize the values (they'd be free
text), and LexInfo is RDF, not an XML dictionary element. `@valueDatcat`-on-`<usg>` is structurally
the same move as `scheme`-on-`<xpos>`: an open URI that turns a human-readable value into an
*interpretable* one.

## Axis 1 — Usage labels: `<tag>` → `<usage>`

**Sub-axis partition = TEI Lex-0's curated `@type` set, not TEI P5's raw one.** TEI P5's `<usg>`
mixes usage labels with collocational/example markers (`colloc`/`obj`/`subj`/…); TEI Lex-0 curates
to the lexicographic-usage axes. odict adopts the genuinely-usage subset:
`socioCultural`, `domain`, `temporal`, `geographic`, `frequency`, `attitude`, `normativity`
(dropping TEI Lex-0's `meaningType`/`textType`/`hint` as sense/discourse markers, and `gram` as
morphology's turf). **"Register" is no longer odict's headline term** — TEI Lex-0 splits it into
`socioCultural` (slang/colloquial/formal), `attitude` (vulgar/humorous/derogatory), `normativity`
(nonstandard/proscribed), and `frequency` (rare/common). This is "adopt the standard's vocabulary,
don't invent one," applied to the partition.

**Serialization = named-element aliases over one open model** (same shape as ADR-0002's
`<gender>`/`<feat>`):

- A **known `@type` serializes as its named element** — `<socioCultural>`, `<domain>`,
  `<geographic>`, `<temporal>`, `<frequency>`, `<attitude>`, `<normativity>`. The element name
  carries an **implicit `@datcat`** (odict publishes the canonical category URI under resolvable
  `https://odict.org/datcat/…`, the schemes-URL move from ADR-0002). These are *sugar over one
  `Usage` model*, not a second data model — exactly as ADR-0002's named features alias one `Feat`.
- The **open tail uses generic `<usg type="…">`** for an unknown sub-axis (must-not-drop).
- Element **text is the human-readable value**; a **known value resolves to its LexInfo URI via a
  permanent, normative-but-non-exhaustive well-known-values registry** (the analogue of ADR-0001's
  notation registry and ADR-0002's well-known schemes) — so bare `<socioCultural>slang</socioCultural>`
  is the ergonomic, complete, hand-authored canonical form, no URI required. `@valueDatcat` is
  **optional**, present only to pin an open-tail value.
- **Canonical-at-rest mirrors ADR-0002 exactly:** a known type emits as its named element; generic
  `<usg type="…">` is reserved for the open tail; a known type written generically is normalized to
  its named element **with a warning**. Values sorted + deduplicated; **multi-value = repeated
  elements**, never a comma list. (TEI's native serialization *is* repeated `<usg>` elements, so
  `<usage>` has **no** boundary-conversion form at all — unlike features, whose comma form exists
  only at the CoNLL-U boundary.)

**Value-datcat resolution cascade** (your "`usg` attr > `usage` attr > odict default"):

1. explicit `@valueDatcat` on the element (open-tail / pinning) — **implemented now**;
2. a default base/registry on the `<usage>` container — **reserved, additive** (a `<usage>` with no
   such attribute falls through; can be added later with zero data migration, so the
   base-vs-prefix concatenation question is deferred);
3. odict's well-known-values registry + implicit category from the element name — **implemented now**.

**LexInfo is the preferred value registry; CLARIN-CCR is an acceptable per-value alternate; neither
is hard-bound.** LexInfo is OntoLex-Lemon's native data-category ontology, open (GitHub PRs), and
lexicographically richer; CCR is ISO-12620-lineage and stable but **closed** (only national
coordinators edit) and metadata-leaning. Since `@valueDatcat` is just a URI, odict's well-known
registry curates "best available PID per value," using a CCR PID where it is the better/canonical
one and falling back to odict-owned `https://odict.org/datcat/…` for genuine gaps. LexInfo's usage
coverage is itself uneven — `frequency`/`normativity`/`socioCultural` enumerate small value sets
(the well-known core), while `domain` and `geographic` are **open properties with no enumerated
values** (intrinsically unbounded — thousands of fields/regions). So the bounded-core/open-tail
split is not imposed; it is the shape LexInfo already has.

**`geographic` reuses bcp47, it does not fork a region vocabulary.** Diatopic usage on a sense/form
("this sense is chiefly British") is distinct from the bcp47 *identity* of a concrete artifact (a
pronunciation's transcription, ADR-0001). But its **value is a bcp47 tag**, not a free string:
`<geographic bcp47="en-GB">British</geographic>`. The `@bcp47` is **authoritative** for matching
("filter by region" = subtag membership, ADR-0001's rule); the element **text is an optional
human-readable display label** (the lexicographer's authored "British", and the *only* readable form
for the private-use tail like `und-x-gl-…` that CLDR cannot resolve). A *principled asymmetry* from
`<socioCultural>` (where the text value is authoritative and the URI optional): `geographic` inverts
it because, uniquely, it has a universal machine vocabulary (IANA) the other axes lack — which is
why it has no LexInfo individuals and should not. Drift between `@bcp47` and the text is cosmetic
(machine ops use `@bcp47`); the library may warn when the text disagrees with CLDR's display name
(advisory, never a gate). The sub-ISO long tail (`Jiangkou`, `Putian`) reuses ADR-0001's
`wd`/`gl` private-use disambiguator wholesale.

## Axis 2 — Lexical relations: `<form>` → `<lexical>`, `FormKind` → a coarse relation typology

**odict keeps its cross-reference relation model; it does not adopt OntoLex/TEI inline forms.** An
odict `<lexical kind="conjugation" term="ran"/>` (the element formerly named `<form>`) is a
*self-closing, typed pointer to another entry by headword string* — it carries no inline wordform.
TEI/OntoLex `<form>` is the opposite: an *inline realization with `writtenRep`*, attached at the
**entry** level. These are different data models; odict's closest analogue to an inline TEI `<form>`
is a whole **Entry**, not its `LexicalRelation` struct. So the handoff premise — `FormKind` → TEI
`<form>/@type` — was the **wrong mapping** (and renaming odict's element `<form>` → `<lexical>`
retires the very name collision that wrong mapping rode on). odict's relation struct is a *typed
lexical relation between entries*, whose standards-home is OntoLex `vartrans` `LexicalRelation` / TEI
`<xr type=>`, **not** the form typology.

Restructuring to inline forms (Option 2) was rejected: it would destroy the property that every
wordform is its own searchable Entry, force a massive rkyv-layout/search/`EntryRef`-resolution
migration, and contradict the wiktextract source model (ADR-0002's driving data) where inflected
forms genuinely *are* their own entries. "Adopt the standard's *vocabulary*, not necessarily its
*data model* when yours serves a valid purpose" — the same discipline as ADR-0002 keeping structured
XML over CoNLL-U strings.

**The relation `kind` stays coarse, because ADR-0002 already absorbed the fine detail.** LexInfo's
inflectional relations (`pastTenseForm`, `pluralForm`, `comparativeDegreeForm`, …) are exactly the
UD features ADR-0002 moved onto the form. Encoding them as `kind` values would re-create the
redundancy ADR-0002 removed. Division of labor:

- **`kind` says only *what category of link* this is** — a bounded enum, self-interpreting at the
  LexInfo/OntoLex version pinned by the edition (ADR-0000), with an `Other(String)` open tail (treated
  like UPOS's `pos`).
- **The *which* lives on the linked form's own `<morphology>` and `<usage>`** — read from there,
  never restated on the link.
- **An optional `@qualifier` refines a core `kind` into a sub-type** without losing the coarse
  relation — `<lexical kind="abbreviation" qualifier="acronym"/>` — for sub-types that are a property
  *of the relation*, not derivable from the linked node. Shared with `<semantic>` (ADR-0004, where the
  full mechanism, the `(kind, qualifier)`→LexInfo-URI registry, and the qualifier-vs-`Other`-tail
  partition are defined). A client that knows only the core `kind` degrades gracefully (an acronym is
  still an abbreviation).

| `kind` | grounding | the "which" lives in |
|---|---|---|
| `inflection` | OntoLex `otherForm` / morph module | linked form's `<morphology>` features |
| `derivation` | `vartrans` + LexInfo `derivedForm`/`root` | — |
| `variant` | LexInfo orthographic/spelling variant | script (Unicode-derived) / region (`<geographic>`) |
| `abbreviation` | LexInfo `acronymFor`/`clippedTermFor`/`contractionFor` | `@qualifier` (acronym/clipping/contraction) |
| `compound` | OntoLex `decomp` module | — |
| `homophone` | LexInfo `homophone` (`lexicalRel`) | — |
| `homograph` | LexInfo `homograph` (`lexicalRel`) | usually the multi-`<ety>` split, not a link |
| `other` | open tail (`Other(String)`) | — |

- **`Conjugation` and `Inflection` merge into one `inflection`.** Conjugation is verbal inflection;
  verb-vs-other is already in `pos` (UPOS) and the specific inflection in features. Keeping both is
  the redundancy ADR-0002 fought; LexInfo/vartrans don't distinguish them at the relation level
  either. (Bonus: a single `inflection` removes the need to explain why declension isn't a variant.)

- **`homograph`/`homophone`/`homonym` are `<lexical>` kinds, not semantic relations.** They *are*
  different lexemes, but LexInfo classes them as `lexicalRel` (domain `LexicalEntry`) — **form/sound
  identity**, not meaning — so they belong here, the same OntoLex `LexicalRelation` family as the rest
  of `<lexical>`, **not** in the semantic-relation `<semantic>` axis (ADR-0004) and **not** in `see_also`. (An
  earlier draft sent them to "generic see-also, Axis 3"; that rested on a since-corrected reading of
  `see_also`.) `homograph` is usually moot within one dictionary: same spelling ⇒ same `term` ⇒ the
  **same Entry**, separated by multiple `<ety>` blocks — so a `homograph` *link* is meaningful only
  cross-dictionary (kept for the open tail). `homophone` (same sound, different spelling: there/their,
  橋/箸) is a genuine cross-entry link.

- **`variant` = an alternative written representation of the *same* lexeme** (国/國, sr-Cyrl/sr-Latn,
  kanji/kana, colour/color, 暖かい/温かい) — distinct from the different-lexeme `homograph`/`homophone`
  above. **The variant link carries no `bcp47`**; its distinguishing axis is
  always read elsewhere:
  - **script** is Unicode-derivable from `term` (國 is Traditional-Han codepoints; kana ≠ kanji
    codepoints) → **no annotation**; when script is *both* ambiguous (shared trad/simp glyphs) and
    diatopically meaningful, that is a *usage* statement → `<geographic bcp47="zh-Hant">`;
  - **region** (colour = GB) → the form's `<usage><geographic bcp47="en-GB">`.

  **Cross-language romanization/transliteration is *not* a `variant`.** Beijing↔北京 (and the notation
  distinction Beijing vs Peking) is **etymological provenance** across languages, not an alternative
  spelling of one lexeme — so it belongs to a future *etymology-relation* axis (below), not to
  `<lexical>`. This is precisely why the relation needs no `@bcp47`: within-language variants are
  distinguished by Unicode script or diatopic usage, and cross-language romanization is etymology.

**A `<lexical>` may carry a `<note>` — a short applicability hint, never a gloss.** Because a
`<lexical>` points to a *non-entry* (a gloss-less form, not its own Entry), the link itself is the
only home for "when is this spelling used" (暖かい = whole-body/climate, 温かい = part/object/emotion).
It therefore carries an optional `<note>` (reusing the existing `Note` struct, so per-form
`<example>`s ride along). This is consistent with the coarse-`kind` principle — that principle puts
detail on the *linked node* when there is one; a gloss-less form has none, so the note lives on the
link. The line: a `<note>` is a **short hint, not a `<definition>`**. A form that needs a standalone
meaning is, by that fact, a distinct *sense* (sense-scope the variant) or a distinct *word* (promote
to its own Entry + `<semantic>`, ADR-0004) — the **promotion rule**, never a form-level `<definition>`.

**No Entry per declension.** Because ADR-0002 puts `<morphology>` on the relation struct, a
`<lexical>` carries its inflected orthography (`term`) **plus its features inline**, so an N-cell
paradigm is N lightweight `<lexical>` children under the sense — not N Entries. A full Entry is minted
only for a form that is independently lexicalized (its own senses/pronunciations); search indexes
relation `term`s so cells remain findable without being entries. The residual paradigm repetition
across a polysemous lexeme's senses is a **storage** concern, answered as ADR-0001 answered tag
repetition: Brotli collapses it on disk now, `rkyv_intern` behind the newtype later if measured —
**no logical-schema contortion**.

**Link direction: canonical down-link + generated back-references + `Sense.lemma` as guard.**

- The **`<lexical>` down-link is canonical at rest** (paradigm groups with its lemma, compresses well)
  and is the single source of truth for the lemma↔form edge.
- **Back-references (form→lemma) are generated** by the library into a reverse index — a derived
  accessor (library-as-single-contract), so they cannot disagree with the forward edge.
- **`Sense.lemma` is retained, repurposed** to (1) a *forgiving authoring input from the form's end*
  (a form-centric source authors it; the compiler reconciles into the canonical edge — the same
  "forgiving input, canonicalized on compile" as ADR-0002), and (2) a *free-floating guard* (a sense
  that is itself a derived form must resolve to a lemma; the compiler warns if not — advisory, not a
  gate). It necessarily persists at rest when the lemma entry is **absent** from this dictionary, the
  one case the down-link cannot cover.
- **`Entry.see_also` is a *redirect*, not a relation.** An earlier draft called it "the generic
  'related, no specific relation' pointer beneath the typed relations" — the code disagrees:
  `find_entry` *follows* `@see` (bounded by a max-redirect count, recording `directed_from`) and
  returns the **target** entry in place of this one (`color → see colour`). It is **substitutive, not
  additive**, and makes no meaning claim — so it is orthogonal to both `<lexical>` and the semantic
  `<semantic>` (ADR-0004), not the bottom of either ladder. It stays as the redirect.

## Version pinning

TEI Lex-0 and LexInfo are two more standard-version contracts carried by the document's **edition**
(ADR-0000), alongside UD/Unicode/CLDR/IANA — provenance/advisory, recording which rules produced the
canonical form.

## Considered options

- **Keep "register" as odict's headline usage axis** — rejected: TEI Lex-0 deliberately split it;
  keeping it re-invents a coarse odict-specific vocabulary over the standard's finer one.
- **TEI P5's full `@type` set** — rejected: includes collocational/example markers that aren't usage
  labels. Curated to TEI Lex-0's usage subset.
- **TEI-literal `<usg type="…">` as the canonical form** — rejected in favor of named-element
  aliases: the `att.datcat` hooks make a named element *formally equivalent* to the typed form
  (implicit `@datcat` from the element name), so we get morphology-consistency *and* TEI-fidelity at
  once, sugar over one model. Generic `<usg type="…">` is kept for the open tail.
- **CLARIN-CCR as the primary value registry** — rejected as primary: it is a *closed* registry
  (gaps can't be filled by odict) and metadata-leaning. Kept as a per-value alternate where it owns
  the better PID.
- **Comma multi-values** (`<domain>medicine,law</domain>`) — rejected: stringly-typed packing that
  defeats per-value interpretation; repeated elements instead (and TEI's native form *is* repeated
  elements).
- **A free-string / LexInfo region vocabulary for `geographic`** — rejected: forks "how odict names
  a region" away from bcp47. `geographic`'s value is a bcp47 tag (ADR-0001 apparatus + `wd`/`gl`).
- **`FormKind` → TEI `<form>/@type`** (the handoff premise) — rejected: TEI `<form>` is an inline
  realization; odict's relation struct is a cross-entry pointer. Mapped to a relation typology
  instead, and the element renamed `<form>` → `<lexical>` to retire the TEI name collision.
- **Keeping the element name `<form>`** — rejected: it is a *relation*, not a shape, and it shares a
  name with TEI's inline `<form>` that this axis must repeatedly disambiguate; `<lexical>` names the
  OntoLex `LexicalRelation` axis it embodies and pairs with `<semantic>` (`SenseRelation`, ADR-0004).
- **`homograph`/`homophone`/`homonym` as `<semantic>` / `see_also`** — rejected: LexInfo classes them
  as `lexicalRel` (form/sound identity, `LexicalEntry` domain), not `senseRel`; they are `<lexical>`
  kinds. (And `homograph` within one dictionary is the multi-`<ety>` split, not a link.)
- **A `<definition>` on a `<lexical>` (variant gloss)** — rejected: a form needing a standalone
  meaning is a sense (sense-scope it) or a word (promote it); a `<lexical>` carries only *annotations*
  (`<note>`/`<example>`/`<usage>`/`<morphology>`), never a gloss.
- **Restructure to OntoLex/TEI inline forms** — rejected: destroys forms-as-searchable-entries,
  huge migration, fights the wiktextract source model.
- **Fine-grained LexInfo inflectional relations as `kind`** — rejected: re-encodes the features
  ADR-0002 already moved onto the form. `kind` stays coarse; the "which" lives in `<morphology>`.
- **An Entry per inflected paradigm cell** — rejected: wasteful for fusional/agglutinative
  languages; inline `<lexical>` cells (with form-level `<morphology>`) carry the paradigm; storage
  dedup handles repetition.
- **Entry-level `bcp47` for headword orthography** — rejected: the variant's distinguishing info
  already has homes (region → `<usage><geographic>`; script → Unicode-derived or diatopic
  `<geographic>`), so a new `Entry` field would restate intrinsic info — the duplication the
  coarse-`kind` principle rejects.
- **`@bcp47` on the `<lexical>` variant link** (to carry a romanization's notation) — rejected:
  within-language variants are distinguished by Unicode-derived script or diatopic `<geographic>`
  usage, needing no link tag; and cross-language romanization (Beijing↔北京, Beijing vs Peking) is
  *etymological provenance*, not a same-lexeme variant, so it belongs to a future etymology-relation
  axis. The `<lexical>` relation stays clean — no `bcp47`.
- **Authoring via the migration table (compiler expands bare tokens)** — rejected as the steady-state
  story: the at-rest form must be ergonomic to hand-author. The migration/import/forgiving-input
  table is a *temporary* convenience; the *permanent* well-known-values registry (label→URI) is what
  makes bare values resolvable, and is a distinct, lasting part of the library contract.

## Consequences

- **Hard, recompile-only migration / major version bump.** `Sense` and the relation struct
  (`Form` → `LexicalRelation`, gaining `<usage>` and an optional `<note>`) change, the element renames
  `<form>` → `<lexical>`, `<tag>` changes meaning (structured labels move out), `FormKind` loses/merges
  variants and gains `homograph`/`homophone`/`homonym` — all rkyv-layout-affecting. `is_compatible`
  refuses old archives; `.odict` files recompile from source. Identical mechanism to ADR-0001/0002,
  and rides their bump. **Sources do not break:** `<form kind term>` stays accepted as a deprecated
  input alias (ADR-0000 lifecycle step 1) and is read as `<lexical>`. The morphological `FormKind`
  values become `inflection` plus the feature they named (`plural` → `Number=Plur`, `comparative` →
  `Degree=Cmp`, …), and `conjugation` becomes `inflection`. Output always uses `<lexical>`.
- **One mapping table, reused, again.** The same source-token → slot table (ADR-0002) now also
  partitions wiktextract tags into `<usage>` sub-axes (the register/domain/geo tokens it left in
  `<tag>`), drives migration of existing `<tag>` data, and powers forgiving human input. Unambiguous
  mappings only; the ambiguous/unknown tail falls through to `<tag>` verbatim (must-not-drop);
  migration is auto + report-not-gate + re-runnable.
- **`<tag>` survives as the unstructured fallback / must-not-drop bucket** beneath `<usage>`.
- **Library as the single contract.** One usage parser/canonicalizer/matcher and one relation
  resolver: `valueDatcat` resolution cascade, well-known-values lookup, generated form→lemma
  back-references, the free-floating guard, CLDR region display, and Unicode script detection all
  live in the library; clients neither parse strings nor compute inverses.
- **New work unlocked:** faceted usage search (filter by `socioCultural`/`domain`/region-subtag),
  typed lexical-relation navigation, and TEI Lex-0 / OntoLex export.

## Axis 3 — lexico-semantic sense relations: done in ADR-0004

The third axis identified here — typed **lexico-semantic relations between *different* lexemes**
(OntoLex `vartrans:SenseRelation` + LexInfo `synonym`/`antonym`/`hypernym`/…), which `Entry.see_also`
was carrying unstructured — has since been designed in **ADR-0004**:
a new sense-level `<semantic>` element (the `SenseRelation` twin of `<lexical>`). That pass also
*corrected* this ADR's two mischaracterizations folded in above: `see_also` is a **redirect**, not the
untyped bottom of the relation ladder; and `homograph`/`homophone`/`homonym` are `<lexical>` kinds
(`lexicalRel`), not Axis-3 see-also material.

## Future: Axis 4 — cross-language etymology relations

Still deferred to its own pass: **cross-language romanization/borrowing provenance** (Beijing ← 北京;
Beijing vs Peking as romanization conventions) is *etymological*, and odict's `Etymology` carries no
typed cross-reference today. Typing it — an *etymology-relation* axis — is deferred to ADR-0005. The
old "romanization loose-end" resolves purely by classification: a pronunciation transcription is
`bcp47` on `<pronunciation>` (ADR-0001); a within-language script/region variant is
`<lexical kind="variant">` (script Unicode-derived, region diatopic); and cross-language provenance is
etymology — so nothing romanization-related needs a `bcp47` on `<lexical>`.
