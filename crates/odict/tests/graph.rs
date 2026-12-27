use std::{
    io::{Read, Write},
    str::FromStr,
};

use odict::{
    graph::{Relation, TermGraph},
    lookup::LookupOptions,
    schema::Dictionary,
    Error, OpenDictionary,
};

fn fixture() -> Dictionary {
    Dictionary::from_str(
        r#"<dictionary name="term graph">
            <entry term="run">
                <ety><sense pos="v" lemma="run">
                    <definition value="move quickly" />
                    <form term="ran" kind="inflection"><tag>past</tag></form>
                    <form term="running" kind="inflection"><tag>present</tag></form>
                </sense><sense pos="n"><definition value="an act of running" /></sense></ety>
            </entry>
            <entry term="sprint" see="run" />
            <entry term="dash" see="sprint" />
            <entry term="cycle-a" see="cycle-b" />
            <entry term="cycle-b" see="cycle-a" />
            <entry term="lost" see="missing" />
        </dictionary>"#,
    )
    .unwrap()
}

fn round_trip(source: &Dictionary) -> Dictionary {
    let bytes = source.build().unwrap().to_bytes().unwrap();
    OpenDictionary::from_bytes(bytes)
        .unwrap()
        .contents()
        .unwrap()
        .deserialize()
        .unwrap()
}

#[test]
fn build_invariants() {
    let compiled = TermGraph::from_dictionary(fixture()).unwrap();

    assert_eq!(compiled.terms.len(), compiled.graph().node_count());
    assert_eq!(compiled.terms.get_index_of("run"), Some(0));
    assert!(compiled.terms.contains("missing"));
    assert!(compiled.graph().node_indices().all(|node| node.index()
        == compiled
            .terms
            .get_index_of(compiled.terms.get_index(node.index()).unwrap())
            .unwrap()));
    assert!(compiled
        .graph()
        .node_weights()
        .any(|node| node.entries.is_empty()));
    assert!(compiled
        .graph()
        .edge_weights()
        .any(|edge| matches!(edge, Relation::Lemma { .. })));
    assert!(compiled
        .graph()
        .edge_weights()
        .any(|edge| matches!(edge, Relation::Form { .. })));
}

#[test]
fn archive_stores_links_in_the_owning_entry() {
    let bytes = TermGraph::from_dictionary(fixture())
        .unwrap()
        .archive()
        .unwrap()
        .serialize()
        .unwrap();
    let archived =
        rkyv::access::<odict::graph::ArchivedCompiledDictionary, rkyv::rancor::Error>(&bytes)
            .unwrap();
    let node = |term| archived.terms.get_index_of(term).unwrap();

    assert_eq!(archived.terms.len(), archived.nodes.len());

    let run = &archived.nodes[node("run")].entries[0];
    let sense = &run.etymologies[0].senses[0];
    assert_eq!(
        sense.lemma.as_ref().unwrap().target(node("run")).unwrap(),
        node("run")
    );
    assert_eq!(
        sense
            .forms
            .iter()
            .map(|form| form.link.target(node("run")).unwrap())
            .collect::<Vec<_>>(),
        [node("ran"), node("running")]
    );

    let sprint = &archived.nodes[node("sprint")].entries[0];
    assert_eq!(
        sprint
            .see_also
            .as_ref()
            .unwrap()
            .target(node("sprint"))
            .unwrap(),
        node("run")
    );
}

