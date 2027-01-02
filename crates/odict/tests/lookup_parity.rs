//! What lookups return, case by case, checked on a dictionary in memory and
//! on the same dictionary compiled. The two share one algorithm and have to
//! agree.

use std::str::FromStr;

use odict::{
    lookup::{LookupOptions, LookupStrategy},
    schema::Dictionary,
    split::SplitOptions,
};

const XML: &str = r#"
<dictionary>
    <entry term="run"><ety><sense pos="v"><definition value="move fast" /></sense></ety></entry>
    <entry term="Run"><ety><sense pos="n"><definition value="a name" /></sense></ety></entry>
    <entry term="über"><ety><sense pos="adv"><definition value="above" /></sense></ety></entry>
    <entry term="sprint" see="run" />
    <entry term="dash" see="sprint" />
    <entry term="ran" see="run"><ety><sense pos="v"><definition value="did run" /></sense></ety></entry>
    <entry term="lost" see="missing" />
    <entry term="shout" see="ÜBER" />
    <entry term="self" see="self" />
    <entry term="cycle-a" see="cycle-b" />
    <entry term="cycle-b" see="cycle-a" />
    <entry term="yell" see="CYCLE-A" />
</dictionary>
"#;

/// A match: the entry's term, and the term it was directed from.
type Match = (&'static str, Option<&'static str>);
type Outcome = Result<Vec<Match>, &'static str>;

const FOLLOW: bool = true;
const INSENSITIVE: bool = true;

/// (query, follow, insensitive, expected)
fn cases() -> Vec<(&'static str, bool, bool, Outcome)> {
    vec![
        // Exact matches and misses
        ("run", !FOLLOW, !INSENSITIVE, Ok(vec![("run", None)])),
        ("nope", !FOLLOW, !INSENSITIVE, Ok(vec![])),
        ("nope", FOLLOW, INSENSITIVE, Ok(vec![])),
        ("", !FOLLOW, !INSENSITIVE, Ok(vec![])),
        ("", FOLLOW, INSENSITIVE, Ok(vec![])),
        ("missing", FOLLOW, INSENSITIVE, Ok(vec![])),
        ("über", !FOLLOW, !INSENSITIVE, Ok(vec![("über", None)])),
        // Case: the fallback is the query in lowercase, and only when asked
        ("RUN", !FOLLOW, !INSENSITIVE, Ok(vec![])),
        ("RUN", !FOLLOW, INSENSITIVE, Ok(vec![("run", None)])),
        ("rUn", !FOLLOW, INSENSITIVE, Ok(vec![("run", None)])),
        ("ÜBER", !FOLLOW, INSENSITIVE, Ok(vec![("über", None)])),
        ("ÜBER", !FOLLOW, !INSENSITIVE, Ok(vec![])),
        // An exact match wins over the lowercase one
        ("Run", !FOLLOW, INSENSITIVE, Ok(vec![("Run", None)])),
        ("Run", !FOLLOW, !INSENSITIVE, Ok(vec![("Run", None)])),
        // Redirects
        ("sprint", !FOLLOW, !INSENSITIVE, Ok(vec![("sprint", None)])),
        (
            "sprint",
            FOLLOW,
            !INSENSITIVE,
            Ok(vec![("run", Some("sprint"))]),
        ),
        (
            "dash",
            FOLLOW,
            !INSENSITIVE,
            Ok(vec![("run", Some("dash"))]),
        ),
        ("DASH", FOLLOW, INSENSITIVE, Ok(vec![("run", Some("dash"))])),
        ("DASH", FOLLOW, !INSENSITIVE, Ok(vec![])),
        // An entry with etymologies of its own is not a redirect
        ("ran", FOLLOW, !INSENSITIVE, Ok(vec![("ran", None)])),
        // A redirect to a term without an entry leads nowhere
        ("lost", FOLLOW, !INSENSITIVE, Ok(vec![])),
        ("lost", !FOLLOW, !INSENSITIVE, Ok(vec![("lost", None)])),
        // A redirect whose target only exists in lowercase
        ("shout", FOLLOW, !INSENSITIVE, Ok(vec![])),
        (
            "shout",
            FOLLOW,
            INSENSITIVE,
            Ok(vec![("über", Some("shout"))]),
        ),
        // Circles are errors, unless a lowercase retry came first: from then
        // on a failure counts as no match
        ("self", !FOLLOW, !INSENSITIVE, Ok(vec![("self", None)])),
        (
            "self",
            FOLLOW,
            !INSENSITIVE,
            Err("Redirect loop detected: self -> self"),
        ),
        ("cycle-a", !FOLLOW, INSENSITIVE, Ok(vec![("cycle-a", None)])),
        (
            "cycle-a",
            FOLLOW,
            INSENSITIVE,
            Err("Redirect loop detected: cycle-a -> cycle-b -> cycle-a"),
        ),
        (
            "cycle-b",
            FOLLOW,
            !INSENSITIVE,
            Err("Redirect loop detected: cycle-b -> cycle-a -> cycle-b"),
        ),
        ("CYCLE-A", FOLLOW, INSENSITIVE, Ok(vec![])),
        ("CYCLE-A", FOLLOW, !INSENSITIVE, Ok(vec![])),
        ("SELF", FOLLOW, INSENSITIVE, Ok(vec![])),
        ("yell", FOLLOW, INSENSITIVE, Ok(vec![])),
        ("yell", FOLLOW, !INSENSITIVE, Ok(vec![])),
    ]
}

