#[cfg(test)]
mod usage_tests {
    use std::str::FromStr;

    use odict::format::xml::ToXML;
    use odict::schema::{Dictionary, LexicalKind};

    /// The full ADR-0003 example sense: morphology + usage sub-axes (including
    /// diatopic `<geographic>`) + a typed `<lexical>` variant relation.
    const XML: &str = r#"<dictionary>
      <entry term="colour">
        <ety>
          <sense>
            <morphology pos="noun"/>
            <usage>
              <socioCultural>slang</socioCultural>
              <domain>medicine</domain>
              <domain>law</domain>
              <geographic bcp47="en-GB">British</geographic>
              <usg type="someNewAxis">x</usg>
            </usage>
            <definition value="the property of an object producing different sensations on the eye"/>
            <lexical kind="variant" term="color"/>
          </sense>
        </ety>
      </entry>
    </dictionary>"#;

    #[test]
    fn usage_axis_round_trips() {
        let dict = Dictionary::from_str(XML).unwrap();
        let sense = dict.entries.get("colour").unwrap().etymologies[0]
            .senses
            .iter()
            .next()
            .unwrap();

        let usage = sense.usage.as_ref().expect("sense has usage");
        assert_eq!(usage.values("socioCultural"), vec!["slang"]);
        assert_eq!(usage.values("domain"), vec!["medicine", "law"]);

        // geographic: @bcp47 authoritative, text is display
        let geo = usage.geographic();
        assert_eq!(geo[0].bcp47.as_str(), "en-GB");
        assert_eq!(geo[0].display, "British");

        // open-tail sub-axis preserved
        assert_eq!(usage.values("someNewAxis"), vec!["x"]);

        // the lexical variant relation
        let rel = &sense.lexical[0];
        assert!(matches!(rel.kind, Some(LexicalKind::Variant)));
        assert_eq!(rel.term, "color".into());
    }

    #[test]
    fn usage_survives_xml_serialization() {
        let dict = Dictionary::from_str(XML).unwrap();
        let xml = dict.to_xml(false).unwrap();

        assert!(xml.contains("<usage>"));
        assert!(xml.contains("<socioCultural>slang</socioCultural>"));
        assert!(xml.contains("<domain>medicine</domain>"));
        assert!(xml.contains("<geographic bcp47=\"en-GB\">British</geographic>"));
        assert!(xml.contains("<lexical kind=\"variant\" term=\"color\""));
    }
}
