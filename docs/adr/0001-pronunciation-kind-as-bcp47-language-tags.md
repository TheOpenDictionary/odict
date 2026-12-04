---
status: proposed
---

# Pronunciation kind as BCP 47 language tags

## Decision

Replace the closed `PronunciationKind` enum (IPA, Pinyin, … + `Other(String)`) with a single
BCP 47 / IETF language tag that carries **both** axes of a pronunciation — the language/topolect
*and* the notation system (notation living in the script/variant subtags, e.g. `cmn-Latn-pinyin`,
`yue-jyutping`, `nan-Latn-pehoeji`). The same tag type is used everywhere the schema needs a
language: a pronunciation's tag, a translation's target language, and a new dictionary-level source
language. We chose this over keeping a closed enum because the enum could not express the
language×notation product (the same written Chinese word has Mandarin/Cantonese/Min-Nan readings in
Pinyin/Bopomofo/Jyutping/Wade-Giles/Tongyong/POJ), and BCP 47 + the IANA registry already covers
nearly all of it as machine-actionable subtags.

## Profile (what stops it from fragmenting)

"Well-formed BCP 47" alone is too loose — two authors can encode the same pronunciation differently.
So odict adds a thin normative profile on top of the standard:

- **Most-specific registered subtags.** Prefer `cmn`/`yue`/`nan`/`hak` over the `zh` macrolanguage.
  Notation rides standard subtags wherever IANA has them — and it almost always does: `pinyin`,
  `wadegile`, `tongyong`, `jyutping` (`yue`), `pehoeji`/`tailo` (`nan-Latn`), `fonipa` (IPA),
  scripts `Bopo`/`Hira`/`Kana`.
