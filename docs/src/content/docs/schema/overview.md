---
title: Schema Overview
description: An overview of the ODict XML (ODXML) schema, core hierarchy, and richer lexical fields.
---

ODict dictionaries are authored in XML using the **ODXML** (Open Dictionary XML) format. This page provides a conceptual overview of how the schema is
structured, from minimal dictionary entries to richer lexical data such as ranks, pronunciations, media, forms, tags, translations, lemmas, notes, and
examples. For the element-by-element reference, see the [Schema Reference](/schema/reference/).

## Structure

An ODXML file describes a dictionary as a hierarchy:

```mermaid
flowchart TB
  dictionary["`&lt;dictionary&gt;`"]
  entry["`&lt;entry&gt;`"]
  pronunciation["`&lt;pronunciation&gt;`"]
  ety["`&lt;ety&gt;`"]
  sense["`&lt;sense&gt;`"]
  form["`&lt;form&gt;`"]
  tag["`&lt;tag&gt;`"]
  translation["`&lt;translation&gt;`"]
  group["`&lt;group&gt;`"]
  groupedDefinition["`&lt;definition&gt;`"]
  definition["`&lt;definition&gt;`"]
  example["`&lt;example&gt;`"]
  note["`&lt;note&gt;`"]
  noteExample["`&lt;example&gt;`"]

  dictionary --> entry
  entry --> ety
  entry --> media["`&lt;media&gt;`"]
  ety --> pronunciation
  ety --> sense
  sense --> form
  sense --> tag
  sense --> translation
  sense --> group
  sense --> definition
  group --> groupedDefinition
  groupedDefinition --> example
  groupedDefinition --> note
  definition --> example
  definition --> note
  note --> noteExample
```

## Minimal example

The simplest valid dictionary:

```xml
<dictionary>
  <entry term="hello">
    <ety>
      <sense>
        <morphology pos="intj" />
        <definition value="A greeting" />
      </sense>
    </ety>
  </entry>
</dictionary>
```

## Entries and cross-references

Each `<entry>` represents a headword. Entries can either contain full definitions (via `<ety>` children) or redirect to another entry using the `see`
attribute:

```xml
<entry term="run">
  <ety>
    <sense>
      <morphology pos="verb" />
      <definition value="To move swiftly on foot" />
    </sense>
  </ety>
</entry>

<!-- "ran" redirects to "run" -->
<entry term="ran" see="run" />
```

When looking up "ran" with the `follow` option enabled, ODict will resolve the cross-reference and return the "run" entry.

Use `rank` on an entry when you have frequency data. Lower or higher rank semantics are up to the source dictionary, but ODict exposes `min_rank` and
`max_rank` in the language bindings so applications can normalize the values.

```xml
<entry term="run" rank="100">
  <ety>
    <sense>
      <morphology pos="verb" />
      <definition value="To move swiftly on foot" />
    </sense>
  </ety>
</entry>
```

## Etymologies

If a word has multiple distinct origins, you can define multiple `<ety>` elements:

```xml
<entry term="bank">
  <ety description="From Italian banca (bench)">
    <sense>
      <morphology pos="noun" />
      <definition value="A financial institution" />
    </sense>
  </ety>
  <ety description="From Old Norse bakki">
    <sense>
      <morphology pos="noun" />
      <definition value="The land alongside a river" />
    </sense>
  </ety>
</entry>
```

## Senses and parts of speech

