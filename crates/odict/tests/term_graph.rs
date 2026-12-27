#![cfg(feature = "experimental-term-graph")]

use std::{io::Read, str::FromStr};

use odict::{
    experimental::term_graph::{is_serialized_archive, ExperimentalCompiledDictionary, Relation},
    schema::Dictionary,
    OpenDictionary,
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
    let compiled = ExperimentalCompiledDictionary::from_dictionary(fixture()).unwrap();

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
fn archive_has_zero_copy_adjacency() {
    let archive = ExperimentalCompiledDictionary::from_dictionary(fixture())
        .unwrap()
        .archive()
        .unwrap();
    let bytes = archive.serialize().unwrap();
    let archived = rkyv::access::<
        odict::experimental::term_graph::ArchivedExperimentalArchive,
        rkyv::rancor::Error,
    >(&bytes)
    .unwrap();

    assert_eq!(archived.terms.len(), archive.terms.len());
    assert_eq!(archived.graph.nodes.len(), archive.graph.nodes.len());
    assert_eq!(archived.graph.edges.len(), archive.graph.edges.len());
    assert!(archived.graph.outgoing[0].len() >= 3);
    assert!(archived.graph.incoming[0].len() >= 2);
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
fn portable_archive_is_odict_owned() {
    let archive = ExperimentalCompiledDictionary::from_dictionary(fixture())
        .unwrap()
        .archive()
        .unwrap();

    assert!(archive.graph.edges.iter().all(|edge| {
        usize::try_from(edge.source).is_ok_and(|index| index < archive.terms.len())
            && usize::try_from(edge.target).is_ok_and(|index| index < archive.terms.len())
    }));
    assert!(archive.graph.edges.iter().all(|edge| match &edge.relation {
        Relation::Redirect { .. } | Relation::Lemma { .. } | Relation::Form { .. } => true,
    }));
}

#[test]
fn exact_lookup_follows_redirects_without_allocating_terms() {
    let compiled = ExperimentalCompiledDictionary::from_dictionary(fixture()).unwrap();

    assert!(compiled
        .resolve_exact("sprint", false, false)
        .unwrap()
        .is_some());
    assert_eq!(
        compiled
            .resolve_exact("dash", true, false)
            .unwrap()
            .unwrap()
            .etymologies
            .len(),
        1
    );
    assert!(compiled
        .resolve_exact("missing", true, false)
        .unwrap()
        .is_none());
    assert!(compiled
        .resolve_exact("RUN", false, true)
        .unwrap()
        .is_some());
    assert!(compiled.resolve_exact("cycle-a", true, false).is_err());
}

#[test]
fn connected_relationships_include_incoming_and_multi_hop_edges() {
    let compiled = ExperimentalCompiledDictionary::from_dictionary(fixture()).unwrap();
    let relationships = compiled.connected_relationships("run").unwrap().unwrap();

    assert_eq!(relationships.len(), 5);
    assert!(relationships
        .iter()
        .any(|edge| edge.source == "dash" && edge.target == "sprint"));
    assert!(relationships
        .iter()
        .any(|edge| edge.source == "sprint" && edge.target == "run"));
    assert!(compiled
        .connected_relationships("missing-term")
        .unwrap()
        .is_none());
}

#[test]
fn feature_uses_graph_archive_for_default_compilation_and_reading() {
    let source = fixture();
    let bytes = source.build().unwrap().to_bytes().unwrap();

    let version_len = u64::from_le_bytes(bytes[5..13].try_into().unwrap()) as usize;
    let content_start = 13 + version_len;
    let content_len =
        u64::from_le_bytes(bytes[content_start..content_start + 8].try_into().unwrap()) as usize;
    let compressed = &bytes[content_start + 8..content_start + 8 + content_len];
    let mut content = Vec::new();
    brotli::Decompressor::new(compressed, 4096)
        .read_to_end(&mut content)
        .unwrap();

    assert!(is_serialized_archive(&content));

    let reopened = OpenDictionary::from_bytes(&bytes).unwrap();
    assert_eq!(reopened.contents().unwrap().deserialize().unwrap(), source);
    assert_eq!(reopened.to_bytes().unwrap(), bytes);
}
