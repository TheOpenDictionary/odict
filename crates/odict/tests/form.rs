#[cfg(test)]
mod lexical_tests {
    use odict::schema::LexicalKind;
    use quick_xml::de::from_str;

    #[test]
    fn test_lexical_kind_serialization() {
        let kind = LexicalKind::Inflection;
        let serialized = serde_json::to_string(&kind).unwrap();

        assert_eq!(serialized, "\"inflection\"");

        let deserialized: LexicalKind = serde_json::from_str("\"inflection\"").unwrap();

        assert!(matches!(deserialized, LexicalKind::Inflection));

        let _expected = LexicalKind::Other("third-person".into());

        let deserialized: LexicalKind = serde_json::from_str("\"third-person\"").unwrap();

        assert!(matches!(deserialized, _expected));
    }

    #[test]
    fn test_parse_entry_with_lexical() {
        // `<form>` → `<lexical>` (ADR-0003): a typed cross-entry relation.
        let xml = r#"
        <entry term="most">
          <ety>
            <sense>
              <lexical kind="inflection" term="most" />
            </sense>
          </ety>
        </entry>
        "#;

        let entry: odict::schema::Entry = from_str(xml).unwrap();

        assert_eq!(entry.term, "most");
        assert_eq!(entry.etymologies.len(), 1);

        let sense = entry.etymologies[0].senses.iter().next().unwrap();
        assert_eq!(sense.lexical.len(), 1);

        let rel = &sense.lexical[0];
        assert!(matches!(rel.kind, Some(LexicalKind::Inflection)));
        assert_eq!(rel.term, "most".into());
    }

    #[test]
    fn test_entry_with_multiple_lexical_relations() {
        let xml = r#"
          <entry term="run">
              <ety>
                <sense>
                  <lexical kind="inflection" term="ran" />
                  <lexical kind="inflection" term="running" />
                </sense>
              </ety>
            </entry>
        "#;

        let entry: odict::schema::Entry = from_str(xml).unwrap();

        assert_eq!(entry.etymologies.len(), 1);
        assert_eq!(entry.etymologies[0].senses.len(), 1);

        let sense = entry.etymologies[0].senses.iter().next();

        assert!(sense.is_some());
        assert_eq!(sense.unwrap().lexical.len(), 2);

        let first = &sense.unwrap().lexical[0];
        assert!(matches!(first.kind, Some(LexicalKind::Inflection)));
        assert_eq!(first.term, "ran".into());

        let second = &sense.unwrap().lexical[1];
        assert!(matches!(second.kind, Some(LexicalKind::Inflection)));
        assert_eq!(second.term, "running".into());
    }

    #[test]
    fn test_lexical_with_qualifier_and_note() {
        // ADR-0003: an optional @qualifier refines a coarse kind; a <note> is a
        // short applicability hint on a gloss-less linked form.
        let xml = r#"
        <entry term="UK">
          <ety>
            <sense>
              <lexical kind="abbreviation" qualifier="initialism" term="United Kingdom">
                <note value="chiefly in addresses" />
              </lexical>
            </sense>
          </ety>
        </entry>
        "#;

        let entry: odict::schema::Entry = from_str(xml).unwrap();
        let rel = &entry.etymologies[0].senses.iter().next().unwrap().lexical[0];

        assert!(matches!(rel.kind, Some(LexicalKind::Abbreviation)));
        assert_eq!(
            rel.qualifier,
            Some(odict::schema::LexicalQualifier::Initialism)
        );
        assert_eq!(rel.note.as_ref().unwrap().value, "chiefly in addresses");
    }
}
