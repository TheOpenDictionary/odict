---
status: proposed
---

# Syntactic valency: a `<valency>` container on `<sense>`, grounded in lemon synsem + LexInfo, marked by UD Case

## Decision

Continue the "one container per annotation axis, each governed by the standard that owns it"
architecture (ADR-0002/0003/0004/0005/0006) into the **syntactic** axis: **what arguments a predicate
requires and how they are marked** — case government ("[with dative]"), adposition government ("rely
*on*", "на + accusative"), and complement type ("[with infinitive]"). odict had no home for this; a
sense now carries a repeatable **`<valency>`** container whose children are the governed arguments,
grounded in **lemon's synsem module** (`Frame`/`synArg`/`marker`/`optional`) for structure and
**LexInfo** for the role/selection vocabulary — with argument markers reusing **UD `Case`** (ADR-0002)
and **`EntryRef`** rather than minting.

```xml
<sense>
  <morphology pos="VERB">…</morphology>              <!-- ADR-0002: grammatical axis (UD) -->
  <definition value="to help"/>
  <valency><object case="Dat"><selection>human</selection></object></valency>   <!-- помогать кому: dative, human -->
</sense>
```

New `Sense.valency: Vec<Valency>`; `Valency { arguments: Vec<ArgumentSlot> }`; an `ArgumentSlot`
named-element enum (the ADR-0003 "known sub-axes → named children" trick, here on syntactic role); an
`Argument` payload; and VerbNet-grounded `Selection` + `ThematicRole` enums.

## Why this is a *syntactic* axis, not a morphological feature

The recurring question — "isn't 'governs the dative' just a feature?" — is answered by the owning
standard for morphology itself. **A morphological feature is a property of the word form that bears
it**: UD defines Case as "case expressed morphologically, i.e. by bound morphemes (affixes)" — "the
noun **is** in the dative." The governed case is realised on the **argument**, not the head: *помогать*
carries no dative morphology, so tagging it `Case=Dat` would assert *the verb is dative* — false. And
UD did not merely omit a government feature, it **explicitly rejected one**: "annotating adposition
valency case in UD treebanks would be superfluous because the same case feature can be found at the
nominal to which the adposition belongs." UD puts government in the **dependency/syntax** layer
(dependent's `Case` + the `case`/`obj`/`obl` relation) — i.e. lemon-synsem / LexInfo territory.

The UD layered-feature escape (`Case[obj]`) does not apply either: layered features (`Number[psor]`,
polypersonal `Person[obj]`) are for **agreement realised by real affixes** on the word form; lexical
government is not agreement (the head never inflects). This is precisely where the **Pausal** precedent
(ADR-0001-mapping) stops: `Pausal=Yes` *is* a real morphological property of the Arabic noun form, so
it correctly took UD's language-specific-feature extension; "governs the dative" is not a property of
the verb's form, so the same move is unavailable. Same principle (reuse the owning standard), opposite
outcome — because the owning standard for *this* phenomenon is lemon/LexInfo, not UD.

*Linguistic grounding:* government (*rectio*) = a head lexically requiring a morphosyntactic form of
its dependent, distinct from agreement (Tesnière 1959; Blake, *Case*, 2001; Corbett, *Agreement*,
2006). Valency/subcategorization = the full argument frame, of which government is one facet (Tesnière
1959; Herbst et al., *A Valency Dictionary of English*, 2004).

## SOTA bounds the scope: government is mainstream, full frames are specialist

Verified against dictionary practice, which draws the scope line:

- **General & learner dictionaries annotate government/complementation** as a core feature — OALD verb
  patterns (`[VN]`, `[V to inf]`, `[V that]`; Wekker 1992), LDOCE grammar codes + bolded governed
  prepositions, COBUILD "pattern grammar" (`V n`, `V for n`); and case languages have marked governed
  case for centuries (German `mit +Dat`, Latin `+abl`, Russian *помогать кому-чему*, Greek LSJ). All of
  this is **marker specification** — no semantic-role linking.
- **Full valency** (typed roles + syn→sem linking + alternations + selectional restrictions) lives only
  in **specialist valency lexicons** (Herbst; VALBU; Czech VALLEX) and **computational lexicons**
  (COMLEX, VerbNet, FrameNet) — never general dictionaries.

So odict models **government** (what dictionaries do, and what our source — wiktextract `+obj` — gives),
and treats **full frames** as a future enrichment gated on ingesting a valency lexicon.

## One breaking change, then additive forever: a container from day one

The design constraint was **no future breaking migration** — do the one breaking change now and reach
full valency by *addition*, never by a leaf→container rewrite. So `<valency>` is a **container from the
start**, even though today it usually holds a single governed object:

- **`<valency>` is repeatable** on the sense — each instance is one valency *pattern*, so alternations
  (dative shift; "rely on" vs "V that") are already expressible (dictionaries list several patterns per
  sense).
- **Arguments are typed children** — so adding roles/links later touches only the argument, never the
  container shape.
- **Nothing structural is deferred.** Roles, markers, `<selection>` (filler type), `@thematic` (thematic
  role), optionality, and alternations all ship now — the axis is **schema-complete in this one change**.
  What remains is *data*: the wiktextract converter cannot fill `@thematic` (its `+obj` gives the
  filler's type, never its role), so that attribute stays empty until a valency lexicon is ingested —
  pure data, no schema change. The leaf→container break that a flat `<government>` element would have
  forced simply never happens.

## Roles: two coarse named children + `@qualifier`, not lemon's terse class names

Applying the ADR-0003 "known sub-axes → named-element children over one open model" trick to syntactic
role — but **cleaved down**, because we already diverge from lemon's RDF (we mark with UD Case, not
lemon's case system) and the terse names (`indirectObject`, `prepositionalObject`) read badly in a spec:

- **Two coarse role elements, `<subject>` and `<object>`**, plus the open tail `<arg role="…">` (short form, mirroring usage's `<usg>`)
  (oblique/adverbial/predicative, added only if a source needs them — additively).
- **Object sub-types go to `@qualifier`** (the ADR-0004 refinement mechanism, reused not minted):
  `direct`/`indirect`. The graceful-degradation invariant holds — an indirect object **is a**n object,
  so degrading `<object qualifier="indirect">` → `<object>` is over-broad but never wrong; a subject is
  **not** an object, so it is a separate coarse role.
- **`prepositional` is not even written** — it is *implied* by the presence of `@adposition` (a governed
  adposition ⇒ a prepositional object). direct/indirect is often derivable from case too, so
  `@qualifier` is usually absent; our `+obj` data yields a bare `<object case="…">` almost always.
- **The precise lemon/LexInfo name is recovered at export** — `object` + `@qualifier="indirect"` →
  `lexinfo:indirectObject`, exactly as `(kind, qualifier)` → LexInfo URI in ADR-0004. Cleaving the spec
  surface loses nothing; the standards mapping stays re-derivable. (We are already a flattened encoding,
  not RDF-faithful — the named-child trick diverged first.)

## Markers reuse UD Case + EntryRef; the marker is lemon's `marker` (case *or* adposition)

lemon's `marker` "should generally either be a semantic property i.e., **case** or another lexical
entry e.g., a **preposition or particle**" — exactly our two flavours, unified:

- **`@case`** — the governed case, reusing the **UD `Case`** values from ADR-0002 (`Dat`/`Gen`/`Ins`/
  `Acc`/`Loc`/`Abl`/…). We reuse the *values*; the *fact of governing* is syntactic (this element), not a
  feature the head bears.
- **`@adposition`** — the governing preposition/particle as an **`EntryRef`** (lemon `marker →
  LexicalEntry`), with the same **opportunistic resolution** as `<etymon>`: store the term, resolve to
  an in-dict entry when one exists (prepositions к/на/*on* are headwords), treat absent as fine (for the
  multiword oddments "one's way").
- **`@clause`** — a small closed vocab for clausal complements (`infinitive`, `that`, …), the third
  marker kind lemon's prose subsumes under complement selection.
- **`@optional`** — lemon's `optional` boolean (default false = obligatory).

Adposition + governed case co-occur ("на + accusative"): `<object adposition="на" case="Acc"/>`.

## Selection: a typed, localizable VerbNet restriction — never freeform

The source's filler glosses ("someone"/"something"/"someone or something") have a *spurious* long tail
(≈400 distinct strings) because they concatenate three things we model **separately**: the preposition
(→ `@adposition`), the clause (→ `@clause`), and the actual filler type. Stripped of those, the genuine
**selectional restriction is a small closed set**, so it is a **typed enum, not freeform text** —
letting a client (e.g. a Fluent-i18n consumer) localize `<selection>human</selection>` to
"someone"/"quelqu'un"/"кого-либо"/"شخصًا" from its own catalogue, the same win the typed morphology model
already gives.

- **`<selection>`** — a repeatable **child element** whose text is a VerbNet selectional-restriction
  value (`human`, `animate`, `concrete`, `location`, `abstract`, `time`, …) + an `Other` slug tail
  (must-not-drop). **Disjunction = multiple `<selection>` children**
  (`<selection>human</selection><selection>concrete</selection>` for "someone/something") — mirroring
  how `<usage>` repeats `<domain>`, so there is **no space-separated attribute to split** (less parsing).
- **Both `<selection>` (filler *type*) and `@thematic` (thematic *role*) are folded in now** — distinct,
  and different cardinality: an argument bears **one** thematic role (theta-criterion → `@thematic`, a
  single attribute) but its filler may satisfy **any of** several types (repeated `<selection>`
  children). `give [Recipient : human]` → `<object thematic="recipient"><selection>human</selection></object>`.
  `@thematic` reuses **VerbNet thematic roles** (`agent`/`patient`/`theme`/`recipient`/`experiencer`/
  `instrument`/`location`/`source`/`goal`/… + `Other`), the same resource as `@selection`. It is named
  `@thematic`, **not `@role`** — the element name (and the open `<arg>` tail's `@role`) already carries
  the *syntactic* role, and one attribute can't mean both (a duplicate-attribute error on `<arg>`) — and
  **not `@semantic`**, which would overload odict's `<semantic>` relation axis (ADR-0004). It lives on
  the **argument**, not the selector (theta-criterion: one role per argument; a disjunctive selection
  must not fragment it). Our source never states the role, so the wiktextract converter leaves
  `@thematic` empty; a valency lexicon fills it — additively.

## Considered options

- **A morphology feature** (`Case[gov]`, or a `Subcat`-style feat) — rejected: UD, the owning standard,
  explicitly excludes governed case from the feature layer; it is the argument's property, not the head's.
- **A flat `<government>` leaf** (the first sketch) — rejected: it would force a leaf→container breaking
  migration to reach full valency. A container from day one makes the whole axis additive after one bump.
- **The name `<government>`** — rejected in favour of `<valency>`: a real term but opaque to a
  first-time spec reader; `<valency>` is the recognizable superordinate and the container is a
  (partial) valency frame.
- **lemon's terse role class-names** (`directObject`/`indirectObject`/`prepositionalObject`) as elements
  — rejected: cleaved to coarse `<subject>`/`<object>` + `@qualifier`, with prepositional implied by
  `@adposition` and the precise name recovered at export. Fewer concepts, reuses `@qualifier`, no info
  lost.
- **Freeform `hint` text for the filler** — rejected: not localizable, and its long tail is spurious
  (preposition + clause + type concatenated). Replaced by typed VerbNet `<selection>` children.
- **`@role` or `@semantic` for the thematic role** — rejected: `@role` already denotes the *syntactic*
  role (the element name, and `@role` on the open `<arg>` tail), so it can't also carry the semantic one
  (a duplicate-attribute error on `<arg>`); `@semantic` overloads odict's `<semantic>` relation axis
  (ADR-0004). Named `@thematic` (theta-role) — collision-free and precise.
- **Deferring `@thematic`/`<selection>` to a later ADR** — rejected: each is a bounded optional field/
  child, so folding them now keeps valency to *one* breaking change (the stated priority). Only the
  *data* is future (a valency lexicon populates `@thematic`).
- **The deeper lemon `semArg → ontology property` linking (`objOfProp`)** — out of scope, not deferred:
  mapping a lexical argument onto an RDF ontology predicate is ontology-lexicalization, not lexicography.
  `@thematic` is the dictionary-relevant end of the syn→sem interface.

## Consequences

- **Hard, recompile-only migration / rides the major bump.** `Sense` gains `valency: Vec<Valency>`; new
  `Valency`, `ArgumentSlot`, `Argument` structs and VerbNet `Selection` + `ThematicRole` enums + a
  `RoleQualifier` enum enter the schema (rkyv-layout-affecting). Additive on the wire (a new `<sense>`
  child). This is the *only* valency breaking change — the axis is schema-complete; the future is data.
- **One mapping bullet** (wiktextract converter): `info_templates{name:"+obj"}` → `<valency>` with an
  `<object>` (or `<subject>`); `extra_data.words`/`args` → `@case` (UD Case) or `@adposition` (EntryRef)
  or `@clause`; the filler gloss → typed `<selection>` children via a small VerbNet mapping table
  (someone→human, something→concrete, somewhere→location, …), with the long tail to `Other`; `@thematic` is left empty
  (the source states no role). **Conservative fidelity:** an unmapped filler goes to `Other`, never dropped.
- **Library as the single contract.** Opportunistic `@adposition`→entry resolution, `(role, qualifier)`
  → LexInfo export, and UD-Case/VerbNet value validation live in the library.
- **New work unlocked:** government-aware learner output (case/preposition patterns), "verbs governing
  the instrumental" faceting, and a forward path to lemon-synsem export when full frames arrive.

## Cross-cutting

- **The valency axis is schema-complete; only *data* is future** — a valency lexicon (VerbNet/VALLEX/
  Herbst) populates `@thematic` (and richer `<selection>`) with no schema change. A future ADR would
  *supply data or add alternation-level metadata*, never reopen the container.
- **VerbNet enters odict here** (both `<selection>` and `@thematic`) — the first use of that resource.
