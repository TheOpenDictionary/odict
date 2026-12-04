---
status: proposed
---

# Attestation & citation: dated, sourced evidence on `<definition>`, grounded in OntoLex-FrAC + TEI dates

## Decision

Continue the "one container per annotation axis, each governed by the standard that owns it" architecture
(ADR-0002/0003/0004/0005) into the **evidentiary/temporal** axis: **when and on whose authority a
meaning is recorded** — the dated, sourced quotation that illustrates a sense (a *citation*), and its
limiting case, the earliest such record (the *first attestation*). odict carried usage examples only as a
bare `Example` (`value` + translations + pronunciations, **no source, no date**); this ADR adds a typed
`<attested>` element on `<definition>` that pairs an optional dated + sourced citation *around* an
`Example`, so a first-attestation date and a supporting quotation stop being dropped on the floor.

```xml
<!-- Nihon Kokugo Daijiten 承る ①(ロ): a dated, witnessed citation -->
<definition value="to humbly receive / inherit">
  <attested source="日本書紀" witness="熱田本訓">
    <date when="0720">720</date>
    <example value="今、朕大運に奉承。黎元を愛育う"/>
  </attested>
</definition>

<!-- wiktextract quotation: date parsed out of the flat ref, ref kept verbatim as source -->
<definition value="a reference work listing words and their meanings">
  <attested source="1988, Andrew Radford, chapter 7, in Transformational grammar, Cambridge University Press, page 339">
    <date when="1988"/>
    <example value="Traditional dictionaries such as Hornby's (1974) … include not only categorial information …"/>
  </attested>
</definition>

<!-- wiktextract attestations field: a bare first-date, no quote -->
<definition value="…">
  <attested source="OED"><date when="1480" cert="low">ca. 1480</date></attested>
</definition>
```

