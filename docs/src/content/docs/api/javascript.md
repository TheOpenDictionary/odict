---
title: JavaScript API
description: Using ODict from JavaScript/TypeScript via the @odict/node package.
---

The JavaScript bindings are distributed as `@odict/node` on npm. They are native extensions built with [NAPI-RS](https://napi.rs/) and also support
the browser via WASI.

## Installation

```bash
npm install @odict/node
```

Requires Node.js 12+. Native binaries are included for all major platforms (macOS, Linux, Windows, ARM64, WASI).

## Quick example

```typescript
import { readFile } from "node:fs/promises";
import { compile, OpenDictionary } from "@odict/node";

// Compile XML to a buffer
const xml = await readFile("my-dictionary.xml", "utf-8");
const data = compile(xml);
const dictionary = new OpenDictionary(data);

const results = dictionary.lookup("hello");
console.log(results[0].entry.term); // "hello"
```

---

## Functions

### `compile(xml: string): Buffer`

Compiles an ODXML string into binary `.odict` data. Returns a `Buffer` that can be passed to `new OpenDictionary()`.

```typescript
import { compile } from "@odict/node";

const data = compile(`
  <dictionary>
    <entry term="hi">
      <ety><sense><definition value="greeting"/></sense></ety>
    </entry>
  </dictionary>
`);
```

---

## `OpenDictionary`

The main class for working with compiled dictionaries.

### Constructors

#### `new OpenDictionary(data: Buffer | string)`

Creates a dictionary from compiled binary data (as returned by `compile()`) or directly from an XML string.

```typescript
import { compile, OpenDictionary } from "@odict/node";

// From compiled buffer
const data = compile(xmlString);
const dictionary = new OpenDictionary(data);

// Directly from XML string
const dictionary = new OpenDictionary(xmlString);
```

#### `OpenDictionary.load(dictionary: string, options?: LoadOptions): Promise<OpenDictionary>`

Loads a dictionary from a file path or remote identifier. Returns a `Promise`.

- If `dictionary` is a path to a `.odict` file, it loads from disk.
- If it matches the format `org/lang` (e.g. `wiktionary/eng`), it downloads from the remote registry.

```typescript
import { OpenDictionary } from "@odict/node";

// Load from file
const dictionary = await OpenDictionary.load("./my-dictionary.odict");

// Load from remote registry
const dictionary = await OpenDictionary.load("wiktionary/eng");

// Load with options
const dictionary = await OpenDictionary.load("wiktionary/eng", {
  configDir: "./config",
  remote: { caching: true, retries: 3 },
});
```

### Properties

| Property  | Type             | Description                                                                   |
| --------- | ---------------- | ----------------------------------------------------------------------------- |
| `minRank` | `number \| null` | The minimum rank value across all entries, or `null` if no entries have ranks |
| `maxRank` | `number \| null` | The maximum rank value across all entries, or `null` if no entries have ranks |

### Methods

#### `save(path: string, options?: SaveOptions): void`

Saves the dictionary to disk as a `.odict` file.

```typescript
dictionary.save("output.odict");
dictionary.save("output.odict", {
  compress: { quality: 11, windowSize: 22 },
});
```

#### `lookup(query: string | string[], options?: LookupOptions): LookupResult[]`

Looks up one or more terms by exact match.

| Parameter             | Type                 | Default | Description                                                            |
| --------------------- | -------------------- | ------- | ---------------------------------------------------------------------- |
| `query`               | `string \| string[]` | —       | Term(s) to look up                                                     |
| `options.split`       | `number`             | —       | Minimum word length for compound splitting                             |
| `options.follow`      | `boolean`            | —       | Follow `see` cross-references until an entry with etymologies is found |
| `options.insensitive` | `boolean`            | —       | Enable case-insensitive matching                                       |

```typescript
// Simple lookup
const results = dictionary.lookup("cat");

// Multiple terms
const results = dictionary.lookup(["cat", "dog"]);

// Follow cross-references, case-insensitive
const results = dictionary.lookup("RaN", {
  follow: true,
  insensitive: true,
});
// results[0].entry.term === "run"
// results[0].directedFrom?.term === "ran"

// Compound word splitting
const results = dictionary.lookup("catdog", { split: 3 });
```

#### `split(query: string | string[], options?: SplitOptions): LookupResult[]`

Splits one or more compound terms into component dictionary entries. Unlike `lookup(query, { split })`, this does not try the whole query first.

| Parameter             | Type                 | Default | Description                               |
| --------------------- | -------------------- | ------- | ----------------------------------------- |
| `query`               | `string \| string[]` | —       | Term(s) to split                          |
| `options.minLength`   | `number`             | —       | Minimum character length for each segment |
| `options.follow`      | `boolean`            | —       | Follow `see` cross-references             |
| `options.insensitive` | `boolean`            | —       | Enable case-insensitive matching          |

```typescript
const splitResults = dictionary.split("catdog", { minLength: 3 });
const insensitiveResults = dictionary.split("CATdog", {
  minLength: 3,
  insensitive: true,
});
```

#### `lexicon(): string[]`

Returns all terms defined in the dictionary, sorted alphabetically.

```typescript
const words = dictionary.lexicon();
// ["cat", "dog", "run", ...]
```

#### `index(options?: IndexOptions): void`

Creates a full-text search index for the dictionary.

```typescript
dictionary.index();
dictionary.index({ overwrite: true, memory: 50_000_000 });
```

#### `search(query: string, options?: SearchOptions): Entry[]`

Runs a full-text search. Requires an index (call `index()` first).

```typescript
dictionary.index();

const results = dictionary.search("domesticated mammal");
const results = dictionary.search("greeting", { limit: 5 });
```

#### `tokenize(text: string, options?: TokenizeOptions): Token[]`

Tokenizes text and matches each token against the dictionary. Supports Chinese, Japanese, Korean, Thai, Khmer, German, Swedish, and Latin-script
languages.

```typescript
const tokens = dictionary.tokenize("the cat ran");
for (const token of tokens) {
  console.log(token.lemma, token.entries);
}

// With options
const tokens = dictionary.tokenize("DOG cat", {
  insensitive: true,
  follow: true,
});
```

---

## Types

### `LookupResult`

```typescript
interface LookupResult {
  entry: Entry;
  directedFrom?: Entry;
}
```

### `Entry`

```typescript
interface Entry {
  term: string;
  rank?: number;
  seeAlso?: string;
  etymologies: Etymology[];
  media: MediaURL[];
}
```

### `Etymology`

```typescript
interface Etymology {
  id?: string;
  pronunciations: Pronunciation[];
  description?: string;
  senses: Sense[];
}
```

### `Sense`

```typescript
interface Sense {
  morphology?: Morphology; // UD layer (ADR-0002)
  usage: UsageLabel[]; // register, domain, region, … (ADR-0003)
  lemma?: string;
  definitions: Array<Definition | Group>;
  tags: string[];
  translations: Translation[];
  lexical: LexicalRelation[]; // links to related entries (ADR-0003)
  semantic: SenseRelation[]; // meaning relations (ADR-0004)
}
```

### `LexicalRelation`

```typescript
interface LexicalRelation {
  term: string;
  kind?: string; // "inflection", "derivation", "variant", "abbreviation", …
  qualifier?: string; // e.g. "acronym"
  morphology?: Morphology; // the related form's features, e.g. Number=Plur
  usage: UsageLabel[];
  note?: Note;
  tags: string[];
}
```

### `SenseRelation`

```typescript
interface SenseRelation {
  term: string;
  kind?: string; // "synonym", "antonym", "hypernym", …; absent = related term
  qualifier?: string; // e.g. "approximate"
  valueDatcat?: string;
  usage: UsageLabel[]; // where the relation holds
}
```

### `UsageLabel`

```typescript
interface UsageLabel {
  category: string; // "socioCultural", "domain", "geographic", …
  value: string;
  bcp47?: string; // for "geographic": the region tag
  valueDatcat?: string; // data category URI, e.g. a LexInfo concept
}
```

### `Morphology`

```typescript
interface Morphology {
  pos?: string; // UD universal part of speech, e.g. "noun"
  xpos: { scheme?: string; value: string }[]; // language-specific tags
  features: { name: string; layer?: string; values: string[] }[]; // e.g. Number=Plur
}
```

### `Definition`

```typescript
interface Definition {
  id?: string;
  value: string;
  examples: Example[];
  notes: Note[];
}
```

### `Group`

```typescript
interface Group {
  id?: string;
  description: string;
  definitions: Definition[];
}
```

### `Example`

```typescript
interface Example {
  value: string;
  translations: Translation[];
  pronunciations: Pronunciation[];
}
```

### `Note`

```typescript
interface Note {
  id?: string;
  value: string;
  examples: Example[];
}
```

### `Pronunciation`

```typescript
interface Pronunciation {
  bcp47: string; // BCP 47 tag: language + notation, e.g. "cmn-Latn-pinyin"
  value: string;
  media: MediaUrl[];
}
```

### `MediaUrl`

```typescript
interface MediaUrl {
  src: string;
  mimeType?: string;
  description?: string;
}
```

### `Token`

```typescript
interface Token {
  lemma: string;
  language?: string;
  entries: LookupResult[];
  kind: string;
  script: string;
  start: number;
  end: number;
}
```

### Options

```typescript
interface LoadOptions {
  configDir?: string;
  remote?: RemoteLoadOptions;
}

interface RemoteLoadOptions {
  outDir?: string;
  caching?: boolean;
  retries?: number;
}

interface SaveOptions {
  compress?: CompressOptions;
}

interface CompressOptions {
  quality?: number;
  windowSize?: number;
}

interface LookupOptions {
  split?: number;
  follow?: boolean;
  insensitive?: boolean;
}

interface IndexOptions {
  directory?: string;
  memory?: number;
  overwrite?: boolean;
}

interface SearchOptions {
  directory?: string;
  threshold?: number;
  autoindex?: boolean;
  limit?: number;
}

interface TokenizeOptions {
  follow?: boolean;
  allowList?: string[];
  insensitive?: boolean;
}
```

## Browser support

The `@odict/node` package also supports browser environments via WASI. Import from the browser entry point:

```typescript
import { compile, OpenDictionary } from "@odict/node/browser";
```

:::note
Browser support runs ODict compiled to WebAssembly via WASI. The `load()` method (which accesses the filesystem and network) is not available in the
browser — use `new OpenDictionary(data)` with pre-compiled data instead.
:::
