---
title: XML Schema Reference
description: Complete reference for the ODict XML (ODXML) schema.
---

## Element hierarchy

```text
dictionary
└── entry
    ├── ety
    │   ├── pronunciation
    │   │   └── url
    │   └── sense
    │       ├── morphology
    │       │   ├── xpos …
    │       │   └── <feature> … / feat …
    │       ├── usage
    │       │   └── <label> … / usg …
    │       ├── group
    │       │   └── definition …
    │       ├── definition
    │       │   ├── example
    │       │   │   ├── translation …
    │       │   │   └── pronunciation …
    │       │   └── note
    │       │       └── example …
    │       ├── tag …
    │       ├── translation …
    │       ├── semantic
    │       │   └── usage …
    │       └── lexical
    │           ├── morphology …
    │           ├── usage …
    │           ├── note …
    │           └── tag …
    └── media …
```

Repeatable child elements can appear in any order. Unless otherwise noted,
elements with a minimum of `0` can be omitted.

---

## Elements

### `<dictionary>`

#### Attributes

| Attribute | Type     | Required |
| --------- | -------- | -------- |
| `id`      | `string` | No       |
| `name`    | `string` | No       |
| `bcp47`   | BCP 47   | No       |

#### Child elements

| Element             | Min | Max       |
| ------------------- | --- | --------- |
| [`<entry>`](#entry) | 0   | unbounded |

`bcp47` is the dictionary's source language as a BCP 47 language tag (see
[Language tags](#language-tags)). It defaults to `und` (undetermined) and is the
fallback language of an untagged pronunciation.

---

### `<entry>`

#### Attributes

| Attribute | Type             | Required |
| --------- | ---------------- | -------- |
| `term`    | `string`         | Yes      |
| `see`     | entry term       | No       |
| `rank`    | unsigned integer | No       |

#### Child elements

| Element             | Min | Max       |
| ------------------- | --- | --------- |
| [`<ety>`](#ety)     | 0   | unbounded |
| [`<media>`](#media) | 0   | unbounded |

`see` identifies another entry by its `term`. When redirect following is
enabled, an entry without etymologies can use it to redirect lookup to the referenced
entry. `rank` stores source-specific frequency or importance data; ODict does
not prescribe whether larger or smaller numbers are more important.

---

### `<ety>`

#### Attributes

| Attribute     | Type     | Required |
| ------------- | -------- | -------- |
| `id`          | `string` | No       |
| `description` | `string` | No       |

#### Child elements

| Element                             | Min | Max       |
| ----------------------------------- | --- | --------- |
| [`<pronunciation>`](#pronunciation) | 0   | unbounded |
| [`<sense>`](#sense)                 | 0   | unbounded |

---

### `<sense>`

#### Attributes

| Attribute | Type     | Required |
| --------- | -------- | -------- |
| `lemma`   | `string` | No       |

A sense's part of speech and grammatical features live in its
[`<morphology>`](#morphology) child. The older `pos` attribute is still accepted
as a deprecated alias for `<morphology pos="…">`.

The `lemma` attribute identifies the headword that is the canonical form for this
sense. Its value should match the `term` of another `<entry>`.

Because `lemma` belongs to `<sense>`, a single entry can link different senses to
different headwords. For example, the verb sense of “saw” is a form of “see”,
while the noun sense is already its own lemma:

```xml
<entry term="saw">
  <ety>
    <sense lemma="see">
      <morphology pos="verb"><tense>Past</tense></morphology>
      <definition value="The past tense of see" />
    </sense>
    <sense>
      <morphology pos="noun" />
      <definition value="A tool with a toothed blade" />
    </sense>
  </ety>
</entry>

<entry term="see">
  <ety>
    <sense>
      <morphology pos="verb" />
      <lexical kind="inflection" term="saw">
        <morphology><tense>Past</tense></morphology>
      </lexical>
      <definition value="To perceive with the eyes" />
    </sense>
  </ety>
</entry>
```

ODict preserves the lemma reference on the sense for applications to inspect. It
does not redirect a lookup automatically. Use [`see` on `<entry>`](#entry) when
one entry should redirect to another, and use `<lexical>` on the lemma's sense to
describe the relationship in the other direction.

#### Child elements

| Element                         | Min | Max       |
| ------------------------------- | --- | --------- |
| [`<morphology>`](#morphology)   | 0   | 1         |
| [`<usage>`](#usage)             | 0   | 1         |
| [`<group>`](#group)             | 0   | unbounded |
| [`<definition>`](#definition)   | 0   | unbounded |
| [`<tag>`](#tag)                 | 0   | unbounded |
| [`<translation>`](#translation) | 0   | unbounded |
| [`<lexical>`](#lexical)         | 0   | unbounded |
| [`<semantic>`](#semantic)       | 0   | unbounded |

---

### `<lexical>`

A typed link from a sense to another entry: an inflected form, a derivation, a
spelling variant, an abbreviation, and so on. It was called `<form>` before; the
old name is still accepted as a deprecated alias.

#### Attributes

| Attribute   | Type       | Required |
| ----------- | ---------- | -------- |
| `term`      | entry term | Yes      |
| `kind`      | `string`   | No       |
| `qualifier` | `string`   | No       |

`kind` is one of `inflection`, `derivation`, `variant`, `abbreviation`,
`compound`, `homophone`, `homograph`, or `homonym`, or a custom value. It stays
coarse: *which* inflection (plural, past tense, comparative, …) belongs in the
linked form's own `<morphology>`, not in `kind`. `qualifier` refines the kind
with a sub-type that describes the relation itself, such as `acronym`,
`initialism`, `clipping`, or `contraction` for an abbreviation.

#### Child elements

| Element                       | Min | Max       |
| ----------------------------- | --- | --------- |
| [`<morphology>`](#morphology) | 0   | 1         |
| [`<usage>`](#usage)           | 0   | 1         |
| [`<note>`](#note)             | 0   | 1         |
| [`<tag>`](#tag)               | 0   | unbounded |

```xml
<sense>
  <morphology pos="verb" />
  <lexical kind="inflection" term="ran">
    <morphology><tense>Past</tense></morphology>
  </lexical>
  <lexical kind="variant" term="colour">
    <usage><geographic bcp47="en-GB">British</geographic></usage>
  </lexical>
  <lexical kind="abbreviation" qualifier="acronym" term="NATO" />
  <definition value="To move swiftly on foot" />
</sense>
```

When reading the old `<form>` element, the old `kind` values that named a
grammatical category are converted: `plural`, `singular`, `comparative`, and
`superlative` become `inflection` plus the matching feature (`Number=Plur`,
`Degree=Cmp`, …), and `conjugation` becomes `inflection`.

---

### `<semantic>`

A typed meaning relation from a sense to a different entry, modeled on OntoLex
`SenseRelation` and valued by [LexInfo](https://lexinfo.net/). Use
`<lexical>` for links between forms of words (inflections, variants, …) and
`<semantic>` for links between meanings.

#### Attributes

| Attribute     | Type       | Required |
| ------------- | ---------- | -------- |
| `term`        | entry term | Yes      |
| `kind`        | `string`   | No       |
| `qualifier`   | `string`   | No       |
| `valueDatcat` | URI        | No       |

`kind` is one of `synonym`, `antonym`, `hypernym`, `hyponym`, `holonym`, or
`meronym`, or a custom value. Without a `kind`, the relation is a generic
related term. `qualifier` refines it, for example `approximate` (a near
synonym), or `part`, `member`, or `substance` for meronyms. Write each relation
in one direction only: the library can compute the inverse (a hypernym of A
makes A a hyponym).

#### Child elements

| Element             | Min | Max |
| ------------------- | --- | --- |
| [`<usage>`](#usage) | 0   | 1   |

A `<usage>` child limits where the relation holds, for example a synonym used
only in one dialect.

```xml
<sense>
  <morphology pos="adj" />
  <definition value="pleasantly warm" />
  <semantic kind="synonym" term="温暖" />
  <semantic term="ほかほか" />
  <semantic kind="synonym" term="怨怪">
    <usage><geographic bcp47="nan-x-gl-hokk1242">Hokkien</geographic></usage>
  </semantic>
</sense>
```

`see` on `<entry>` stays a redirect and is not a meaning relation.

---

### `<usage>`

Usage labels for a sense or a lexical relation, structured by
[TEI Lex-0](https://dariah-eric.github.io/lexicalresources/pages/TEILex0/TEILex0.html).
Each child is one label; repeat a child for several values.

| Element           | Describes                                |
| ----------------- | ---------------------------------------- |
| `<socioCultural>` | register or social group (`slang`)       |
| `<domain>`        | subject field (`medicine`, `law`)        |
| `<temporal>`      | currency in time (`archaic`, `dated`)    |
| `<frequency>`     | how common the word is (`rare`)          |
| `<attitude>`      | speaker attitude (`pejorative`)          |
| `<normativity>`   | correctness (`nonstandard`)              |
| `<geographic>`    | region, as a [BCP 47 tag](#language-tags) |
| `<usg type="…">`  | any other category                       |

#### Label attributes

| Attribute     | Type                     | Required                |
| ------------- | ------------------------ | ----------------------- |
| `valueDatcat` | URI                      | No                      |
| `bcp47`       | [BCP 47](#language-tags) | On `<geographic>` only  |
| `type`        | `string`                 | On `<usg>` only         |

`valueDatcat` names the value's data category, such as a
[LexInfo](https://lexinfo.net/) concept. On `<geographic>`, `bcp47` is
authoritative and the text is only a display label.

```xml
<usage>
  <socioCultural>slang</socioCultural>
  <domain>medicine</domain>
  <geographic bcp47="en-GB">British</geographic>
  <usg type="someNewAxis">x</usg>
</usage>
```

---

### `<morphology>`

The grammatical layer of a sense or form, modeled on
[Universal Dependencies](https://universaldependencies.org/) (UD).

#### Attributes

| Attribute | Type                                | Required |
| --------- | ----------------------------------- | -------- |
| `pos`     | [UPOS](#parts-of-speech) | No       |

#### Child elements

| Element                       | Min | Max       |
| ----------------------------- | --- | --------- |
| [`<xpos>`](#xpos)             | 0   | unbounded |
| [UD feature](#ud-features)    | 0   | unbounded |
| [`<feat>`](#feat)             | 0   | unbounded |

```xml
<morphology pos="noun">
  <xpos scheme="https://www.edrdg.org/jmdict">n</xpos>
  <gender>Fem</gender>
  <number>Sing</number>
  <number layer="psor">Plur</number>
  <feat k="Erg">Yes</feat>
</morphology>
```

A repeated feature element adds a value (`<case>Acc</case><case>Dat</case>`
is `Case=Acc,Dat`).

---

### `<xpos>`

A language-specific part of speech. The text is the tag and `scheme` is a URI
naming the tagset that defines it. A sense can carry tags from several tagsets.

| Attribute | Type  | Required |
| --------- | ----- | -------- |
| `scheme`  | URI   | No       |

---

### UD features

Each universal UD feature is a child element named after the feature in lower
case, with the UD value as text: `<prontype>`, `<numtype>`, `<poss>`,
`<reflex>`, `<foreign>`, `<abbr>`, `<typo>`, `<gender>`, `<animacy>`,
`<nounclass>`, `<number>`, `<case>`, `<definite>`, `<degree>`, `<verbform>`,
`<mood>`, `<tense>`, `<aspect>`, `<voice>`, `<evident>`, `<polarity>`,
`<person>`, `<polite>`, `<clusivity>`. Values follow the
[UD feature inventory](https://universaldependencies.org/u/feat/index.html)
(`Masc`, `Plur`, `Acc`, …).

| Attribute | Type     | Required |
| --------- | -------- | -------- |
| `layer`   | `string` | No       |

`layer` selects a layered feature, such as `Number[psor]` (the possessor's
number).

---

### `<feat>`

A language-specific feature that isn't one of the universal ones.

| Attribute | Type     | Required |
| --------- | -------- | -------- |
| `k`       | `string` | Yes      |
| `layer`   | `string` | No       |

`<feat k="Erg">Yes</feat>` is the feature `Erg=Yes`.

---

### `<group>`

#### Attributes

| Attribute     | Type     | Required |
| ------------- | -------- | -------- |
| `id`          | `string` | No       |
| `description` | `string` | Yes      |

#### Child elements

| Element                       | Min | Max       |
| ----------------------------- | --- | --------- |
| [`<definition>`](#definition) | 0   | unbounded |

---

### `<definition>`

#### Attributes

| Attribute | Type     | Required |
| --------- | -------- | -------- |
| `id`      | `string` | No       |
| `value`   | `string` | Yes      |

#### Child elements

| Element                 | Min | Max       |
| ----------------------- | --- | --------- |
| [`<example>`](#example) | 0   | unbounded |
| [`<note>`](#note)       | 0   | unbounded |

---

### `<note>`

#### Attributes

| Attribute | Type     | Required |
| --------- | -------- | -------- |
| `id`      | `string` | No       |
| `value`   | `string` | Yes      |

#### Child elements

| Element                 | Min | Max       |
| ----------------------- | --- | --------- |
| [`<example>`](#example) | 0   | unbounded |

---

### `<example>`

#### Attributes

| Attribute | Type     | Required |
| --------- | -------- | -------- |
| `value`   | `string` | Yes      |

#### Child elements

| Element                             | Min | Max       |
| ----------------------------------- | --- | --------- |
| [`<translation>`](#translation)     | 0   | unbounded |
| [`<pronunciation>`](#pronunciation) | 0   | unbounded |

---

### `<translation>`

Translations can be attached directly to a sense or to an example.

#### Attributes

| Attribute | Type     | Required |
| --------- | -------- | -------- |
| `bcp47`   | BCP 47   | Yes      |
| `value`   | `string` | Yes      |

`bcp47` is the target language as a BCP 47 language tag, such as `en`, `fr`, or
`zh-Hant` (see [Language tags](#language-tags)). The older `lang` attribute is
still accepted as a deprecated alias.

---

### `<tag>`

A tag is a text-only child of `<sense>` or `<lexical>`. Tags are open-ended
labels for source-specific metadata. Usage labels such as register, region, or
subject field have a structured home in [`<usage>`](#usage), and grammatical
features in [`<morphology>`](#morphology).

```xml
<sense>
  <morphology pos="noun" />
  <tag>informal</tag>
  <definition value="A person, especially a man" />
</sense>
```

---

### `<pronunciation>`

#### Attributes

| Attribute | Type     | Required |
| --------- | -------- | -------- |
| `bcp47`   | BCP 47   | No       |
| `value`   | `string` | Yes      |

#### Child elements

| Element         | Min | Max       |
| --------------- | --- | --------- |
| [`<url>`](#url) | 0   | unbounded |

`bcp47` is a BCP 47 language tag that carries both the language and the
notation of the pronunciation: `en-fonipa` (English IPA), `cmn-Latn-pinyin`
(Mandarin Pinyin), `yue-Latn-jyutping` (Cantonese Jyutping), `ja-Hira` (Japanese
hiragana). It defaults to the dictionary's `bcp47`, or `und`. See
[Language tags](#language-tags).

The older `kind` attribute is still accepted as a deprecated alias, and its
standard values are mapped to tags: `ipa` → `und-fonipa`, `pinyin` →
`cmn-Latn-pinyin`, `jyutping` → `yue-Latn-jyutping`, `bopomofo` → `cmn-Bopo`,
`hiragana` → `ja-Hira`, `katakana` → `ja-Kana`, `romaji` → `ja-Latn`, `hepburn`
→ `ja-Latn-hepburn`, `yale` → `ko-Latn-x-wd-q9ofvc`.

---

### `<url>`

`<url>` attaches a media resource to a pronunciation.

#### Attributes

| Attribute     | Type     | Required |
| ------------- | -------- | -------- |
| `src`         | `string` | Yes      |
| `type`        | `string` | No       |
| `description` | `string` | No       |

---

### `<media>`

`<media>` attaches an image, audio file, video, or other resource directly to an
entry. It has the same attributes as [`<url>`](#url), but is an entry child
rather than a pronunciation child.

#### Attributes

| Attribute     | Type     | Required |
| ------------- | -------- | -------- |
| `src`         | `string` | Yes      |
| `type`        | `string` | No       |
| `description` | `string` | No       |

For both `<media>` and `<url>`, `src` accepts an `http://` or `https://` URL, or
a relative path beginning with `./` or `/`. The optional `type` value is a MIME
type.

```xml
<entry term="cat">
  <ety>
    <sense>
      <morphology pos="noun" />
      <definition value="A small domesticated mammal" />
    </sense>
  </ety>
  <media
    src="./images/cat.jpg"
    type="image/jpeg"
    description="A domestic cat"
  />
</entry>
```

---

---

## Language tags

Every language-valued attribute (`<dictionary bcp47>`, `<translation bcp47>`,
`<pronunciation bcp47>`) is a [BCP 47](https://www.rfc-editor.org/info/bcp47)
language tag, the same tag used by HTML `lang`.

- **Prefer the most specific registered subtags**: `cmn`, `yue`, or `nan`
  rather than the `zh` macrolanguage.
- **Notation goes in script and variant subtags**: `cmn-Latn-pinyin`,
  `nan-Latn-pehoeji`, `und-fonipa`.
- **Tags are stored in canonical form** with standard BCP 47 casing (`nan-Latn-TW`).
  You can write any casing; the compiler normalizes it.
- **Regions below the country level** use the `-u-sd-` subdivision extension
  (`ja-u-sd-jp46`). Languoids with no ISO code use a private-use tail:
  `-x-gl-<glottocode>` (Glottolog, preferred) or `-x-wd-<id>` (Wikidata).

## Parts of speech

`<morphology pos>` takes a Universal Dependencies universal part of speech (UPOS):

| UPOS    | Meaning                   | UPOS    | Meaning                   |
| ------- | ------------------------- | ------- | ------------------------- |
| `adj`   | adjective                 | `num`   | numeral                   |
| `adp`   | adposition                | `part`  | particle                  |
| `adv`   | adverb                    | `pron`  | pronoun                   |
| `aux`   | auxiliary                 | `propn` | proper noun               |
| `cconj` | coordinating conjunction  | `punct` | punctuation               |
| `det`   | determiner                | `sconj` | subordinating conjunction |
| `intj`  | interjection              | `sym`   | symbol                    |
| `noun`  | noun                      | `verb`  | verb                      |
|         |                           | `x`     | other                     |

These are UD's UPOS tags, written in lower case like other ODict attribute
values. Input is forgiving: matching is case-insensitive (`NOUN` works), and
common short and long spellings (`n`, `v`, `adjective`, `prep`, …) are accepted. A more specific or
language-specific category goes in [`<xpos>`](#xpos). A value from ODict's older
part-of-speech list that has no UPOS equivalent (for example `adj_pn`) is read as
`X` and kept as an `<xpos>` in the
`https://odict.org/schemes/morphology/legacy/v2` scheme.