New `Definition.attested: Vec<Attestation>` and a reusable `Date` schema type. `Attestation` is **not** a
fourth relation twin of `<lexical>`/`<semantic>`/`<etymon>` — those are inter-lexeme *pointers*; an
attestation is *evidence attached in place* (FrAC's `frac:Attestation`, "an exact or normalized quotation
… that illustrates a form, sense or lexeme in authentic data").

## The grounding stack: structure from FrAC, dates from TEI, calendars from ICU, bibl deferred to FrAC's own choice

Verified against the live specs (the recurring discipline), because **no single standard owns the whole
axis** — each sub-part is grounded in the standard that owns *it*:

| Sub-part | Standard | What it gives us |
|---|---|---|
| Attestation / quotation **structure** | **OntoLex-FrAC** | `frac:Attestation` (`rdf:quotation` = the text, `dct:source` = the source) — our `<attested>` + inner `<example>` |
| Bibliographic **citation** | **OntoLex-FrAC** `frac:Citation` | "a bibliographical reference to a source"; FrAC *itself* defers detailed bibl structure to FaBiO/CiTO/Bibo |
| **Date** model | **TEI** `att.datable.w3c` | `@when` / `@notBefore` / `@notAfter` + `@cert`; human-readable form as element text, machine value in attributes |
| **Calendar** (deferred) | **BCP-47 `-u-ca-`** / ICU | calendar identity in the same `-u-` extension ADR-0001 already parses |

- **FrAC owns the structure.** `frac:Attestation` is exactly "a quotation/excerpt from a source that
  illustrates a form/sense/lexeme"; `rdf:quotation` is the text (our inner `<example>`), `dct:source` the
  source (our `source`). `frac:Citation` is "a bibliographical reference to a source," linked to the
  attestation by `frac:makeAttestation`. `<attested>` is the **flattened** `frac:Attestation` (+ its
  `Citation` inlined as the `source`/`witness` fields), the same "borrow the vocabulary/structure-concept,
  not the RDF reification" discipline as `<semantic>` vs `vartrans` and `<etymon>` vs `EtyLink`.
- **FrAC does *not* own dates.** It defines no attestation-date property (only `dct:temporal` in
  examples), so the date model comes from **TEI** — which is designed for exactly the messiness of
  historical dictionary dates.
- **FrAC defers bibl structure itself.** It "defers detailed bibliographic modeling to external
  vocabularies (FaBiO, CiTO, Bibo)." So a **flat verbatim `source` string now, structured later** is not a
  shortcut — it is FrAC's own prescription.

## The `<attested>` vs `<example>` split: provenance is the discriminator

A `<definition>` keeps **both** `<example>` (illustrative usage, no provenance) and the new `<attested>`
(dated/sourced citation). The rule is a single question — **does the item carry provenance (a source,
a date, or a bibliographic reference)?**

- **No provenance → stays `<example>`.** An invented or unsourced illustrative sentence. (wiktextract
  `type: "example"`, ~35% of examples; NKD's undated glosses.)
- **Provenance present → `<attested>`.** A quotation with a `ref`, or a bare first-attestation date.
  (wiktextract `type: "quotation"` ~65%, and the `attestations` field.)

This is the same must-not-drop-without-fabricating discipline used across the schema: the split is read
off a fact the source already carries (presence of a `ref`/date), never guessed. Nothing is dropped — an
unsourced example was never an attestation, and a sourced quotation was always more than an `<example>`
could hold.

## The `Date` model: TEI `att.datable.w3c`, normalized to proleptic Gregorian, calendar deferred to `-u-ca-`

`Date` is a **standalone, reusable** schema type (minted once here; available to future etymon/edition
dating), shaped by TEI's `att.datable.w3c` — the human-readable rendering as content, the machine value in
attributes:

```text
Date {
  value:      Option<String>   // verbatim, source calendar: "ca. 1480" / "1001–14頃" / "延暦十三年"
  when:       Option<String>   // exact point — proleptic Gregorian ISO 8601
  not_before: Option<String>   // range lower bound (ISO 8601 Gregorian)
  not_after:  Option<String>   // range upper bound (ISO 8601 Gregorian)
  cert:       Option<Cert>     // high | medium | low — circa / 頃 / "early–mid–late"
}
```

- **`@when` for an exact point; `@notBefore`/`@notAfter` for a date known only to fall in a window.** "8th
  c." → `notBefore="0701" notAfter="0800"`; "1001–14頃" → `notBefore="1001" notAfter="1014"`. TEI's
  `@from`/`@to` (a *duration*) are deliberately **not** adopted — a point-attestation is not a span.
- **Normalized values are proleptic Gregorian ISO 8601** — the calendar-independent lingua franca, exactly
  analogous to ICU's calendar-neutral `UDate` (stored UTC ms, converted to any calendar for display). This
  is also precisely what TEI/W3C `@when` already means. Sorting "first attested" is a plain compare; an
  ICU-backed client re-renders into Japanese/Islamic/ROC/… for display *for free*.
- **`value` (verbatim) is never dropped** — the source's own rendering (era names, 頃, ranges) survives
  even when it cannot be normalized. It is the must-not-drop floor; the normalized attributes are the
  best-effort index over it.
- **`@cert` (reused from TEI, `att.global.responsibility`) marks approximation** — `low` for
  circa/頃/"early–mid–late". A bare "ca. 1480" keeps `value="ca. 1480"` and sets `when="1480" cert="low"`
  (nominal year, flagged fuzzy) rather than *inventing* an arbitrary ±N-year `notBefore/notAfter` window —
  fabricating a precise range is worse than an honest point-with-low-certainty.
- **Non-Gregorian calendars are deferred, but the mechanism is decided.** When a source dates in a
  non-Gregorian calendar and we want to record *that* (not just its Gregorian conversion), the calendar is
  a **BCP-47 `-u-ca-` value** (`islamic-umalqura`, `japanese`, `roc`, `hebrew`, `persian`, …) — reusing
  ADR-0001's `-u-` parser and ICU's own calendar-keyword space — **not** TEI's `@datingMethod` URI. Not
  minted now (NKD and wiktextract hand us Gregorian years already; era names survive inside `witness`/
  `value`), but the extension point is `-u-ca-`, not a new vocabulary.

## `source` flat, `witness` its own field

```text
Attestation {
  id:      Option<String>      // stable @id, like <definition>/<note>
  date:    Option<Date>        // the sortable key — first/this attestation
  source:  Option<String>      // bibliographic citation, verbatim (frac:Citation, flattened)
  witness: Option<String>      // the specific edition/manuscript the quote is drawn from
  example: Option<Example>     // the quotation (reuses Example); absent for bare first-dates
}
```

- **`source` is a flat verbatim string**, not structured author/title/edition. The asymmetry with dates is
  deliberate: dates are *mechanically parseable* ("from 8th c." → bounds), but our bibl input is **flat
  prose** — wiktextract hands one string (`"1988, Andrew Radford, chapter 7, in Transformational grammar…,
  Cambridge University Press, →OCLC"`); NKD an abbreviated title. Splitting that into `<author>`/`<title>`
  would be a fragile parser fabricating structure. FrAC's `frac:Citation` is exactly this loosely-typed
  reference, and FrAC defers the structured form to FaBiO/CiTO — so structured bibl is a clean future
  refinement, added only when a structured source is ingested.
- **`witness` is a first-class field, distinct from the work title.** In a historical dictionary the
  quote's exact wording depends on *which manuscript/edition* it is drawn from (NKD renders 日本書紀 vs
  （熱田本訓） separately, in different bracket styles, because the reading tradition 訓 differs by witness).
  TEI's full `<witness>`/`<listWit>`/`@wit` apparatus is for encoding *variant readings across* witnesses —
  overkill here; we only *name* the source witness, which TEI records as a part of the bibliographic
  reference (`<bibl>`/`<edition>`/`<msIdentifier>`). Western citations (a 1988 printed book) simply leave
  it empty.

## First attestation is *derived*, not a flagged slot

There is **no** `@first`/`type="attestation"` marker. The first attestation is simply the `<attested>`
with the earliest `when` — a consumer computes it as `min(when)` over a lexeme's attestations. wiktextract's
bare `attestations` field becomes `<attested>` with a date + `source` and **no** inner `<example>`; its
quotations become `<attested>` **with** an example. Both are the same construct; the "first attestation" is
a query over them, not a second kind of thing. If the only citation a dictionary holds for a sense is from
1988, then 1988 *is* the earliest evidence it holds — `min(when)` is honest, not an overclaim.

## Placement: `<definition>`-level, with FrAC's other levels a blessed future

`<attested>` attaches to **`<definition>`** — a third sibling of the existing `examples` and `notes`. This
matches **all** current data: wiktextract's `attestations`/quotations are per-sense (and our 1:1
kaikki-sense→`Sense` mapping puts the definition right there), and NKD attaches each `※` citation at the
finest イ/ロ/ハ level — which *is* `<definition>` (a `<group>` nests Definitions within a Sense).