- **Canonical form at rest.** Every tag is run through ICU canonicalization at the format boundary
  and stored canonical, so client-side equality is plain byte equality — no client implements BCP 47
  canonicalization. Canonical includes **casing**: the default BCP 47 / Unicode casing convention
  (RFC 5646 §2.1.1, which UTS #35 follows) — lowercase language, titlecase script, uppercase region,
  lowercase variants and extensions (`nan-Latn-TW-pehoeji`, `ja-u-sd-jp46`). Case is not significant
  in BCP 47, so authors may write any casing; the compiler normalizes it, and odict never invents a
  house casing of its own. (This silently depends on the CLDR/Unicode/IANA registry versions, which are
  pinned by the document's **edition** (ADR-0000), alongside the UD version, rather than left implicit.)
- **Subnational regions use the registered `-u-sd-` subdivision extension, not a private-use tail.**
  A diatopic region below the country level (a prefecture, province, state) is named by its **ISO
  3166-2** code carried in BCP 47's Unicode (`-u-`) extension `sd` key — `ja-u-sd-jp46` (Kagoshima),
  `cmn-u-sd-cnbj` (Beijing) — *not* an `-x-` disambiguator. ISO 3166-2 is a registered, machine-
  actionable vocabulary, so it ranks **above** the private-use fallback in the region-identity
  precedence: (1) an ISO 3166-1 region subtag for country level (`en-GB`, `zh-HK`); (2) `-u-sd-` for a
  subdivision ISO covers; (3) `-x-` private-use only for what neither can express (a region spanning
  subdivisions like *Kansai*, a sub-ISO languoid). The `-u-` extension canonicalizes through the same
  ICU/CLDR pass as the rest of the tag.
- **Private-use disambiguator** for the narrow long tail IANA *and* ISO cannot express (unregistered
  notations like Yale/Gwoyeu Romatzyh; sub-ISO languoids like a specific Hokkien variety; a region
  with no ISO 3166-2 code): `-x-<auth>-<id>`, where `auth` is a short odict-controlled authority key
  and `id` is that authority's identifier in a **fixed, per-authority encoding** (so the tag is
  self-describing and reversible, never "verbatim unless it overflows"). **Glottolog (`gl`) is preferred over Wikidata (`wd`)** — it
  is the purpose-built languoid authority with stable glottocodes for exactly the sub-ISO lects this
  tail exists for (e.g. Hokkien `nan-x-gl-hokk1242` and Teochew `nan-x-gl-chao1238`, both `nan` in ISO
  639-3); `wd` is the fallback when Glottolog has no node. Encodings: `gl` carries the glottocode
  **verbatim** (glottocodes are always exactly 8 characters, the subtag ceiling); `wd` is **always**
  `<sigil><base36(number)>` with sigil `q`/`p`/`l` for item/property/lexeme — Wikidata ids overflow the
  ceiling once the sigil is added, and base64url is invalid in a subtag — which stays within 8
  characters for every id below 36⁷. For example, Yale romanization of Korean (`Q16256856`), which has
  no IANA variant, is `ko-Latn-x-wd-q9ofvc`. It is the **last resort**, below the `-u-sd-` subdivision extension above. When more than
  one appears, they are ordered **language/dialect before notation**, mirroring BCP 47's own subtag
  order. This is *identity* (part of what the tag means) and therefore stays inside the tag.
- **Filter by notation = subtag membership**, never whole-tag equality.

## Naming and the three-way "id" conflation

The field is named **`bcp47`** (not `kind`), used uniformly at every site (`Pronunciation.bcp47`,
`Translation.bcp47`, `Dictionary.bcp47`), and is non-nullable. `bcp47` is explicit about what the
value is, and avoids two failure modes: `kind` implies a closed enum (what we removed), and `lang`
undersells the notation axis (inviting authors to drop it). Three distinct concepts must stay
separate and must **not** all be called "id":

1. the existing internal **`id`** attribute (anchors a block within a dictionary — points inward);
2. the in-tag private-use **disambiguator** (identity — part of the `bcp47` value);
3. a possible future **enrichment link** to an external resource (Wikidata/Glottolog page for an
   entry/sense) — orthogonal to the tag, broader than pronunciations, and if built must get its own
   name (`<link>`/`<ref>`), never `id`.

We deliberately do **not** split the external identifier out of `bcp47` into a separate field:
disambiguation is identity, and identity cannot live in a side-channel (two pronunciations tagged
`nan-Latn-pehoeji` with different external IDs would otherwise compare equal yet mean different lects).

## Considered options

- **Keep the closed enum** — rejected: cannot express language×notation; `Other(String)` is the
  unstructured bucket this change exists to remove.
- **`Bcp47(icu_locale_core::LanguageIdentifier)`** (the issue's first sketch) — rejected:
  `LanguageIdentifier` holds language+script+region+variants but **not** the `-x-` private-use
  sequence, so it literally cannot represent the disambiguator cases; and it derives neither `serde`
  nor `rkyv`. The stored type is therefore a string-backed `Bcp47` newtype, parsed to `Locale` at the
  API boundary.
- **Separate attributes per subtag** (`language=`, `script=`, `region=`, variant children) —
  rejected. One token is what HTML `lang`, CLDR, ICU and every other tool already exchange, so a
  decomposed form would have to be reassembled at every boundary, and identity split across sibling
  attributes can drift apart. More importantly, a single tag lets the **author choose the
  granularity** without the spec adapting to it: a country (`zh-TW`), an ISO 3166-2 subdivision
  (`cmn-u-sd-cnbj`), or a town- or county-level lect with no ISO code (`nan-x-gl-…`) are all the same
  attribute. Chinese Wiktionary's dialect data, which goes down to individual towns, needs exactly
  this. A fixed set of attributes would freeze one granularity into the schema, or need a new
  attribute for every finer level.
- **odict-local slugs** (`x-tongyong`, free-form) — rejected in favor of IANA subtags where they
  exist (almost everywhere) and resolvable external authority IDs for the rest.
- **One Tantivy field per notation** (`pron_pinyin`, …) — rejected: Tantivy schema fields are fixed
  at index creation, which would re-create the closed-enum limitation inside the search index. Search
  uses one `value` field plus a notation facet (closed schema, open tag space), with raw indexing as
  the floor.

## Consequences

- **Hard, recompile-only migration.** The rkyv archive layout changes (`#[repr(u8)]` enum → string),
  which is binary-incompatible and forces a **major version bump**; the `is_compatible` check already
  refuses mismatched archives. Existing `.odict` files cannot be read across the bump — they must be
  recompiled from source. A transition window (a couple of versions) provides an upgrade/recompile
  tool and accepts the 9 legacy tokens *in source* as input aliases, normalized to canonical `bcp47`
  on store, warning on assumptive defaults (`pinyin`⇒Mandarin, `yale`⇒Korean, `ipa`⇒`und`). A
  pronunciation with no tag migrates to the dictionary's source language (a bare `cmn` is a complete
  tag), or `und` if none is declared.
- **Fragmentation is contained at the library layer.** Every client uses odict as a library, so
  there is one tag parser/canonicalizer/matcher, not N. Library guarantees: **must-not-drop** (a tag
  a client doesn't recognize never causes the pronunciation to be discarded — render `value`, surface
  the raw tag) and **must-not-degrade** (a notation with no normalizer yet is still searchable by
  exact match).
- **Normalization** for forgiving search is a two-layer design — a general ICU layer (Unicode
  normalization, full case folding incl. ß↔ss, locale-aware collation, driven by the tag's `Locale`)
  plus a thin subtag-keyed registry for tone-digit semantics ICU cannot know. It is architecturally
  in scope but **not implemented in this change set**, and pulls in extra ICU crates when it is.
- **Interning is deferred.** Brotli already collapses repeated tags on disk; if in-memory size proves
  a problem, `rkyv_intern` can sit behind the `Bcp47` newtype without a logical schema change.
- **New work unlocked:** dictionary-level source language (multi-dictionary "search within language
  X"), and pronunciation-value search scoped by notation (e.g. Cantonese speakers searching by
  Jyutping/Bopomofo).