fn owned(outcome: Outcome) -> Result<Vec<(String, Option<String>)>, String> {
    outcome
        .map(|matches| {
            matches
                .into_iter()
                .map(|(entry, from)| (entry.to_string(), from.map(str::to_string)))
                .collect()
        })
        .map_err(str::to_string)
}

#[test]
fn lookups_return_the_same_in_memory_and_compiled() {
    let source = Dictionary::from_str(XML).unwrap();
    let compiled = source.build().unwrap();
    let compiled = compiled.contents().unwrap();

    for (query, follow, insensitive, expected) in cases() {
        let options = LookupOptions::default()
            .follow(follow)
            .insensitive(insensitive);
        let case = format!("{query:?} (follow: {follow}, insensitive: {insensitive})");
        let expected = owned(expected);

        let in_memory = source
            .lookup(&vec![query], &options)
            .map(|results| {
                results
                    .into_iter()
                    .map(|r| {
                        (
                            r.entry.term.clone(),
                            r.directed_from.map(|e| e.term.clone()),
                        )
                    })
                    .collect::<Vec<_>>()
            })
            .map_err(|e| e.to_string());
        assert_eq!(in_memory, expected, "in memory: {case}");

        let from_file = compiled
            .lookup(&vec![query], &options)
            .map(|results| {
                results
                    .into_iter()
                    .map(|r| (r.entry.term, r.directed_from.map(|e| e.term)))
                    .collect::<Vec<_>>()
            })
            .map_err(|e| e.to_string());
        assert_eq!(from_file, expected, "compiled: {case}");
    }
}

#[test]
fn whole_entries_come_back_the_same() {
    let source = Dictionary::from_str(XML).unwrap();
    let compiled = source.build().unwrap();
    let compiled = compiled.contents().unwrap();
    let options = LookupOptions::default().follow(true).insensitive(true);

    let expected = source.lookup(&vec!["DASH"], &options).unwrap();
    let actual = compiled.lookup(&vec!["DASH"], &options).unwrap();

    assert_eq!(actual.len(), 1);
    assert_eq!(&actual[0].entry, expected[0].entry);
    assert_eq!(actual[0].directed_from.as_ref(), expected[0].directed_from);
}

#[test]
fn one_failing_query_fails_the_batch() {
    let source = Dictionary::from_str(XML).unwrap();
    let compiled = source.build().unwrap();
    let options = LookupOptions::default().follow(true);
    let queries = vec!["run", "cycle-a", "dash"];

    assert!(source.lookup(&queries, &options).is_err());
    assert!(compiled
        .contents()
        .unwrap()
        .lookup(&queries, &options)
        .is_err());
}

