mod helpers;

#[cfg(test)]
mod index_tests {

    use insta::assert_snapshot;
    use odict::format::json::ToJSON;
    use odict::index::IndexOptions;
    use odict::schema::{Dictionary, Entry};
    use odict::search::SearchOptions;
    use std::str::FromStr;
    use tempfile::TempDir;

    use crate::helpers::EXAMPLE_DICT_1;

    #[test]
    fn test_search() {
        let dict = EXAMPLE_DICT_1.contents().unwrap().deserialize().unwrap();
        let dir = ".odict/.idx";

        dict.index(IndexOptions::default().dir(dir)).unwrap();

        let result = dict
            .search("a dog", SearchOptions::default().dir(dir))
            .expect("Search failed");

        assert_snapshot!(result.to_json(true).unwrap());
    }

    fn bank(definition: &str) -> Dictionary {
        Dictionary::from_str(&format!(
            r#"<dictionary id="bank">
              <entry term="bank">
                <ety><sense pos="n"><definition value="{definition}" /></sense></ety>
              </entry>
            </dictionary>"#
        ))
        .unwrap()
    }

    fn terms(entries: Vec<Entry>) -> Vec<String> {
        entries.into_iter().map(|entry| entry.term).collect()
    }

    #[test]
    fn an_index_from_another_version_of_the_dictionary_is_rejected() {
        let dir = TempDir::new().unwrap();
        let old = bank("A financial institution").build().unwrap();
        let new = bank("The side of a river").build().unwrap();

        old.contents()
            .unwrap()
            .index(IndexOptions::default().dir(dir.path()))
            .unwrap();

        let error = new
            .contents()
            .unwrap()
            .search(
                "financial",
                SearchOptions::default().dir(dir.path()).threshold(0),
            )
            .unwrap_err();

        assert!(matches!(error, odict::Error::StaleIndex(_)), "{error}");
    }

    #[test]
    fn autoindex_replaces_an_index_from_another_version() {
        let dir = TempDir::new().unwrap();
        let old = bank("A financial institution").build().unwrap();
        let new = bank("The side of a river").build().unwrap();
        let new = new.contents().unwrap();
        let options = || {
            SearchOptions::default()
                .dir(dir.path())
                .threshold(0)
                .autoindex(true)
        };

        old.contents()
            .unwrap()
            .index(IndexOptions::default().dir(dir.path()))
            .unwrap();

        assert!(new.search("financial", options()).unwrap().is_empty());
        assert_eq!(terms(new.search("river", options()).unwrap()), ["bank"]);
    }

    #[test]
    fn a_dictionary_and_its_compiled_form_share_an_index() {
        let dir = TempDir::new().unwrap();
        let source = bank("A financial institution");
        let compiled = source.build().unwrap();

        source
            .index(IndexOptions::default().dir(dir.path()))
            .unwrap();

        let found = compiled
            .contents()
            .unwrap()
            .search(
                "financial",
                SearchOptions::default().dir(dir.path()).threshold(0),
            )
            .unwrap();

        assert_eq!(terms(found), ["bank"]);
    }
}
