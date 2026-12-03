#[cfg(test)]
mod etymon_tests {
    use std::str::FromStr;

    use odict::format::xml::ToXML;
    use odict::schema::{Dictionary, EtymonKind};

    const XML: &str = r#"<dictionary>
      <entry term="Tajik">
        <ety description="From Classical Persian تاجیک.">
          <etymon kind="borrowing" bcp47="fa-Arab" term="تاجیک">
            <transliteration bcp47="fa-Latn" value="tājīk"/>
            <translation lang="en" value="non-Turk"/>
          </etymon>
          <etymon kind="borrowing" bcp47="pal" term="tʾcyk'">
            <transliteration bcp47="pal-Latn" value="tāzīg"/>
          </etymon>
        </ety>
      </entry>
    </dictionary>"#;

    #[test]
    fn etymons_parse_with_language_external_target_and_detail() {
        let dict = Dictionary::from_str(XML).unwrap();
        let ety = &dict.entries.get("Tajik").unwrap().etymologies[0];

        assert_eq!(ety.etymons.len(), 2);

        let first = &ety.etymons[0];
        assert_eq!(first.kind, Some(EtymonKind::Borrowing));
        assert_eq!(first.bcp47.as_str(), "fa-Arab");
        assert_eq!(first.term, "تاجیک");
        assert_eq!(first.transliterations[0].value, "tājīk");
        assert_eq!(first.translations[0].value, "non-Turk");

        // the prose description remains the authoritative full account
        assert!(ety
            .description
            .as_ref()
            .unwrap()
            .contains("Classical Persian"));
    }

    #[test]
    fn etymons_survive_xml_round_trip() {
        let dict = Dictionary::from_str(XML).unwrap();
        let xml = dict.to_xml(false).unwrap();
        assert!(xml.contains("<etymon kind=\"borrowing\" bcp47=\"fa-Arab\" term=\"تاجیک\""));
        assert!(xml.contains("<transliteration bcp47=\"fa-Latn\" value=\"tājīk\""));
    }
}
