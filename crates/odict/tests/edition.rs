#[cfg(test)]
mod edition_tests {
    use odict::format::xml::ToXML;
    use odict::schema::{Dictionary, Edition};
    use std::str::FromStr;

    #[test]
    fn declared_edition_round_trips_through_xml() {
        let dict =
            Dictionary::from_str(r#"<dictionary edition="2026-06"><entry term="x"/></dictionary>"#)
                .unwrap();

        assert_eq!(dict.edition, Some(Edition::parse("2026-06").unwrap()));
        // A declared, known edition resolves to itself.
        assert_eq!(
            dict.resolve_edition().unwrap(),
            Edition::parse("2026-06").unwrap()
        );
        // It survives a serialize round-trip.
        assert!(dict.to_xml(false).unwrap().contains(r#"edition="2026-06""#));
    }

    #[test]
    fn omitted_edition_resolves_to_earliest() {
        let dict = Dictionary::from_str(r#"<dictionary><entry term="x"/></dictionary>"#).unwrap();

        // Omitted stays omitted on the wire ...
        assert_eq!(dict.edition, None);
        // ... but resolves to the earliest edition (ADR-0000).
        assert_eq!(dict.resolve_edition().unwrap(), Edition::earliest());
        assert!(!dict.to_xml(false).unwrap().contains("edition="));
    }

    #[test]
    fn compiler_stamps_resolved_edition_into_the_archive() {
        // An omitted edition is concrete provenance once compiled: the archive
        // carries the resolved (earliest) edition, never `None` (ADR-0000).
        let dict = Dictionary::from_str(r#"<dictionary><entry term="x"/></dictionary>"#).unwrap();
        assert_eq!(dict.edition, None);

        let stamped = dict
            .build()
            .unwrap()
            .contents()
            .unwrap()
            .deserialize()
            .unwrap();
        assert_eq!(stamped.edition, Some(Edition::earliest()));
    }

    #[test]
    fn compiler_rejects_an_unknown_declared_edition() {
        // A declared-but-unknown edition is non-conformant — compilation errors
        // rather than silently passing it through.
        let dict =
            Dictionary::from_str(r#"<dictionary edition="1999-01"><entry term="x"/></dictionary>"#)
                .unwrap();
        assert!(dict.build().is_err());
    }
}
