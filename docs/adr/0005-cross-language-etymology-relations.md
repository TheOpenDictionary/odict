---
status: proposed
---

# Etymology relations: typed `<etymon>` provenance on `<ety>`, grounded in OntoLex lemonEty + a wiktextract-sourced typology

## Decision

Continue ADR-0002/0003/0004's "one container per annotation axis, each governed by the standard that
owns it" architecture into the **fourth** lexicographic axis: **etymological provenance and kinship**
between a word and the source/sibling/ancestor words it descends from or relates to historically
(borrowing, inheritance, cognate, calque, doublet, …). odict's `Etymology` (`<ety>`) carried this only
as free-text `@description`; this ADR adds a typed, queryable provenance layer on `<ety>`, grounded in
**OntoLex's etymology module (lemonEty)** for structure — with the relation *typology* sourced from
wiktextract's template set and valued largely by **odict-owned URIs**, because no datcat registry
defines these relations (see "The standards gap").

```xml
<ety description="From Classical Persian تاجیک (tājīk, &quot;non-Turk&quot;), (ultimately) from
                  Middle Persian tʾcyk' (tāzīg, &quot;Arab&quot;). … folk etymology … but this is false.">
  <etymon kind="borrowing" bcp47="fa-Arab" term="تاجیک">
    <transliteration bcp47="fa-Latn" value="tājīk"/>
    <translation lang="en" value="non-Turk (of Central Asia)"/>
  </etymon>
  <etymon kind="borrowing" bcp47="pal" term="tʾcyk'">
    <transliteration bcp47="pal-Latn" value="tāzīg"/>
    <translation lang="en" value="Arab"/>
  </etymon>
</ety>
```

New `Etymology.etymons: Vec<Etymon>` and `Etymology.descendants: Vec<Descendant>` fields and a new
`EtymonKind` enum. `Etymon` is the **third structural twin** of ADR-0003's `<lexical>` and ADR-0004's
`<semantic>` (a `kind` + a target), but extended in two ways forced by its nature (below), because it is
a **third, distinct OntoLex axis**.

## The structural catch: cross-language, externally-targeted, mostly-virtual inverse

ADR-0003/0004 gave `<lexical>` and `<semantic>` **no `bcp47`** (they are within-language) and an
**`EntryRef` target** (resolves in-dict). Etymology flips both, because the source word is *usually not
an entry in this dictionary and usually not even in this language* (北京 is Mandarin; *sombrero* is
Spanish; `*asonpu` is reconstructed Proto-Japonic — no entry anywhere). Three consequences:

- **The target carries language identity.** `<etymon>` is the **one relation that carries `@bcp47`** —
  the source/sibling language. ADR-0003 predicted exactly this: "cross-language romanization is
  etymology … so the `bcp47` moves *here*."
- **The target is an external literal, not an `EntryRef`.** `<etymon>` stores a `(bcp47, term)` literal
  (the source word in its native script). The library **opportunistically resolves** it to an in-dict
  `Entry` when one exists (e.g. the within-language ちゃう ← してしまう, where してしまう *is* an entry),
  but **absent is the default**, not the exception. This is the `Sense.lemma`-persists-when-absent
  carve-out (ADR-0003), inverted in frequency.
- **The inverse is mostly virtual.** The downward direction ("words borrowed *from* Arabic") is a
  generated reverse index over in-dict entries; since sources are usually external, it is usually
  *uncomputable*, and the stored forward edge is all there is. (The narrow exception is `<descendant>`,
  below.)

Because the target is external with no entry to read detail from, `<etymon>` is a small **container**
(not a self-closing leaf): it carries its own repeatable `<transliteration>` (the source term rendered
in another script) and `<translation>` glosses — the ADR-0004 "detail lives on the linked node"
principle, *inverted*: there is no node, so the link holds it. A source word needing a *full* sense
(pos, definitions) is the signal to promote it to its own Entry and resolve to it, not to fatten the
link.

## A third leaf-pointer twin: three OntoLex axes, never folded

| Element | OntoLex class | Relates | Carries `bcp47`? | Target |
|---|---|---|---|---|
| `<lexical>` (ADR-0003) | `vartrans:LexicalRelation` | same lexeme by **form** | no | `EntryRef` |
| `<semantic>` (ADR-0004) | `vartrans:SenseRelation` | different lexemes by **meaning** | no | `EntryRef` |
| `<etymon>` (this ADR) | lemonEty `EtyLink` / `Etymon` | words by **historical provenance/kinship** | **yes** | external `(bcp47, term)` |

