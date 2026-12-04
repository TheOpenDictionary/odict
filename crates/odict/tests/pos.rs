#[cfg(test)]
mod pos_tests {
    use std::str::FromStr;

    use odict::{
        format::xml::ToXML,
        schema::{Dictionary, Morphology, Upos},
    };

    /// Parse a one-sense dictionary and return that sense's morphology.
    fn morphology_of(xml: &str) -> Morphology {
        let dict = Dictionary::from_str(xml).unwrap();
        dict.entries.get("dog").unwrap().etymologies[0]
            .senses
            .iter()
            .next()
            .unwrap()
            .morphology
            .clone()
            .expect("sense has morphology")
    }

    #[test]
    fn parses_upos_from_morphology() {
        let m = morphology_of(
            r#"<dictionary><entry term="dog"><ety><sense><morphology pos="noun"/></sense></ety></entry></dictionary>"#,
        );
        assert_eq!(m.pos, Some(Upos::Noun));
    }

    #[test]
    fn legacy_pos_short_code_migrates_to_upos() {
        // The forgiving-input layer maps odict's legacy short codes to UPOS.
        let m = morphology_of(
            r#"<dictionary><entry term="dog"><ety><sense><morphology pos="v"/></sense></ety></entry></dictionary>"#,
        );
        assert_eq!(m.pos, Some(Upos::Verb));
    }

    #[test]
    fn unknown_pos_folds_to_x_not_rejected() {
        let m = morphology_of(
            r#"<dictionary><entry term="dog"><ety><sense><morphology pos="frobnicate"/></sense></ety></entry></dictionary>"#,
        );
        assert_eq!(m.pos, Some(Upos::X));
    }

    #[test]
    fn xpos_and_features_round_trip_through_xml() {
        let xml = r#"<dictionary>
          <entry term="dog">
            <ety>
              <sense>
                <morphology pos="verb">
                  <xpos scheme="https://www.edrdg.org/jmdict">v5b</xpos>
                  <gender>Masc</gender>
                  <case>Acc</case>
                  <case>Dat</case>
                </morphology>
              </sense>
            </ety>
          </entry>
        </dictionary>"#;

        let m = morphology_of(xml);
        assert_eq!(m.pos, Some(Upos::Verb));
        assert_eq!(m.xpos().len(), 1);
        assert_eq!(m.xpos()[0].value, "v5b");
        assert!(m.has_feature("Gender", "Masc"));
        assert_eq!(m.to_conllu_feats(), "Case=Acc,Dat|Gender=Masc");

        // The morphology container survives a serialize round-trip.
        let dict = Dictionary::from_str(xml).unwrap();
        let serialized = dict.to_xml(false).unwrap();
        assert!(serialized.contains("<morphology pos=\"verb\">"));
        assert!(serialized.contains("v5b"));
        assert!(serialized.contains("<gender>Masc</gender>"));
    }
}