Within an etymology, `<sense>` elements group definitions by part of speech. A sense's part of speech and grammatical features go in a
`<morphology>` child modeled on [Universal Dependencies](https://universaldependencies.org/): `pos` takes a universal part of speech (UPOS)
such as `noun`, `verb`, or `adj`, and features such as gender or number are child elements. See the
[reference](/schema/reference/#morphology) for the full model.

```xml
<sense>
  <morphology pos="noun" />
  <definition value="An animal" />
</sense>
<sense>
  <morphology pos="verb" />
  <definition value="To follow persistently" />
</sense>
```

If the part of speech is unknown or not applicable, you can omit `<morphology>` entirely. Grammatical features work the same way on a sense
and on a `<lexical>` link to an inflected form:

```xml
<sense>
  <morphology pos="noun">
    <gender>Fem</gender>
  </morphology>
  <lexical kind="inflection" term="actrices">
    <morphology><number>Plur</number></morphology>
  </lexical>
  <definition value="A woman who acts in plays or films" />
</sense>
```

### Lemma references

Use the optional `lemma` attribute when a sense represents an inflected or
otherwise derived form of another headword. The value is an entry reference: it
should match the `term` of the canonical `<entry>`.

```xml
<entry term="running">
  <ety>
    <sense lemma="run">
      <morphology pos="verb" />
      <definition value="The present participle of run" />
    </sense>
  </ety>
</entry>
```

Lemmas belong to senses rather than entries because a headword can combine
unrelated grammatical meanings. For example, the verb sense of “saw” can use
`lemma="see"` while the noun sense remains under “saw” without a lemma
reference.

The reference is exposed as part of the sense data; it does not make lookup
automatically return the lemma entry. This differs from an entry's `see`
attribute, which redirects lookup when redirect following is enabled. A
`<lexical>` link records the inverse relationship from a lemma to one of its forms. See
the [`<sense>` reference](/schema/reference/#sense) for a complete example.

## Lexical relations

Use `<lexical>` to link a sense to related entries: inflected forms, derivations, spelling variants, abbreviations, compounds, and homonyms. Links
belong to a sense so homographs and words with multiple parts of speech can each have the correct set:

```xml
<entry term="run">
  <ety>
    <sense>
      <morphology pos="verb" />
      <lexical kind="inflection" term="ran">
        <morphology><tense>Past</tense></morphology>
      </lexical>
      <lexical kind="inflection" term="running">
        <morphology><verbform>Part</verbform></morphology>
      </lexical>
      <lexical kind="derivation" term="runner" />
      <definition value="To move swiftly on foot" />
    </sense>
  </ety>
</entry>
```

The `kind` stays coarse: which inflection a form is goes in its own `<morphology>`. A link can also carry usage labels, for example to mark a regional
spelling:

```xml
<lexical kind="variant" term="colour">
  <usage><geographic bcp47="en-GB">British</geographic></usage>
</lexical>
```

The standard kinds are `inflection`, `derivation`, `variant`, `abbreviation`, `compound`, `homophone`, `homograph`, and `homonym`. You can also use
a custom value when they don't fit your source data. The element was called `<form>` before, and the old name is still accepted.

## Usage labels

Usage labels such as register, region, subject field, or currency go in a `<usage>` container, structured by
[TEI Lex-0](https://dariah-eric.github.io/lexicalresources/pages/TEILex0/TEILex0.html):

```xml
<sense>
  <morphology pos="noun" />
  <usage>
    <socioCultural>informal</socioCultural>
    <socioCultural>slang</socioCultural>
  </usage>
  <definition value="A person, especially a man" />
</sense>
```

`<tag>` remains available for open-ended, source-specific labels that fit nowhere else. See the [`<usage>` reference](/schema/reference/#usage)
for every category.

## Translations

Translations can appear on senses and examples:

```xml
<sense>
  <morphology pos="intj" />
  <translation bcp47="es" value="hola" />
  <translation bcp47="fr" value="bonjour" />
  <definition value="A greeting">
    <example value="Hello, world!">
      <translation bcp47="es" value="Hola, mundo!" />
    </example>
  </definition>
</sense>
```

## Definition groups

When a sense has many definitions, you can organize them with `<group>`:

```xml
<sense>
  <morphology pos="verb" />
  <group description="Motion senses">
    <definition value="To move swiftly on foot" />
    <definition value="To flee" />
  </group>
  <group description="Operational senses">
    <definition value="To operate or manage" />
    <definition value="To execute a program" />
  </group>
</sense>
```

## Examples and notes

Definitions can have `<example>` and `<note>` children. Use notes for extra context tied to a definition:

```xml
<definition value="A small domesticated mammal">
  <example value="The cat sat on the mat." />
  <example value="She adopted two cats." />
  <note value="Informal usage can also refer to a person">
    <example value="He's a cool cat." />
  </note>
</definition>
```

## Pronunciations and media

Pronunciations can be attached to etymologies and examples. This allows entries with distinct origins to carry different pronunciations, while
examples can describe how a complete phrase is spoken. The optional `bcp47` attribute is a BCP 47 language tag that names both the language
and the notation, such as `en-GB-fonipa` (British English in IPA) or `cmn-Latn-pinyin` (Mandarin in Pinyin). See
[Language tags](/schema/reference/#language-tags).

```xml
<entry term="hello">
  <ety>
    <pronunciation bcp47="en-GB-fonipa" value="həˈləʊ">
      <url src="./audio/hello_uk.mp3" type="audio/mpeg" description="British" />
    </pronunciation>
    <pronunciation bcp47="en-US-fonipa" value="hɛˈloʊ">
      <url src="./audio/hello_us.mp3" type="audio/mpeg" description="American" />
    </pronunciation>
    <sense>
      <morphology pos="intj" />
      <definition value="A greeting">
        <example value="Hello, how are you?">
          <pronunciation bcp47="en-GB-fonipa" value="həˈləʊ haʊ ɑː juː" />
        </example>
      </definition>
    </sense>
  </ety>
  <media src="./images/hello.svg" type="image/svg+xml" />
</entry>
```

Entry-level `<media>` elements can point to images, audio, video, or other resources. Both `<media>` and the `<url>` children of pronunciations accept
absolute HTTP(S) URLs or relative paths beginning with `./` or `/`.

Because the tag carries the language as well as the notation, one entry can hold readings in several
languages and notations side by side:

```xml
<entry term="你好">
  <ety>
    <pronunciation bcp47="cmn-Latn-pinyin" value="nǐ hǎo" />
    <pronunciation bcp47="cmn-fonipa" value="ni˨˩ xɑʊ̯˧˥" />
    <pronunciation bcp47="yue-Latn-jyutping" value="nei5 hou2" />
    ...
  </ety>
</entry>
```

## XSD validation

The schema is formally defined in [`odict.xsd`](/odict.xsd). You can validate your XML against it:

```xml
<?xml version="1.0" encoding="UTF-8"?>
<dictionary name="My Dictionary"
  xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"
  xsi:noNamespaceSchemaLocation="https://odict.org/odict.xsd">
  ...
</dictionary>
```

This schema is included by default when scaffolding dictionaries with `odict new`. Most XML editors (VS Code with the XML extension, IntelliJ, etc.)
will provide autocomplete and validation when the XSD is referenced.
