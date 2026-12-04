---
status: proposed
---

# Lexico-semantic sense relations: typed `<semantic>` on OntoLex SenseRelation + LexInfo

## Decision

Continue ADR-0002/0003's "one container per annotation axis, each governed by the standard that
owns it" architecture into the **third** lexicographic axis: **lexico-semantic relations between
*different* lexemes related in *meaning*** (synonym/antonym/hypernym/…). odict's `Entry.see_also` was
carrying this duty unstructured; this ADR replaces that role with a new typed, sense-level cross-
reference, grounded in **OntoLex `vartrans` `SenseRelation`** valued by **LexInfo** — leaving
`see_also` to be what the code already makes it: a redirect.

```xml
<sense>
  <morphology pos="ADJ">…</morphology>             <!-- ADR-0002: grammatical axis (UD) -->
  <usage>…</usage>                                 <!-- ADR-0003: usage axis (TEI Lex-0 + LexInfo) -->
  <definition value="ほどよい温度で快適な状態である。"/>
  <lexical kind="variant" term="温かい"/>           <!-- ADR-0003: lexical relation (OntoLex LexicalRelation) -->
  <semantic kind="synonym" term="温暖"/>             <!-- this ADR: semantic relation (OntoLex SenseRelation) -->
  <semantic term="ほかほか"/>                         <!-- no @kind = LexInfo relatedTerm (generic) -->
  <semantic kind="synonym" term="怨怪">              <!-- a dialectal synonym: the relation's diatopic scope -->
    <usage><geographic bcp47="nan-x-gl-hokk1242">Hokkien</geographic></usage>
  </semantic>
</sense>
```

A new `Sense.semantic: Vec<SenseRelation>` field (element `<semantic>`, struct `SenseRelation`);
structurally a twin of ADR-0003's `<lexical>` (`Option<kind>` + optional `qualifier` + `term:
EntryRef` + an optional `<usage>` scope — see *Diatopic scope* below), but a **separate element**
because it is a **different OntoLex axis** (see below). The
element is named `<semantic>` (not `<related>`) so the four sense-child axes read as a self-
documenting set — `<morphology>` / `<usage>` / `<lexical>` / `<semantic>` — each naming its axis and
owning standard, and so it pairs unambiguously with `<lexical>` rather than reading as a vague
synonym of `<usage>`.

## The structural catch: sense-attached, entry-targeted

Synonymy is **sense-specific** ("bank"=riverside vs finance have different synonyms), and OntoLex
models `SenseRelation` between two `LexicalSense`s — so the relation construct **attaches to
`Sense`**, not `Entry`. But its **target is a whole entry** (`EntryRef`, a headword string), *not* a
pointer to a specific sense of the target. Two reasons this asymmetry is correct, not a compromise:

- **The source data has no sense-granular targets.** wiktextract's `synonyms`/`antonyms`/`related`
  are bare words (`{"word": "交仗", …}`) attached *per source-sense*, never pointing at a target
  sense. Source-side sense-specificity is real; target-side sense-specificity is not in the data.
- **odict has no sense-addressing scheme**, and minting one (`EntryRef#sense-id`) is a large, separate
  concern. Targeting an entry keeps perfect symmetry with `<lexical>` (`term: EntryRef`), the model
  this axis mirrors.

So: **source-side sense-specific (captured by placement on the sense), target-side entry-coarse.**

## A separate element from `<lexical>`: two OntoLex axes, never folded

`<semantic>` and ADR-0003's `<lexical>` are structurally identical (both a `kind`+`term` pointer with
an optional `<usage>` scope on a sense — see *Diatopic scope*), yet they are **distinct elements**
because OntoLex splits them into distinct classes:

| Element | OntoLex class | Relates | Examples |
|---|---|---|---|
| `<lexical>` (ADR-0003) | `vartrans:LexicalRelation` | *same/related lexemes by form* | inflection, derivation, variant, abbreviation, compound, **homograph/homophone** |
| `<semantic>` (this ADR) | `vartrans:SenseRelation` | *different lexemes by meaning* | synonym, antonym, hypernym/hyponym, holonym/meronym |

Folding them into one element would conflate two axes the standard separates and put a form-relation
name on a meaning-relation (or vice-versa). They stay separate even though the Rust structs look
alike — the same "never fold one axis into another" discipline as ADR-0002/0003.
(`homograph`/`homophone`/`homonym` are LexInfo `lexicalRel`, **form/sound identity** — so they live on
`<lexical>`, not here; see ADR-0003.)

## Diatopic scope: an optional `<usage>` on the relation (mirrors `<lexical>`)

