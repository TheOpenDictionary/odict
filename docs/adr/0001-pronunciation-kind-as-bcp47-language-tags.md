---
status: proposed
---

# Language tags for pronunciations and translations

## Decision

Replace the closed `PronunciationKind` enum (`ipa`, `pinyin`, … plus free-form `Other`) with a
[BCP 47](https://www.rfc-editor.org/info/bcp47) language tag in a `lang` attribute, the same
attribute name and format HTML and XML use. One tag carries both the language and the notation:

```xml
<pronunciation lang="zh-Latn-pinyin" value="nǐ hǎo" />
<pronunciation lang="yue-Latn-jyutping" value="nei5 hou2" />
<pronunciation lang="en-GB-fonipa" value="həˈləʊ" />
<translation lang="fr" value="bonjour" />
```

`<translation lang>` keeps its name; its value must now be a well-formed tag too. In Rust both are a
`LanguageTag`. A pronunciation's `lang` is optional; a translation's is required.

The enum could not express the language × notation product: the same Chinese word has Mandarin,
Cantonese and Min Nan readings, each in several romanizations. The IANA subtag registry already names
almost all of them (`pinyin`, `jyutping`, `wadegile`, `pehoeji`, `fonipa`, scripts `Bopo`/`Hira`/`Kana`).

## Rules

- **Validated and canonical.** A `LanguageTag` can only be built by parsing, which checks the syntax
  (not registry membership) and stores the tag in canonical casing: `yue-latn-jyutping` becomes
  `yue-Latn-jyutping`. Two tags are equal exactly when their strings are.
- **Registered subtags first.** Use a registered subtag wherever one exists.
- **Subdivisions use `-u-sd-`.** A region below the country level is its ISO 3166-2 code in the
  Unicode `sd` extension: `ja-u-sd-jp46` (Kagoshima), `zh-u-sd-cnbj` (Beijing). It is registered, so
  it needs no private-use subtag.
- **Private use for the rest.** A notation or lect with no registered subtag goes in a short
  private-use subtag: Korean Yale is `ko-Latn-x-yale`.
- **Tags compare as stored.** There is no alias or macrolanguage step, so `zh-Latn-pinyin` and
  `cmn-Latn-pinyin` are different tags. Examples use `zh`.

Renderers read the parts through `language()`, `script()`, `region()` and `variants()`, which the
Node and Python bindings expose as plain fields.

## Considered options

- **Keep the enum.** It cannot express language × notation, and `Other(String)` is the unstructured
  bucket this change removes.
- **One attribute per subtag** (`language=`, `script=`, `region=`). Every tool already exchanges one
  token, and one attribute lets the author choose the granularity (country, subdivision, town-level
  lect) without a new attribute for each level.
- **External ids beside the tag** (`<id source="wikidata" …>` children). They only fit elements with
  room for children, and identity would then live in two places that equality, deduplication and
  filtering all have to combine. A link out to Wikidata or Glottolog can still be added later as
  optional enrichment.

## Consequences

- **Breaking.** `kind` is gone and its tokens are not accepted; the archive layout changes, so
  existing `.odict` files must be recompiled. JSON `kind` and the SQL `kind` column become `lang`.
- **Open: private-use fragmentation.** odict does not define private-use subtags, so two producers may
  spell the same notation differently (`x-yale`, `x-yaler`), and clients cannot tell they match. A
  short list of recommended subtags in the docs would help.
- **Follow-up: display names.** Labels render as raw tags (`zh-Latn-pinyin`) for now. Names such as
  "Cantonese (Jyutping)" need CLDR data and belong behind a feature flag.
