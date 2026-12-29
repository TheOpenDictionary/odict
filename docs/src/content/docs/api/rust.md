---
title: Rust API
description: Using the ODict Rust crate.
---

The `odict` crate is the core library that powers the CLI and all language bindings. It is published on [crates.io](https://crates.io/crates/odict).

## Installation

Add to your `Cargo.toml`:

```toml
[dependencies]
odict = "3"
```

## Documentation

Full API documentation is available on **docs.rs**. Use these docs for exhaustive method signatures, trait details, and module-level examples:

**[docs.rs/odict](https://docs.rs/odict)**

This page focuses on the decisions you need before using the crate: installation, feature flags, and the main entry points.

## Feature flags

The `odict` crate uses feature flags to control which capabilities are compiled in. The `default` feature includes `sql` and `config`.

| Feature             | Description                                                        |
| ------------------- | ------------------------------------------------------------------ |
| `default`           | Enables `sql` and `config`                                         |
| `sql`               | SQL dump support (SQLite, PostgreSQL, MySQL) via sea-query         |
| `config`            | Access to platform-specific config directories                     |
| `alias`             | Dictionary alias management (implies `config`)                     |
| `search`            | Full-text search via Tantivy (implies `config`)                    |
| `markdown`          | Markdown rendering support via pulldown-cmark                      |
| `html`              | HTML output support (implies `markdown`)                           |
| `http`              | Remote dictionary downloading (implies `config`)                   |
| `tokenize`          | Full multi-language tokenization (enables all language tokenizers) |
| `tokenize-latin`    | Latin-script tokenization                                          |
| `tokenize-chinese`  | Chinese segmentation                                               |
| `tokenize-japanese` | Japanese segmentation (UniDic)                                     |
| `tokenize-korean`   | Korean segmentation                                                |
| `tokenize-thai`     | Thai segmentation                                                  |
| `tokenize-khmer`    | Khmer segmentation                                                 |
| `tokenize-swedish`  | Swedish recomposition                                              |
| `tokenize-german`   | German segmentation                                                |

## Quick example

```rust
use odict::{OpenDictionary, ToDictionary};

fn main() -> odict::Result<()> {
    // Compile from XML
    let xml = r#"
      <dictionary name="Example">
        <entry term="hello">
          <ety>
            <sense pos="intj">
              <definition value="A greeting" />
            </sense>
          </ety>
        </entry>
      </dictionary>
    "#;

    // Compile and write to disk
    let dict = xml.to_dictionary()?.build()?;
    dict.to_disk("example.odict")?;

    // Read from disk
    let file = OpenDictionary::from_path("example.odict")?;
    let contents = file.contents()?;

    // Lookup
    let results = contents.lookup(
        &["hello"],
        &odict::lookup::LookupOptions::default(),
    )?;

    println!("{:?}", results);
    Ok(())
}
```

## Reading entries without copying them

`lookup`, `split`, `resolve` and `entries` return owned `Entry` values. Building one copies the entry out of the file, which is the largest part of a lookup's cost. When you only need to inspect, filter or count matches, the `view` methods read entries in place instead:

```rust
let contents = file.contents()?;

// One term, a lookup with options, or every entry
let run = contents.view("run");
let results = contents.lookup_views(&vec!["ran"], LookupOptions::default().follow(true))?;
let all = contents.views();

for result in results {
    let view = result.entry;

    // The entry as it is stored: definitions, examples and so on
    let senses = view.entry().etymologies.iter().flat_map(|ety| ety.senses.iter());

    for sense in senses {
        // `see`, `lemma` and form terms are stored as links to other terms
        if let Some(lemma) = sense.lemma.as_ref() {
            println!("{} is a form of {}", view.term(), view.term_at(lemma)?);
        }
    }

    // The owned entry, when you want to keep it
    let entry = view.deserialize()?;
}
```

An `EntryView` borrows from the dictionary, so it can't outlive the `OpenDictionary` it came from.

## Key traits and types

| Type                        | Description                                      |
| --------------------------- | ------------------------------------------------ |
| `OpenDictionary`            | A compiled dictionary loaded from disk or bytes  |
| `ToDictionary`              | Trait for converting XML strings to `Dictionary` |
| `Dictionary`                | The deserialized dictionary schema type          |
| `schema::Entry`             | An entry, as lookups and searches return it      |
| `graph::EntryView`          | An entry read in place, from the `view` methods  |
| `CompilerOptions`           | Options for compiling (compression settings)     |
| `lookup::LookupOptions`     | Options for exact-match lookups                  |
| `search::SearchOptions`     | Options for full-text search                     |
| `index::IndexOptions`       | Options for creating a search index              |
| `tokenize::TokenizeOptions` | Options for text tokenization                    |

For complete details on all types, traits, and methods, use the [published crate documentation](https://docs.rs/odict).