`<etymon>` is the flattened form of a lemonEty `EtyLink` (`etySource` = this word, `etyTarget` = the
etymon, `etyLinkType` = `@kind`) — the same "borrow the vocabulary/structure-concept, not the RDF
reification" discipline used for `<semantic>` vs OntoLex `vartrans`. It stays a separate element from its
twins even though the Rust structs look alike: folding it in would conflate three axes the standard
separates and would put a within-language form/meaning name on a cross-language provenance link.

## The standards gap: structure from lemonEty, typology from wiktextract, values from odict

Verified against the live specs (not asserted from memory — the recurring discipline):

- **LexInfo 3.0** has exactly **two** etymology terms, *neither* a provenance relation:
  `etymologicalRoot` (`subPropertyOf vartrans:lexicalRel` — a within-*word* root morpheme) and
  `etymology` (`subPropertyOf skos:definition` — i.e. free text, = odict's existing `@description`).
  There is **no** `cognate`/`borrowedFrom`/`inheritedFrom`/`derivedFrom`/`calque`.
- **lemonEty** (`http://lari-datasets.ilc.cnr.it/lemonEty#`, v0.1.0) is a *reified-link graph model*:
  `Etymology → hasEtyLink → EtyLink` (`etySource`/`etyTarget`), plus `Etymon`/`Cognate` classes and an
  `etyLinkType` *slot* — but it defines **no values** for `etyLinkType` (no `Borrowing`/`Inheritance`
  individuals). It owns the *structure*, not the *typology*.

So, unlike Axes 1–3 (UD features, TEI Lex-0 `<usg>` types, LexInfo relation individuals all handed us
a ready typology), **no standard supplies the provenance typology**. The de-facto authority is
**Wiktionary's etymology template set**, which is also exactly the shape of the source data:

| `kind` | wiktextract | symmetry | value identity |
|---|---|---|---|
| *(omitted)* — generic "from / derived" | `der` | directional | odict-owned URI |
| `inheritance` | `inh` | directional | odict-owned URI |
| `borrowing` | `bor` | directional | odict-owned URI |
| `cognate` | `cog` | **symmetric** | lemonEty `cognate` |
| `calque` | `cal`/`clq` | directional | odict-owned URI |
| `doublet` | `dbt`/`doublet` | **symmetric** | odict-owned URI |

- **`kind` is optional; omitted = the generic "derived from / from (mechanism unspecified)" floor**
  (≈ wiktextract `der`), mirroring ADR-0004's omitted-`@kind` = `relatedTerm`. One construct, optional
  specificity — not a tiered hierarchy.
- **Refinements of a core kind go to `@qualifier`, not the tail** (the shared attribute added to
  `<lexical>`/`<semantic>` in ADR-0004 — a learned borrowing genuinely *is a* borrowing, so the coarse
  kind must stay legible): `kind="borrowing" qualifier="learned|semi-learned|orthographic|adapted|
  unadapted|phono-semantic"` (`lbor`/`slbor`/`obor`/`abor`/`ubor`/`psm`); `kind="calque"
  qualifier="partial"` (`pcal`). Same payoffs as ADR-0004 — graceful degradation (a client knowing only
  `borrowing` treats `borrowing/learned` *as* a borrowing) and faceting ("all borrowings" matches every
  sub-type). The one divergence: ADR-0004 resolves `(kind, qualifier)` to a precise LexInfo atom;
  etymology has none, so the pair resolves to an **odict-owned URI** (`…/datcat/ety/learned-borrowing`).
- **`Other(String)` open tail** — reserved for relations that are **not** a refinement of any core kind
  (must-not-drop, pinned by `@valueDatcat`): `semantic loan` (`sl` — borrows *meaning, not form*, so not
  a `borrowing` sub-type), `back-formation` (a derivation mechanism; the generic `der` floor is *omitted*
  `@kind`, which cannot be qualified), `root` (LexInfo's within-word `etymologicalRoot`), …
- **Value identity diverges from prior axes.** No datcat registry defines these, so the core resolves to
  **odict-owned well-known URIs** (`https://odict.org/datcat/ety/…`), cross-walking only `cognate` →
  lemonEty `cognate` and tail `root` → LexInfo `etymologicalRoot`. Same resolution cascade as
  ADR-0003/0004 (`@valueDatcat` element attr > container default > odict registry), and `@qualifier`
  rides the `(kind, qualifier)`→URI registry exactly as in ADR-0004.
- **"Cross-language" is too narrow a framing.** `doublet` and same-language `cognate` are *within*-
  language etymological kinship. The unifying definition is **provenance/kinship**, not "cross-language";
  `@bcp47` is the source/sibling language, which usually but not always differs from the headword's.

## `borrowing` means *form*-import: the `@qualifier`-vs-tail boundary

**`kind="borrowing"` means the foreign *form* (lexeme) was imported — a loanword** (= wiktextract
`bor`). This definition is load-bearing for the `@qualifier`/tail partition, so it is stated explicitly.
The discriminator for whether a "loan-family" relation is a *refinement* of `borrowing` (→ `@qualifier`)
or a distinct relation (→ `Other` tail) is a single question: **was the foreign form imported?**

This follows from the `@qualifier` graceful-degradation invariant (ADR-0004): degrading a qualified
relation to its coarse `kind` must be *over-broad but never wrong*. A `borrowing/learned` degraded to
`borrowing` is still a loanword — fine. But a **semantic loan** imports *no form*: the word is native
and pre-existing, and merely acquires a new *meaning* under foreign influence (German *realisieren*
gaining English *realize*'s "become aware"; a native "mouse" word gaining the "computer device" sense).
Degrading `borrowing/semantic` → `borrowing` would assert **the native word is a loanword** — a category
error, not an over-broad truth. So `semantic loan` fails the IS-A test and is a **tail** relation, not a
qualifier. wiktextract agrees structurally: `bor`/`cal`/`sl`/`psm` are **peer** templates, not `bor` +
sub-types.

The same test cleanly classifies the neighbours:

| relation | foreign form imported? | placement |
|---|---|---|
| `lbor`/`slbor`/`obor`/`abor`/`ubor` (learned/…/unadapted borrowing) | yes (differ in *how* adapted) | `borrowing` + `@qualifier` |
| `psm` (phono-semantic matching, e.g. 可口可乐 ← Coca-Cola) | yes (form imported; characters chosen for sound+meaning fit) | `borrowing` + `qualifier="phono-semantic"` |
| `cal`/`pcal` (calque "gratte-ciel" ← "skyscraper") | **no** (morphemes *translated* with native words) | own core `kind="calque"` (+ `qualifier="partial"`) |
| `sl` (semantic loan) | **no** (native form, borrowed *meaning* only) | `Other` tail |

**Open question (deferred, flagged for review).** A semantic loan is really the provenance of a
*specific borrowed sense*, not of the word's form — which hints that **`<etymon>` may eventually belong
on `<sense>` as well as `<ety>`** (a sense-level provenance link for the borrowed-meaning case). This
ADR deliberately keeps `<etymon>` at `<ety>`-level and leaves `semantic loan` in the tail; promoting a
sense-scoped `<etymon>` is a clean additive future axis, not a closed door. Reviewers' input welcome on
whether the sense-level case is common enough to warrant it.

## Direction, symmetry, and the `<descendant>` restriction

**Canonical = upward/backward: store the edge on the borrower/descendant, pointing back to the
source/ancestor.** Three reasons converge, more strongly than in ADR-0004: (1) authoring ergonomics —
adding a borrowed word is a self-contained addition that never touches the source (the low-maintenance
priority); (2) the source usually *cannot* hold the edge (it is external); (3) it matches the source
data (wiktextract templates are authored on the descendant, pointing up). Symmetric `cognate`/`doublet`
are stored once; the mirror is generated when the sibling is in-dict. Forgiving-direction
reconciliation as in ADR-0004 (though wrong-direction authoring is rarer — "where did my word come
from" is unambiguous).

The inverse (descendant) direction is a **generated reverse index over in-dict entries only**, hence
usually virtual. The one exception is `<descendant>`, governed by a single rule: **store the inverse
direction only when it cannot be generated.**

- **Same-language descendant ⇒ same dictionary ⇒ generated** from the reverse index. Never stored.
- **Cross-language descendant ⇒ (proxy for) cross-dictionary ⇒ ungeneratable** (odict has no
  inter-dictionary linking mechanism) ⇒ stored as `<descendant>`. Cross-language is a deliberate proxy
  for cross-dictionary; the rare same-language-different-dictionary case falls through to prose.

`<descendant>` mirrors `<etymon>`'s shape (directional `kind` read inversely, `@bcp47`, `term`,
`<transliteration>`/`<translation>`), carries only directional kinds, is **supplementary and
source-populated** (wiktextract's `descendants` field), never required authoring, and degrades to a
cache if inter-dictionary linking is ever added.

## The boundary with `<lexical>`: diachronic provenance vs synchronic form

`<etymon>` (diachronic) and `<lexical>` (synchronic word-formation) both touch "where a word comes
from," and the source prose mixes them ("Borrowed from Spanish *sombrero*" vs "From 上腕 + 骨"). A
relation belongs to `<etymon>` iff a **two-part test** holds:

1. it yields a **new lexeme/entry** (not a mere inflection or form), **and**
2. it is **not reducible to a pure form-relation**.

- A within-language contraction/grammaticalization (ちゃう ← してしまう) is `<etymon>`: a new lexicalized
  auxiliary, and the phonological fusion of a phrase is not a clean form-pointer. (Note the source is
  in-dict and same-language — `<etymon>` spans both external and in-dict targets.)
- A transparent compound (上腕骨 = 上腕 + 骨) is `<lexical kind="compound">`: it passes (1) but **fails
  (2)** — it *is* cleanly form-reducible to two `compound` pointers.

Migration reads this off the *template name*: `bor`/`inh`/`der`/`cog`/`cal`/`dbt` → `<etymon>`;
`com`/`af`/`suf`/`pre`/`blend` → `<lexical>`. The crossover case is a *cross-language* derivation that is
also morphological (English *biology* ← Greek βίος + λόγος): foreign source ⇒ `<etymon kind="der">`,
distinguished from `<lexical>` only by source language.

## Sino-xenic strata: era on the source tag, stratum as a datcat, addressing by id

Japanese (and Korean/Vietnamese) imported Sino vocabulary in distinct historical layers whose readings
reflect the import era (go-on 呉音, kan-on 漢音, tō-on 唐音, kan'yō-on 慣用音). This must be representable
and addressable. Three pieces, on three axes:

- **Era → the source `@bcp47` as a historical *stage*** — Old Chinese `och`, Late Middle Chinese `ltc`,
  Literary Chinese `lzh` (and `ojp`/`jpx-pro` for the native chain). Distinguishable by subtag (ADR-0001
  "filter by subtag membership"); wiktextract's stage codes migrate directly.
- **Stratum name → a datcat-valued classification on `<ety>`, *not* a `bcp47` subtag.** IANA registers
  romanization *variants* (`pinyin`, `wadegile`, `hepburn`, `jyutping`, `tailo`, …) — so
  `<transliteration>` conventions use *registered* subtags — but registers **no reading strata**.
  Encoding go-on/kan-on/… as private-use subtags would require per-language tag tables (including
  extinct stages) — rejected. Instead the stratum is a **small fixed concept vocabulary** valued by the
  same datcat cascade as usage/relation/etymon kinds: **one global concept registry, a
  language-independent slot**, no per-language tables. It attaches at `<ety>` level because each import
  stratum *is* its own `<ety>` (the origin-grouping unit); era (`<etymon>` source stage) and stratum
  (`<ety>` datcat) stay complementary and co-located.
- **Addressability → `EntryRef#<id>` against the `<ety>` `@id`.** A stratum is anchorable today via
  `<ety>` `@id`; *targeting* it needs a fragment-addressing scheme. That scheme is **cross-axis** (a
  compound 銀行 picking out 行's kan-on reading wants it from `<lexical>` too) and is folded into ADR-0004
  rather than minted here.

## The romanization three-way split (Beijing vs Peking)

Three distinct things, three placements: (1) *transcribing* the source 北京 — Pinyin `Běijīng` vs
Wade-Giles `Pei-ching` — is `<pronunciation>` notation on the **Chinese** entry (ADR-0001); (2) the
English headword *borrowed from* 北京 is `<etymon kind="borrowing" bcp47="cmn" term="北京">`; (3) the
*convention the borrowing came through* (Pinyin "Beijing" vs postal "Peking") rides the etymon's
`<transliteration>` notation subtag. "Beijing" and "Peking" are thus **two English entries, each a
borrowing of the same source term, distinguished by the transliteration convention** — not a new kind,
not a `<lexical variant>` between them. Descendants inherit the same mechanism ("Peking Duck", never
"Beijing Duck", is the lexicalized postal-romanization descendant).

## Two layers: typed index + authoritative prose

The typed `<etymon>` layer is a deliberately **incomplete index** of *unambiguous, asserted* provenance
(the navigable/searchable/exportable cases) — **not** a complete representation of the etymological
narrative. The prose `@description` remains the **authoritative full account**: hedges ("ultimately"),
nested asides ("akin to"), and especially **negated** provenance ("folk etymology … but this is false")
live there and are **never promoted to a typed link** (which would assert a falsehood as data). This is
precisely wiktextract's own two-layer model (`etymology_templates` + `etymology_text`). `@kind` comes
from the structured *template*, not from parsing ambiguous prose ("from" hides borrowing-vs-inheritance)
— making the index *more* precise than the narrative, not less.

`@description` stays a flat attribute here. Its promotion to a rich/interlinear content model (mixed
prose + inline links, motivated by the same wiktextract data) is a **format-wide concern** that applies
equally to definitions, examples, and notes — deferred to its own ADR. When it lands, the inline
mentions are *display anchors*, not the data of record; the typed index stays the queryable source of
truth.

## Worked example: a Semitic root dictionary (validation)

Validated against a comparative Semitic root dictionary (the root √byt "house"). The root-and-pattern
tradition decomposes with **no new structure** — the root is a *family hub* and each derivative is its
own entry:

```xml
<!-- Root √byt: the family hub. Members are separate entries; the family is the generated reverse
     index over their back-links. A bare root has no natural UPOS — it carries the shared etymology
     and (optionally) a family gloss, not a real definitional sense. -->
<entry term="ب ي ت">
  <ety description="Etymology unclear; cf. tent → dwelling, perh. rel. بات to pass the night …">
    <etymon kind="inheritance" bcp47="sem-Latn-x-gl-semi1276" term="*bayt-">
      <transliteration bcp47="sem-Latn" value="*bayt-"/>
    </etymon>
    <etymon kind="cognate" bcp47="hbo" term="בַּיִת"/>        <!-- Hebrew (Semitic) -->
    <etymon kind="cognate" bcp47="egy" term="ⲡⲣ">            <!-- Egyptian (Afro-Asiatic) -->
      <transliteration bcp47="egy-Latn" value="bt"/>
    </etymon>
  </ety>
</entry>

<!-- bayt: a distinct NOUN lexeme derived from the root, with its OWN sense -->
<entry term="بيت">
  <ety>
    <sense>
      <definition value="house; chamber; apartment"/>
      <morphology pos="noun">
        <xpos scheme=""></xpos>
        <gender>Masc</gender>
        <number>Sing</number>
      </morphology>
      <lexical kind="derivation" term="ب ي ت"/>          <!-- → the root (canonical per ADR-0003) -->
      <lexical kind="inflection" term="بيوت"/>            <!-- broken plural: gloss-less → stays inline -->
      <semantic kind="synonym" term="دار">
        <note value="properly a tent, having more than one pole"/>
      </semantic>
    </sense>
  </ety>
</entry>

<!-- bāt: a distinct VERB lexeme from the same root — its own sense, and the wazn in xpos -->
<entry term="بات">
  <ety>
    <sense>
      <definition value="to pass the night; to arrive"/>
      <morphology pos="VERB">
        <xpos scheme="https://odict.org/schemes/morphology/ar/verb-form/v1">I</xpos>   <!-- wazn/measure: Form I -->
      </morphology>
      <lexical kind="derivation" term="ب ي ت"/>
    </sense>
  </ety>
</entry>
```

Commentary:

- **Root headword → `Entry` (a hub).** The root is the lemma in a root-organized dictionary, but a bare
  root has no natural UPOS (`X`/other, or a convention); it carries the shared etymology, and its
  *family* is the **generated reverse index** over the derivatives' back-links — not authored on it.
- **Derivatives → `<lexical>`, not `<etymon>`** — synchronic root-and-pattern morphology is
  *form-reducible* (root + wazn), failing the diachronic test. Relation *type* and *placement* are
  separate, decided by the gloss-less rule (ADR-0003/0004): a derivative needing its **own definition**
  (bayt "house" vs بات "to pass the night" — different POS *and* meaning, hence `derivation`, never
  `inflection`) **promotes to its own `Entry`**; only gloss-less lightweight forms (the broken plural
  بيوت) stay **inline**. Co-radicals are thus separate entries — *stored linked, rendered as a grouped
  family* (same store-flat/render-grouped pattern as cognate clades and Sino-xenic strata; no UI
  fragmentation, since √byt is an abstract morpheme, not a lexeme).
- **Root vs pattern are two axes.** The **wazn/measure** (Form I–X) is a language-specific class →
  **`xpos`** (no universal UD/UniMorph feature for it; both encode only inflection). Value = the
  scholarly/Wiktionary Roman numeral; scheme = odict-owned (the standards-gap the xpos design covers);
  a second `<xpos scheme="…/ar-root-class">` can carry root-weakness (hollow/أجوف) separately. The
  **root** is the `<lexical>` derivation *target*, *not* `xpos` and *not* a morphology feature.
- **Proto-Sem. reconstruction → `<etymon kind="inheritance">`**, source tagged via ADR-0001's
  private-use disambiguator with **Glottolog preferred**: `sem-Latn-x-gl-semi1276` (Glottolog
  `semi1276`; a family node *is* the proto-language for tagging, and `sem` keeps it filterable as
  Semitic). Glottocodes are a fixed **8 characters**, so they ride the subtag verbatim. Wikidata is the
  fallback when Glottolog has no node, e.g. `sem-Latn-x-wd-q<base36>` — Wikidata ids overflow the 8-char
  ceiling (`Q1658554` → 9 chars with the sigil), so they are **always** base36-encoded by
  `encode_wikidata` (`Bcp47::with_wikidata`), never written raw. The `*` (reconstructed) is derivable
  from the proto-languoid source tag + a display convention; no flag needed.
- **Sem. / Afro-Asiatic cognates → `<etymon kind="cognate">`.** Clade grouping (Semitic vs
  Afro-Asiatic) is **derived** from source `bcp47` + a language genealogy, not stored — the nested-topology
  concern left to the derived/rich layer.
- **"Etymology unclear … cf. … perh. rel. …" → prose `@description`** (two-layer model): only the
  accepted provenance is typed; the scholarly debate is never forced into a false typed assertion.
- **Bibl. → the deferred OntoLex-FrAC citation axis.**

**Caveat (so the homograph semantics aren't corrupted): `<ety>` is an origin-grouping unit — distinct
lexemes/homographs under one headword — *not* an etymological hypothesis.** Competing accounts of *one*
lexeme's origin are prose now; structured, attributed competing hypotheses (a hypothesis = a set of
etymons + who proposed it) are coupled to the deferred FrAC citation axis and added there, *not* by
multiplying `<ety>` blocks. Per-*sense* divergent etymologies remain the flagged sense-level `<etymon>`
open question.

## Value identity

Version pinning is the document's **edition** (ADR-0000); the entries below are standard-version
contracts it carries:

- **lemonety 0.1.0** — covers the `cognate` cross-walk and the `Etymon`/`EtyLink` export mapping.
  (early research ontology; a future bump rides a future edition.)
- **LexInfo (ADR-0003)** — already covers tail `root` → `etymologicalRoot`.
- **odict-owned datcats** (`…/datcat/ety/…`, `…/datcat/stratum/…`) are pinned by the edition itself —
  no separate attribute.
- Resolution cascade identical to ADR-0003/0004: `@valueDatcat` element attr > reserved container
  default > odict well-known registry.

## Considered options

- **No typed layer; etymology as (rich) prose only** ("Path Z") — rejected: discards wiktextract's clean
  structured templates and yields no provenance navigation/export until the rich-content ADR ships. The
  typed *index* earns its keep now (source-language search, OntoLex/lemonEty export).
- **Unified mixed-content `<ety>`** (TEI `<etym>` model — links inline in prose) — rejected for now:
  introduces odict's first rich-content model on one element, breaks the clean rkyv/JSON record shape,
  and fuses the queryable layer with the prose fallback the prior axes keep parallel. Deferred to a
  format-wide rich-content ADR.
- **`EntryRef` target with an external fallback** — rejected: external is the *common* case, not the
  fallback. The literal `(bcp47, term)` is primary; in-dict resolution is an opportunistic library
  service, not a second target type.
- **Borrowing/inheritance/cognate from LexInfo** — impossible: LexInfo defines none of them (only
  `etymologicalRoot` + a free-text `etymology`). Typology sourced from wiktextract, valued by odict.
- **Adopting lemonEty's reified `EtyLink` chain wholesale** — rejected: same "vocabulary not RDF data
  model" discipline as `<semantic>`. `<etymon>` is the flattened edge; chains are an ordered flat list,
  not nested links.
- **`derivation` as a named core value** — rejected: it is the *generic* (omitted) floor (≈ `der`),
  mirroring ADR-0004's `None` = `relatedTerm`.
- **Stratum as a `bcp47` private-use subtag** — rejected: requires per-language tag tables (incl.
  extinct stages). Modeled as a global datcat concept instead.
- **A first-class downward `<descendant>` for all descendants** — rejected: duplicates the upward axis
  for in-dict descendants the inverse index already generates. Restricted to cross-language
  (ungeneratable) descendants only.
- **Folding etymology into `<lexical>`** (compounds and borrowings as one element) — rejected: conflates
  the synchronic form axis with the diachronic provenance axis. The two-part test draws the line.

## Consequences

- **Hard, recompile-only migration / major version bump.** `Etymology` gains `etymons` and
  `descendants`, a new `EtymonKind` enum (+ `Other` tail), the shared optional `@qualifier` (the same
  attribute ADR-0004 added to `<lexical>`/`<semantic>`), and an optional `stratum` — rkyv-layout-
  affecting. `is_compatible` refuses old archives; `.odict` files recompile from source. Rides the
  single ADR-0001–0004 bump. `@description` is unchanged on the wire (gains typed siblings only).
- **One mapping table, extended again.** `etymology_templates` → `<etymon>` `kind`s; template lang codes
  → source `@bcp47` stages; `descendants` → `<descendant>` (cross-language only); within-language
  `com`/`af`/`blend` → `<lexical>` (Axis 2); `etymology_text` → `@description`. **Conservative fidelity:**
  never fabricate a typed link for an etymon the source marks false/folk/uncertain — it stays in prose.
- **Library as the single contract.** One etymology resolver: `@kind` → URI lookup, the `@valueDatcat`
  cascade, opportunistic `(bcp47, term)` → entry resolution, generated/virtual inverses, the
  cross-language `<descendant>` rule, and forgiving-direction reconciliation all live in the library.
- **New work unlocked:** typed provenance navigation, source-language search ("all Arabic-derived
  words"), and OntoLex/lemonEty etymology export.

## Cross-cutting fallout (drivers for other ADRs)

This axis surfaces three concerns larger than itself; each is recorded here as a *driver* and resolved
elsewhere:

1. **Node-reference / fragment-addressing scheme → its own ADR** (non-blocking; `<etymon>` works today
   at `<ety>`-level via existing `@id`). A cross-axis reference grammar (`term#id` minimal, with a
   reserved `ns://id` URI-style for future namespacing) that `<semantic>`/`<lexical>`/`<etymon>` all
   target, anchored on any `@id`-bearing node (`<sense>`, `<ety>`). Etymology's Sino-xenic strata are a
   concrete motivating case. Kept separate (not folded into ADR-0004) so the other ADRs can simply
   *refer* to it.
2. **Rich/interlinear content model** for `@description` (and `example`/`definition`/`note` values) — a
   format-wide ADR, so the model is uniform rather than an ad-hoc per-field markup language.
3. **Attestation/citation axis grounded in OntoLex-FrAC** — `Citation` (the bibliographic source of an
   etymological *claim*, a list — "who attested it") and `Attestation` (first textual attestation —
   "first attested in the Kojiki, 712 CE", already in the data). FrAC's `Observable` spans
   senses/forms/lexemes, so it is format-wide; etymology is the sharpest driver. Lands in the
   rich-media ADR or standalone.