FrAC's attestable range is broader — `frac:attestation` links **`ontolex:Element` = Form, LexicalEntry,
LexicalSense, LexicalConcept** — so the axis is format-wide in principle. We deliberately **do not** mint
`<attested>` on `<entry>`/`<sense>`/forms now (create-lazily: no current source distinguishes a *lexeme*
first-date from its earliest *sense* date; the lexeme date is the derived `min(when)`). Because
`Attestation`/`Date` are reusable types, adding those levels later is a trivial additive change. The most
likely next addition is the **`<ety>`-level** lexeme first-attestation flagged by ADR-0005 ("first attested
in the Kojiki, 712 CE") — recorded here as future, not built until a source separates it from the
sense-level date.

## Considered options

- **Enrich `Example` with optional `source`/`date` instead of a new `<attested>`** — rejected: the
  5,985 bare first-attestations (date + ref, **zero** quote text) have no `Example` to hang on. An
  attestation is a *claim* ("this sense is attested at date D by source S") whose quote is optional
  evidence; folding it into `Example` cannot represent the quote-less case and conflates illustrative
  usage with sourced evidence. Two vectors (`examples` unsourced, `attested` sourced) keep the split the
  source data already draws (`type: example` vs `type: quotation`).
- **A bare verbatim date string** (the first draft) — rejected: contradicts "reuse the standard." TEI
  `att.datable.w3c` models ranges/uncertainty properly, and the whole point of a first-attestation is
  chronological ordering, which needs a normalized sortable value, not just display text.
- **Invent a ±N-year `notBefore/notAfter` window for "ca."** — rejected: fabricates precision the source
  never gave. Circa is `@cert="low"` on a nominal point (or a genuine range when the source states one),
  never a made-up window.
- **Store dates in the source calendar + a `@calendar` tag** — rejected as the *primary* value: it breaks
  ISO-8601-is-Gregorian semantics and forces every client to convert before it can compare/sort. Normalize
  to Gregorian (ICU `UDate` model); record the source calendar (via `-u-ca-`) only as an optional
  annotation of the verbatim `value`, deferred.
- **TEI `@datingMethod`/`@calendar` URI for non-Gregorian calendars** — rejected in favour of BCP-47
  `-u-ca-`: it is the identifier space ICU (the likely client) and ADR-0001's parser already use; a second
  calendar vocabulary would be gratuitous.
- **Structured bibl (`<author>`/`<title>`/`<edition>`) from the start** — rejected: our input is flat prose;
  structuring it is fabrication. FrAC itself defers to FaBiO/CiTO. Flat verbatim `source` + first-class
  `witness` now; structured bibl when a structured source arrives.
- **A `@first`/`type` flag distinguishing first-attestation from supporting citation** — rejected as
  redundant: first = `min(when)`, derivable. wiktextract's two *fields* (`attestations` vs quotation
  `examples`) collapse into one `<attested>` construct that differs only by whether an inner `<example>` is
  present.