#[test]
fn independent_queries_each_give_their_matches() {
    let source = Dictionary::from_str(XML).unwrap();
    let compiled = source.build().unwrap();
    let compiled = compiled.contents().unwrap();
    let options = LookupOptions::default().follow(true).insensitive(true);
    // More than a handful, so that the compiled results are deserialized on
    // several threads
    let queries = vec![
        "run", "RUN", "Run", "dash", "nope", "sprint", "ran", "lost", "ÜBER", "shout", "", "DASH",
    ];
    let expected = [
        ("run", None),
        ("run", None),
        ("Run", None),
        ("run", Some("dash")),
        ("run", Some("sprint")),
        ("ran", None),
        ("über", None),
        ("über", Some("shout")),
        ("run", Some("dash")),
    ];

    let in_memory: Vec<_> = source
        .lookup(&queries, &options)
        .unwrap()
        .into_iter()
        .map(|r| {
            (
                r.entry.term.clone(),
                r.directed_from.map(|e| e.term.clone()),
            )
        })
        .collect();
    let from_file: Vec<_> = compiled
        .lookup(&queries, &options)
        .unwrap()
        .into_iter()
        .map(|r| (r.entry.term, r.directed_from.map(|e| e.term)))
        .collect();
    let expected: Vec<_> = expected
        .iter()
        .map(|(entry, from)| (entry.to_string(), from.map(str::to_string)))
        .collect();

    assert_eq!(in_memory, expected);
    assert_eq!(from_file, expected);
}

#[test]
fn splitting_returns_the_same_in_memory_and_compiled() {
    let source = Dictionary::from_str(XML).unwrap();
    let compiled = source.build().unwrap();
    let compiled = compiled.contents().unwrap();

    // (query, follow, insensitive, the terms of the matches)
    let cases: [(&str, bool, bool, &[Match]); 6] = [
        (
            "rundash",
            !FOLLOW,
            !INSENSITIVE,
            &[("run", None), ("dash", None)],
        ),
        (
            "rundash",
            FOLLOW,
            !INSENSITIVE,
            &[("run", None), ("run", Some("dash"))],
        ),
        ("RUNDASH", !FOLLOW, !INSENSITIVE, &[]),
        (
            "RUNDASH",
            !FOLLOW,
            INSENSITIVE,
            &[("run", None), ("dash", None)],
        ),
        (
            "Rundash",
            !FOLLOW,
            INSENSITIVE,
            &[("Run", None), ("dash", None)],
        ),
        (
            "überxxrun",
            !FOLLOW,
            !INSENSITIVE,
            &[("über", None), ("run", None)],
        ),
    ];

    for (query, follow, insensitive, expected) in cases {
        let case = format!("{query:?} (follow: {follow}, insensitive: {insensitive})");
        let expected = owned(Ok(expected.to_vec())).unwrap();
        let split = SplitOptions::default()
            .threshold(2)
            .follow(follow)
            .insensitive(insensitive);
        let lookup = LookupOptions::default()
            .strategy(LookupStrategy::Split(2))
            .follow(follow)
            .insensitive(insensitive);

        let in_memory: Vec<_> = source
            .split(&vec![query], &split)
            .unwrap()
            .into_iter()
            .map(|r| {
                (
                    r.entry.term.clone(),
                    r.directed_from.map(|e| e.term.clone()),
                )
            })
            .collect();
        assert_eq!(in_memory, expected, "in memory: {case}");

        let from_file = |results: Vec<odict::lookup::LookupResult<odict::schema::Entry>>| {
            results
                .into_iter()
                .map(|r| (r.entry.term, r.directed_from.map(|e| e.term)))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            from_file(compiled.split(&vec![query], &split).unwrap()),
            expected,
            "compiled: {case}"
        );
        // A lookup that finds nothing whole falls back to the same split
        assert_eq!(
            from_file(compiled.lookup(&vec![query], &lookup).unwrap()),
            expected,
            "compiled lookup: {case}"
        );
    }
}
