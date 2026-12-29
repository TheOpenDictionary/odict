use std::str::FromStr;

use odict::{graph::Relation, lookup::LookupOptions, schema::Dictionary, OpenDictionary};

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
fn reconstruction_preserves_relationships() {
    let source = fixture();

    assert_eq!(round_trip(&source), source);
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
                    .map(|result| (result.entry, result.directed_from))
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
    assert!(dictionary.resolve("missing").unwrap().is_none());
    assert!(dictionary.resolve("ran").unwrap().is_none());
    assert!(!dictionary.contains("ran"));
    assert!(dictionary.contains("lost"));

    let lost = dictionary.resolve("lost").unwrap().unwrap();
    assert_eq!(lost.term, "lost");
    assert_eq!(lost.see_also.as_deref(), Some("missing"));

    let entries = dictionary
        .entries()
        .collect::<odict::Result<Vec<_>>>()
        .unwrap();
    assert_eq!(entries.len(), 6);
    assert_eq!(entries[3], lost);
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

#[test]
fn connected_relationships_keep_their_kind() {
    let compiled = fixture().build().unwrap();
    let dictionary = compiled.contents().unwrap();
    let relationships = dictionary.connected_relationships("ran").unwrap().unwrap();
    let kinds = |target: &str| {
        relationships
            .iter()
            .filter(|edge| edge.source == "run" && edge.target == target)
            .map(|edge| edge.relation.clone())
            .collect::<Vec<_>>()
    };

    assert_eq!(kinds("run"), [Relation::Lemma]);
    assert!(matches!(
        &kinds("ran")[..],
        [Relation::Form { tags, .. }] if tags == &["past"]
    ));
}

#[test]
fn compiled_files_survive_a_round_trip() {
    let source = fixture();
    let bytes = source.build().unwrap().to_bytes().unwrap();
    let reopened = OpenDictionary::from_bytes(&bytes).unwrap();

    assert_eq!(reopened.contents().unwrap().deserialize().unwrap(), source);
    assert_eq!(reopened.to_bytes().unwrap(), bytes);
}

#[test]
fn views_read_entries_without_deserializing_them() {
    let compiled = fixture().build().unwrap();
    let contents = compiled.contents().unwrap();

    let run = contents.view("run").unwrap();
    let sense = &run.entry().etymologies[0].senses[0];

    assert_eq!(run.term(), "run");
    assert_eq!(sense.definitions.len(), 1);
    assert_eq!(run.term_at(sense.lemma.as_ref().unwrap()).unwrap(), "run");
    assert_eq!(run.term_at(&sense.forms[0].term).unwrap(), "ran");
    assert_eq!(run.deserialize().unwrap(), fixture().entries[0]);

    // Terms that entries only refer to have no entry of their own
    assert!(contents.view("ran").is_none());
    assert!(contents.view("nowhere").is_none());

    let terms: Vec<&str> = contents.views().map(|view| view.term()).collect();
    assert_eq!(
        terms,
        ["cycle-a", "cycle-b", "dash", "lost", "run", "sprint"]
    );
}

#[test]
fn views_follow_links_to_other_entries() {
    let compiled = fixture().build().unwrap();
    let contents = compiled.contents().unwrap();

    let sprint = contents.view("sprint").unwrap();
    let see = sprint.entry().see_also.as_ref().unwrap();

    assert_eq!(sprint.term_at(see).unwrap(), "run");
    assert_eq!(sprint.entry_at(see).unwrap().term(), "run");

    // "missing" is named by a link, but has no entry
    let lost = contents.view("lost").unwrap();
    let see = lost.entry().see_also.as_ref().unwrap();

    assert_eq!(lost.term_at(see).unwrap(), "missing");
    assert!(lost.entry_at(see).is_none());
}

#[test]
fn borrowed_lookups_find_the_same_entries_as_owned_ones() {
    let compiled = fixture().build().unwrap();
    let contents = compiled.contents().unwrap();
    let queries = vec!["dash", "run", "nowhere"];
    let options = LookupOptions::default().follow(true);

    let owned = contents.lookup(&queries, &options).unwrap();
    let borrowed = contents.lookup_views(&queries, &options).unwrap();

    assert_eq!(borrowed.len(), owned.len());

    for (borrowed, owned) in borrowed.iter().zip(&owned) {
        assert_eq!(borrowed.entry.deserialize().unwrap(), owned.entry);
        assert_eq!(
            borrowed.directed_from.map(|view| view.term().to_string()),
            owned.directed_from.as_ref().map(|entry| entry.term.clone())
        );
    }

    let split = contents
        .split_views(&vec!["dashrun"], odict::split::SplitOptions::default())
        .unwrap();
    let terms: Vec<&str> = split.iter().map(|result| result.entry.term()).collect();

    assert_eq!(terms, ["dash", "run"]);
}