- **Keep `bold_text_offsets`** (headword-highlight byte offsets) — rejected: a display concern, keyed to
  wiktextract's exact byte layout (broken by interning/normalization), into a flat interned `Example.value`
  with no inline-markup slot. Inline emphasis is a **future rich-media/interlinear refinement** (TEI `<hi>`
  in the quote), bundled with the format-wide rich-content ADR — not fragile offsets in the binary.
- **Multi-level attestation now** (entry/sense/form per FrAC) — deferred: no current data fills those
  levels; the reusable type makes them additive later.

## Consequences

- **Hard, recompile-only migration / rides the major bump.** `Definition` gains `attested: Vec<Attestation>`;
  new `Attestation` and reusable `Date` structs and a `Cert` enum enter the schema (rkyv-layout-affecting).
  `is_compatible` refuses old archives; `.odict` files recompile from source. Additive on the wire
  (`<definition>` gains a new child; existing `<example>`/`<note>` unchanged).
- **One mapping table, extended** (in the wiktextract converter): `attestations` → bare `<attested>` (date +
  `source`, no example); `examples[type=quotation]` (or any with a `ref`) → `<attested>` with an inner
  `<example>` and the leading year parsed into `<date when>`; `examples[type=example]`/bare → plain
  `<example>` (unchanged); `bold_text_offsets` dropped. **Conservative fidelity:** `value` (verbatim date)
  and the full `ref` string (`source`) are never dropped; normalization is best-effort over them.
- **Library as the single contract.** One attestation helper: `min(when)` "first attested," the
  `Date` verbatim-vs-normalized cascade, and (future) `-u-ca-` calendar rendering live in the library.
- **New work unlocked:** chronological "first attested" queries and sorting, sourced-quotation display, and
  OntoLex-FrAC (`frac:Attestation`/`frac:Citation`) export.

## Cross-cutting

- **Resolves ADR-0005 fallout §3** (the attestation/citation axis it flagged as a driver). ADR-0005's
  "`Citation` (bibliographic source of a *claim*)" for *competing etymological hypotheses* — who *proposed*
  an etymology — is a **narrower, etymology-scoped** use of the same `frac:Citation`; it stays deferred with
  the attributed-competing-hypotheses work, reusing this axis's `source`/`Date` types when it lands.
- **Feeds the rich-content ADR** (the other ADR-0005 fallout): inline headword emphasis in a quotation is
  the same interlinear-markup concern as inline etymon links in a `@description` — resolved uniformly there,
  not per-field.
- **`Date` is now the shared date type** for any future dated node (etymon dating, edition provenance).