#[test]
fn entry_order_is_only_stored_when_terms_repeat() {
    let archive = |xml: &str| {
        TermGraph::from_dictionary(Dictionary::from_str(xml).unwrap())
            .unwrap()
            .archive()
            .unwrap()
    };

    let unique =
        archive(r#"<dictionary><entry term="b" see="a" /><entry term="a" /></dictionary>"#);
    assert!(unique.entry_nodes.is_empty());

    let repeated = archive(
        r#"<dictionary><entry term="a" see="x" /><entry term="b" /><entry term="a" see="y" /></dictionary>"#,
    );
    assert_eq!(repeated.entry_nodes, [0, 1, 0]);
}

#[test]
fn reconstruction_preserves_relationships() {
    let source = fixture();

    assert_eq!(round_trip(&source), source);
}

#[test]
fn reconstruction_preserves_entries_that_share_a_term() {
    let source = Dictionary::from_str(
        r#"<dictionary>
            <entry term="a" see="x" />
            <entry term="b" />
            <entry term="a" see="y" />
            <entry term="a"><ety><sense pos="n" lemma="z"><form term="as" /></sense></ety></entry>
        </dictionary>"#,
    )
    .unwrap();
    let reconstructed = round_trip(&source);

    // `IndexSet` equality ignores order, which has to survive as well.
    assert_eq!(
        reconstructed.entries.iter().collect::<Vec<_>>(),
        source.entries.iter().collect::<Vec<_>>()
    );
}

#[test]
fn reconstruction_preserves_senses_that_differ_only_by_relationship() {
    let source = Dictionary::from_str(
        r#"<dictionary>
            <entry term="a"><ety>
                <sense pos="n" lemma="x" />
                <sense pos="n" lemma="y" />
                <sense pos="n"><form term="as" /></sense>
            </ety></entry>
        </dictionary>"#,
    )
    .unwrap();

    assert_eq!(source.entries[0].etymologies[0].senses.len(), 3);
    assert_eq!(round_trip(&source), source);
}

#[test]
fn lookups_on_compiled_dictionaries_match_the_source() {
    let source = fixture();
    let compiled = source.build().unwrap();
    let compiled = compiled.contents().unwrap();

    for query in [
        "run", "RUN", "sprint", "dash", "cycle-a", "lost", "missing", "ran", "nope",
    ] {
        for (follow, insensitive) in [(false, false), (false, true), (true, false), (true, true)] {
            let options = LookupOptions::default()
                .follow(follow)
                .insensitive(insensitive);
            let expected = source.lookup(&vec![query], &options).map(|results| {
                results
                    .into_iter()
                    .map(|result| (result.entry.clone(), result.directed_from.cloned()))
                    .collect::<Vec<_>>()
            });
            let actual = compiled.lookup(&vec![query], &options).map(|results| {
                results
                    .into_iter()
                    .map(|result| {
                        (
                            result.entry.deserialize().unwrap(),
                            result
                                .directed_from
                                .map(|entry| entry.deserialize().unwrap()),
                        )
                    })
                    .collect::<Vec<_>>()
            });

            assert_eq!(
                actual.map_err(|e| e.to_string()),
                expected.map_err(|e| e.to_string()),
                "{query} (follow: {follow}, insensitive: {insensitive})"
            );
        }
    }
}

#[test]
fn entries_exclude_terms_that_are_only_referenced() {
    let compiled = fixture().build().unwrap();
    let dictionary = compiled.contents().unwrap();

    assert_eq!(dictionary.entry_count(), 6);
    assert_eq!(
        dictionary.lexicon(),
        ["cycle-a", "cycle-b", "dash", "lost", "run", "sprint"]
    );
    assert!(dictionary.resolve("missing").is_none());
    assert!(dictionary.resolve("ran").is_none());
    assert_eq!(
        dictionary.resolve("lost").unwrap().see_also().unwrap(),
        Some("missing")
    );
}

#[test]
fn connected_relationships_include_incoming_and_multi_hop_edges() {
    let compiled = fixture().build().unwrap();
    let dictionary = compiled.contents().unwrap();
    let relationships = dictionary.connected_relationships("run").unwrap().unwrap();

    assert_eq!(relationships.len(), 5);
    assert!(relationships
        .iter()
        .any(|edge| edge.source == "dash" && edge.target == "sprint"));
    assert!(relationships
        .iter()
        .any(|edge| edge.source == "sprint" && edge.target == "run"));
    assert!(dictionary
        .connected_relationships("missing-term")
        .unwrap()
        .is_none());
}

/// Splits a compiled file into its header (up to the content length) and its
/// decompressed content.
fn unpack(bytes: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let version_len = u64::from_le_bytes(bytes[5..13].try_into().unwrap()) as usize;
    let content_start = 13 + version_len;
    let mut content = Vec::new();
    brotli::Decompressor::new(&bytes[content_start + 8..], 4096)
        .read_to_end(&mut content)
        .unwrap();
    (bytes[..content_start].to_vec(), content)
}

fn pack(mut header: Vec<u8>, content: &[u8]) -> Vec<u8> {
    let mut compressed = Vec::new();
    brotli::CompressorWriter::new(&mut compressed, 4096, 5, 22)
        .write_all(content)
        .unwrap();
    header.extend_from_slice(&(compressed.len() as u64).to_le_bytes());
    header.extend_from_slice(&compressed);
    header
}

#[test]
fn compiled_files_contain_the_graph_archive() {
    let source = fixture();
    let bytes = source.build().unwrap().to_bytes().unwrap();
    let (_, content) = unpack(&bytes);

    assert!(content.starts_with(b"ODTG"));

    let reopened = OpenDictionary::from_bytes(&bytes).unwrap();
    assert_eq!(reopened.contents().unwrap().deserialize().unwrap(), source);
    assert_eq!(reopened.to_bytes().unwrap(), bytes);
}

#[test]
fn files_without_the_graph_header_are_rejected() {
    let bytes = fixture().build().unwrap().to_bytes().unwrap();
    let (header, content) = unpack(&bytes);

    assert!(OpenDictionary::from_bytes(pack(header.clone(), &content)).is_ok());
    assert!(matches!(
        OpenDictionary::from_bytes(pack(header, &content[8..])),
        Err(Error::UnsupportedLayout)
    ));
}
