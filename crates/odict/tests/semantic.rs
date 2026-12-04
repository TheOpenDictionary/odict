#[cfg(test)]
mod semantic_tests {
    use std::str::FromStr;

    use odict::format::xml::ToXML;
    use odict::schema::{Dictionary, SenseRelationKind};

    const XML: &str = r#"<dictionary>
      <entry term="快い">
        <ety>
          <sense>
            <morphology pos="adj"/>
            <definition value="ほどよい温度で快適な状態である。"/>
            <lexical kind="variant" term="温かい"/>
            <semantic kind="synonym" term="温暖"/>
            <semantic term="ほかほか"/>
          </sense>
        </ety>
      </entry>
    </dictionary>"#;

    #[test]
    fn semantic_relations_parse_and_coexist_with_lexical() {
        let dict = Dictionary::from_str(XML).unwrap();
        let sense = dict.entries.get("快い").unwrap().etymologies[0]
            .senses
            .iter()
            .next()
            .unwrap();

        // semantic and lexical are distinct axes on the same sense
        assert_eq!(sense.lexical.len(), 1);
        assert_eq!(sense.semantic.len(), 2);

        assert_eq!(sense.semantic[0].kind, Some(SenseRelationKind::Synonym));
        assert_eq!(sense.semantic[0].term, "温暖".into());

        // omitted @kind = the generic relation
        assert_eq!(sense.semantic[1].kind, None);
        assert_eq!(sense.semantic[1].term, "ほかほか".into());
    }

    #[test]
    fn semantic_survives_xml_round_trip() {
        let dict = Dictionary::from_str(XML).unwrap();
        let xml = dict.to_xml(false).unwrap();
        assert!(xml.contains("<semantic kind=\"synonym\" term=\"温暖\""));
        assert!(xml.contains("<semantic term=\"ほかほか\""));
    }
}