`<semantic>` carries an optional `<usage>` — the **diatopic/register scope of the relation itself**,
the exact `<usage>` container ADR-0003's `<lexical>` already has (we use it there for a regional
variant's `<geographic>`). A dialectal synonym is the same shape on the meaning axis: `怨怪` is the
**Hokkien** word for a concept, `削减` the **Southwestern-Mandarin** one — the lect is a property *of
the synonymy*, and a relation list is read as "the X-dialect synonym is …".

This does **not** reopen the `@kind`-is-an-attribute decision below: `@kind` stays a singular
attribute (one relation type per pointer); `<usage>` is an orthogonal *scope*, not a second type. The
pointer is still a leaf in the sense that matters — it names exactly one relation.

Two facts forced this over the alternatives:

- **The scope is frequently *not* derivable from the target node.** For an in-dictionary target the
  lect echoes the target's own `<usage>` (redundant but harmless, and self-documenting). But the
  dominant case in real data is a **dangling** target: a hyper-local lect word (`月乸` = Conghua
  Cantonese for *moon*, `月基` = Shajing Cantonese) that is **no headword** — it carries *nothing but*
  the lect, because the word simply *is* "how that dialect says the concept." In a full Chinese
  extract ~¾ million such relation links exist. Their lect is unrecoverable with nowhere to put it.
- **The alternative — a stub target entry — is worse.** Synthesizing a headword per dangling target
  yields hundreds of thousands of contentless "the Conghua word for *moon*, def: —" entries (the
  "plural-of"/"synonym-of" junk anti-pattern). Putting the scope on the relation keeps it where it is
  legible and avoids minting junk nodes. **The relation's target stays an `EntryRef`; the scope rides
  the relation, not a fabricated node.**

The scope **rides through inverse generation unchanged** (§Symmetry): if `怨怪` is a Hokkien synonym
of X then X is a Hokkien synonym of `怨怪`. A consumer that wants only the relation type ignores
`<usage>`; faceting by lect reads it.

## Vocabulary: a coarse bounded core valued by LexInfo, `None` = relatedTerm, open tail

Verified against the live LexInfo 3.0 ontology (not asserted from memory). The bounded core is the six
lexicographically central `senseRel` individuals that also map 1:1 onto wiktextract's sense-level
fields:

| `kind` | LexInfo individual | symmetry | wiktextract |
|---|---|---|---|
| `synonym` | `synonym` | symmetric (+transitive) | `synonyms` |
| `antonym` | `antonym` | symmetric | `antonyms` |
| `hypernym` | `hypernym` | ↔ `hyponym` | `hypernyms` |
| `hyponym` | `hyponym` | ↔ `hypernym` | `hyponyms` |
| `holonym` | `holonymTerm` | ↔ `meronym` | `holonyms` |
| `meronym` | `meronymTerm` | ↔ `holonym` | `meronyms` |

- **`kind` is *optional* — its absence is the generic relation.** Omitted `@kind` = LexInfo
  `relatedTerm` ("related, unspecified"), the generic floor of the semantic axis. There is **no
  `related` *value*** in the enum; the generic case is `None`, mirroring `<lexical>`'s
  `Option<kind>`. A source emitting `related`/`relatedTerm` canonicalizes to *omitted* `@kind` (with a
  warning), the ADR-0003 "known-thing-written-generically → normalize" move. So one construct,
  optional specificity — **not** a tiered hierarchy.
- **Refinements of a core kind go to `@qualifier`, not the tail** (see next section):
  `approximateSynonym` = `kind="synonym" qualifier="approximate"`; the part/member/substance meronym
  sub-variants = `kind="meronym" qualifier="part|member|substance"`. The coarse main relation is never
  lost.
- **`Other(String)` open tail** carries only relations that are **not** a refinement of any core kind
  — `coordinateConcept`, `pertainsTo`, `causallyRelatedConcept`, `collocation`, … — must-not-drop,
  pinned by `@valueDatcat`.

## Symmetry & generated inverses: canonical = broadening, library mirrors

Semantic relations have symmetry structure (verified in LexInfo): `synonym`/`antonym`/`relatedTerm`
are **symmetric**; `hypernym`↔`hyponym` and `holonym`↔`meronym` are **inverse pairs**. Mirroring
ADR-0003's "canonical at rest + generated back-references":

- **Store one direction; the library generates the inverse** into a reverse index (a derived accessor
  — library-as-single-contract — so forward and back can't disagree). Symmetric relations are stored
  once; the mirror is materialized. The canonicalizer dedups if both are written.
- **Canonical direction = broadening/up:** store `hypernym` on the narrower term (poodle → dog) and
  `holonym` on the part (hand → body). This is a **principled inversion of ADR-0003's down-link**:
  ADR-0003 anchored forms on the lemma because forms *are derivatives* of it and derivation is sparse;
  here hypernymy is pervasive and bidirectional, and storing the upward edge makes a **new specific
  entry a self-contained addition** — you add *poodle* with its upward pointer and never touch *dog*.
  Lower maintenance burden, the deciding factor.
- **Forgiving authoring** (ADR-0003's "forgiving input, canonicalized on compile"): an editor may
  write the wrong direction; the compiler reconciles it into the canonical edge with a warning, like
  `Sense.lemma` reconciliation.
- **Dangling targets:** semantic relations frequently point at a headword *absent* from this
  dictionary (dog → animal, where *animal* may not be an entry). There the stored forward edge is all
  there is; the inverse stays **virtual** (computed if/when the target appears) — the same "persists at
  rest when the target entry is absent" carve-out `Sense.lemma` already has.

## `@qualifier`: refine a coarse kind without losing it (shared with `<lexical>`)

An optional **`@qualifier`** attribute refines a core `kind` into a sub-type while keeping the coarse
relation legible: `<semantic kind="synonym" qualifier="approximate" term="…"/>`,
`<semantic kind="meronym" qualifier="part" term="…"/>`. It is **shared by both relation elements** —
`<lexical>` gets it too (`kind="abbreviation" qualifier="acronym|clipping|contraction"`), since the
twins should refine alike. This is *not* the `Other` tail by another name; the two are partitioned:

- **`@qualifier`** = a thing that genuinely **is a kind of** the core relation (an approximate synonym
  *is a* synonym; a part meronym *is a* meronym). Lives on the link because the distinction
  (approximate; part-vs-member) is a property *of the relation*, not derivable from the linked node —
  so it does not violate the coarse-`kind` "specifics on the node" principle.
- **`Other`/`@valueDatcat`** = a relation that is **not** a refinement of any core kind
  (`pertainsTo`, `collocation`, `coordinateConcept`).

Two payoffs, both client-facing: **graceful degradation** (a client that knows only the six core kinds
treats `synonym/approximate` *as* a synonym — over-broad, never wrong; the opaque `Other(...)` tail it
could not classify at all) and **correct faceting** ("all synonyms" matches plain + approximate; "all
meronyms" matches part/member/substance).

**Value identity — no loss of LexInfo precision, bounded registry work.** LexInfo keeps these atomic
(`approximateSynonym`, `partMeronym`), so odict owns the qualifier *tokens* — but they are not orphan
vocabulary: the well-known-values registry maps the **`(kind, qualifier)` pair → the LexInfo URI**,
recomposing the exact individual. Same label→URI pattern as ADR-0003, keyed on a pair:

| `kind` | `qualifier` | resolves to |
|---|---|---|
| `synonym` | `approximate` | `lexinfo:approximateSynonym` |
| `meronym` | `part` / `member` / `substance` | `lexinfo:partMeronym` / `memberMeronym` / `substanceMeronym` |
| `abbreviation` | `acronym` / `clipping` / `contraction` | `lexinfo:acronymFor` / `clippedTermFor` / `contractionFor` |

Only a qualifier with **no** LexInfo atom needs an odict-owned `https://odict.org/datcat/…` (or an
explicit `@valueDatcat`) — bounded-core + open-tail, one level down. **The qualifier rides through
inverse generation** (§Symmetry): inverting `meronym/part` → `holonym/part`; `synonym/approximate`
stays symmetric. **Canonicalization:** a relation that reduces to (core kind, known qualifier) is
stored in the qualified form (with a warning if authored as a bare `Other` URI); `Other` is reserved
for the genuinely-non-refining tail.

## `see_also` is orthogonal: a redirect, not the bottom of this ladder

ADR-0003 described `Entry.see_also` as "the generic 'related, no specific relation' pointer beneath
the typed relations." The code says otherwise, and this ADR corrects it: `see_also` (`@see`) is a
**lookup redirect / alias** — `find_entry` *follows* it (bounded by a max-redirect count, recording
`directed_from`) and returns the **target** entry in place of this one (`color → see colour`). It is
**substitutive, not additive**, and makes **no claim about meaning**.

So `<semantic>` does **not** subsume `see_also` and is not subsumed by it — they are **orthogonal
axes**. You cannot collapse one into the other: following a `synonym` link as a redirect would be
wrong (*big* must not redirect to *large*), and a redirect asserts no relation. `see_also` stays as
the redirect; the wire name `@see` is a poor fit for "redirect" (reads like a soft "compare") — a
rename is flagged but deferred (public-schema breaking change; would ride this bump).

## Value identity: `@kind` attribute (leaf pointer), datcat cascade

The relation type is a **`@kind` *attribute***, not a named-element alias like `<usage>`'s
`<socioCultural>`. The deciding principle, already baked into ADR-0003: **named elements model a
*container* of co-occurring sub-axes** (a sense has socioCultural *and* domain *and* geographic at
once); **a leaf *pointer* carries exactly one type** → an attribute. `<semantic>` is a leaf pointer
like `<lexical>`, so `@kind` keeps the twins consistent. An **XSD `enumeration` on `@kind`** delivers
both validation and editor autocomplete, so named elements are not needed to get that richness.

Value identity then mirrors `<lexical>` exactly:

- the six core `kind`s resolve to their LexInfo URIs (`lexinfo:synonym`, `lexinfo:antonym`,
  `lexinfo:hypernym`, `lexinfo:hyponym`, `lexinfo:holonymTerm`, `lexinfo:meronymTerm`) via odict's
  permanent **well-known-values registry** — bare `<semantic kind="synonym">` is the complete,
  ergonomic canonical form, no URI authored;
- the **`Other` open tail** is pinned by an optional **`@valueDatcat`** (must-not-drop);
- the **same resolution cascade** as ADR-0003 `<usage>`: explicit `@valueDatcat` → reserved container
  default (additive later) → odict well-known registry;
- the LexInfo version carried by the document's **edition** (ADR-0000) already covers which individuals
  these names resolve to — **no new pin needed**.

## The variant↔near-synonym boundary, and multi-axis coexistence

The hardest editorial call this axis touches is *same-lexeme spelling variant* vs *distinct-but-
synonymous word*. odict provides **both tools** and does not force the choice (worked through against
real 異字同訓 data — 良い/善い/佳い… and the 暗い / あたたかい thesaurus entries):

- **Same lexeme, different spelling** (暖かい/温かい, 国/國) → `<lexical kind="variant">`. A per-kanji
  *meaning* shade is a **sense** distinction → sense-scope the variant (the gloss lives in the sense's
  `<definition>`); a *spelling-convention* hint (暖 = whole-body, 温 = part/object) is a `<note>` on
  the form (ADR-0003). **A variant never carries its own `<definition>`** — if it needs a standalone
  meaning, that is the signal to **promote** it to its own sense or Entry.
- **Different lexeme** (温暖, ほかほか — genuinely other words) → its **own Entry + `<semantic>`**.

**Multi-axis coexistence.** A single pair can relate on *both* axes (薄暗い is *derived from* 暗い
**and** a near-synonym of it). They are orthogonal and non-redundant: synonymy is not derivable from
derivation (暗がり is a noun; 手暗がり is a specialized phenomenon). The rule: **record the axis the
*source* asserts, and do not infer one axis from the other.** A thesaurus asserts meaning → `<semantic>`
(must-not-drop the asserted synonymy); a morphological source asserts word-formation →
`<lexical kind="derivation">`; if you have both, both are recorded.

## No synset / `LexicalConcept` layer (intentional non-goal)

A thesaurus like 類語例解辞典 is *onomasiological* (concept → words); WordNet/OntoLex model that with a
`LexicalConcept`/synset node that senses *lexicalize* and on which relations are stated once. odict is
**semasiological** (word → meanings) and deliberately stays so: it **approximates the synset with the
mutual `<semantic kind="synonym">` mesh** rather than minting a concept node. Reasons: source data is
word-organized (synsets would have to be synthesized, lossily); a concept inventory is an ontology-
curation burden that cuts against the low-maintenance priority; and the mesh recovers the same client
views (the comparative 使い分け prose decomposes into per-entry `<definition>`s, with its irreducible
relational residue living in a `<note>`). Because we borrow OntoLex *vocabulary* (not its RDF data
model — the ADR-0002/0003 discipline), a `LexicalConcept` node remains a **clean additive future axis**
if ever wanted — an intentional non-goal now, not a closed door.

## Considered options

- **Sense-granular relation targets** (`EntryRef#sense`) — rejected: no source data supports it, odict
  has no sense-addressing scheme, and it breaks symmetry with `<lexical>`. Source-sense-specific via
  placement; target stays entry-coarse.
- **Fold semantic relations into `<lexical>`** (one element, `kind="synonym"`) — rejected: conflates
  `LexicalRelation` and `SenseRelation`, two distinct OntoLex axes. Separate element.
- **Named-element aliases** (`<synonym>`, `<hypernym>`, … like `<usage>`) — rejected: named elements
  are for *containers* of co-occurring sub-axes; `<semantic>` is a leaf *pointer* with one type → a
  `@kind` attribute (XSD-enumerable), consistent with `<lexical>`.
- **A `related` enum value** — rejected: the generic case is *absence* of `@kind` (`None` =
  `relatedTerm`), mirroring `<lexical>`; a `related` value would be a redundant second spelling of
  `None`.
- **Fine-grained meronym variants as core `kind`s** (part/member/substance) — rejected: re-creates
  fineness the coarse-`kind` principle removes; they are `kind="meronym"` + `@qualifier`.
- **Naming the element `<related>`** — rejected: vague (reads as a fuzzy sibling of `<usage>` to anyone
  not reading the spec). `<semantic>` names the OntoLex `SenseRelation` axis, pairs symmetrically with
  `<lexical>`, and makes the four sense-child axes a self-documenting set
  (`<morphology>`/`<usage>`/`<lexical>`/`<semantic>`).
- **Dumping refinements (`approximateSynonym`, `partMeronym`, …) into the `Other` tail** — rejected:
  opaque to a client that knows only the core kinds, and breaks faceting. `@qualifier` keeps the coarse
  `kind` legible (graceful degradation) while the `(kind, qualifier)`→URI registry recomposes the exact
  LexInfo atom. The tail is reserved for non-refining relations (`pertainsTo`, `collocation`).
- **Canonical *down* (broadening generated)** — rejected: storing the broadening edge on the leaf makes
  a new specific entry self-contained (no edit to the broad entry); the down-link's lemma-anchor logic
  (ADR-0003) doesn't transfer to pervasive, bidirectional hypernymy.
- **Treating `see_also` as the untyped bottom of the semantic ladder** (ADR-0003's framing) — rejected:
  the code makes it a *redirect* (substitutive), orthogonal to the additive `<semantic>`. Corrected.
- **Promoting same-lexeme spelling variants to their own Entries** — rejected: fragments one lexeme,
  duplicates definitions, and re-introduces the entry-per-form sprawl ADR-0003 rejected. Variants stay
  `<lexical>`; promotion is the tool only at the *different-lexeme* boundary.
- **Adding a `<definition>` to a variant form** — rejected: a form needing a standalone meaning is, by
  that fact, a sense (sense-scope it) or a word (promote it). Forms carry annotations (`<note>`,
  `<example>`, `<usage>`, `<morphology>`), never a gloss.
- **A `LexicalConcept`/synset layer** — rejected for now: ontology-curation burden, no source data;
  the synonym mesh approximates it and it remains a clean additive future axis.

## Consequences

- **Hard, recompile-only migration / major version bump.** `Sense` gains `semantic: Vec<SenseRelation>`,
  a new `SenseRelationKind` enum, and an optional `@qualifier` (shared with `<lexical>`) —
  rkyv-layout-affecting. `is_compatible` refuses old archives;
  `.odict` files recompile from source. Identical mechanism to ADR-0001/0002/0003, and rides their
  bump. `see_also` is unchanged on the wire (only re-documented).
- **One mapping table, reused again.** The same source-token → slot table now also routes wiktextract
  `synonyms`/`antonyms`/`hypernyms`/`hyponyms`/`holonyms`/`meronyms` → `<semantic>` `kind`s (and
  `related`/`coordinate_terms` → no-`kind`); unambiguous mappings only, the tail falls through. A
  relation given at *entry* level un-disambiguated (wiktextract sometimes does this) is a migration-
  report case, not a silent smear across senses.
- **Library as the single contract.** One semantic-relation resolver: `@kind`→LexInfo-URI lookup, the
  `@valueDatcat` cascade, generated symmetric/inverse back-references, the forgiving-direction
  reconciliation, and the virtual-inverse-for-absent-targets rule all live in the library; clients
  neither parse strings nor compute inverses.
- **New work unlocked:** typed semantic navigation (synonym/antonym/hypernym walks), thesaurus-style
  rendering over the synonym mesh, and OntoLex `vartrans` export.

## Future: Axis 4 — cross-language etymology relations (`Etymology` → typed)

Deferred to its own pass, deliberately: cross-language **etymological provenance** (Beijing ← 北京;
loanword/cognate origins; the Beijing/Peking romanization-convention distinction) is a *different*
axis — OntoLex's **etymology module** + LexInfo's `etymologicalRoot`/cognate/borrowing relations — and
lives on **`Etymology`**, not `Sense`. odict's `Etymology` carries no typed cross-reference today. It
has **no dependency** on this axis: cross-language *equivalence* is already `Translation`, so
`<semantic>` stays within-language. Its own grill + ADR (0005), same way this axis was deferred at the
end of ADR-0003.
