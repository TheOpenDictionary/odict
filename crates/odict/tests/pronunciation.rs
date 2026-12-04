#[cfg(test)]
mod pronunciation_tests {
    use odict::schema::{Bcp47, MediaURL};
    use quick_xml::de::from_str;

    #[test]
    fn test_bcp47_legacy_token_normalization() {
        // Legacy tokens normalize to canonical BCP 47 on construction (ADR-0001).
        assert_eq!(Bcp47::parse("ipa").unwrap().as_str(), "und-fonipa");
        assert_eq!(Bcp47::parse("pinyin").unwrap().as_str(), "cmn-Latn-pinyin");
        assert_eq!(
            Bcp47::parse("jyutping").unwrap().as_str(),
            "yue-Latn-jyutping"
        );

        // An already-canonical tag passes through untouched.
        assert_eq!(Bcp47::parse("en-GB").unwrap().as_str(), "en-GB");

        // The legacy free-form `Other` spelling `wadegiles` is malformed BCP 47
        // (9-char primary subtag) and is rejected at the boundary; the IANA
        // subtag is `wadegile` (carried as `cmn-Latn-wadegile`).
        assert!(Bcp47::parse("wadegiles").is_err());
        assert!(Bcp47::parse("cmn-Latn-wadegile").is_ok());

        // Subtag-membership filter, not whole-tag equality.
        assert!(Bcp47::parse("cmn-Latn-pinyin")
            .unwrap()
            .has_subtag("pinyin"));
        assert!(!Bcp47::parse("cmn-Latn-pinyin")
            .unwrap()
            .has_subtag("jyutping"));
    }

    #[test]
    fn test_media_url_validation() {
        let valid_urls = vec![
            "https://example.com/audio.mp3",
            "http://localhost:8080/audio.mp3",
            "./relative/path.mp3",
            "/absolute/path.mp3",
        ];

        for url in valid_urls {
            let media_url = MediaURL::new(url);
            assert!(media_url.validate().is_ok());
        }

        let invalid_url = "not://a.valid/url";
        let media_url = MediaURL::new(invalid_url);
        assert!(media_url.validate().is_err());
    }

    #[test]
    fn test_parse_entry_with_pronunciation() {
        let xml = r#"
        <entry term="你好">
          <ety>
            <pronunciation kind="pinyin" value="ni hao">
              <url src="./audio.mp3" type="audio/mpeg" />
            </pronunciation>
          </ety>
        </entry>
        "#;

        let entry: odict::schema::Entry = from_str(xml).unwrap();

        assert_eq!(entry.term, "你好");
        assert_eq!(entry.etymologies.len(), 1);
        assert_eq!(entry.etymologies[0].pronunciations.len(), 1);

        let pronunciation = &entry.etymologies[0].pronunciations[0];
        // Legacy `kind="pinyin"` input alias normalizes to canonical BCP 47.
        assert_eq!(pronunciation.bcp47.as_str(), "cmn-Latn-pinyin");
        assert_eq!(pronunciation.value, "ni hao");
        assert_eq!(pronunciation.media.len(), 1);
        assert_eq!(pronunciation.media[0].src, "./audio.mp3");
        assert_eq!(
            pronunciation.media[0].mime_type,
            Some("audio/mpeg".to_string())
        );
    }

    #[test]
    fn test_parse_example_with_pronunciation() {
        let xml = r#"
        <example value="Hello, world!">
          <pronunciation kind="ipa" value="həˈləʊ wɜːld">
            <url src="./hello.mp3" />
          </pronunciation>
        </example>
        "#;

        let example: odict::schema::Example = from_str(xml).unwrap();
        assert_eq!(example.value, "Hello, world!");
        assert_eq!(example.pronunciations.len(), 1);
        let pronunciation = &example.pronunciations[0];
        assert_eq!(pronunciation.bcp47.as_str(), "und-fonipa");
        assert_eq!(pronunciation.value, "həˈləʊ wɜːld");
        assert_eq!(pronunciation.media.len(), 1);
        assert_eq!(pronunciation.media[0].src, "./hello.mp3");
    }

    #[test]
    fn test_entry_with_multiple_pronunciations() {
        let xml = r#"
        <entry term="你好">
          <ety>
            <pronunciation kind="pinyin" value="ni hao">
              <url src="./audio1.mp3" />
            </pronunciation>
            <pronunciation kind="ipa" value="ni˨˩ xɑʊ̯˧˥">
              <url src="./audio2.mp3" />
            </pronunciation>
          </ety>
        </entry>
        "#;

        let entry: odict::schema::Entry = from_str(xml).unwrap();

        assert_eq!(entry.etymologies.len(), 1);
        assert_eq!(entry.etymologies[0].pronunciations.len(), 2);

        let pinyin = &entry.etymologies[0].pronunciations[0];
        assert_eq!(pinyin.bcp47.as_str(), "cmn-Latn-pinyin");
        assert_eq!(pinyin.value, "ni hao");

        let ipa = &entry.etymologies[0].pronunciations[1];
        assert_eq!(ipa.bcp47.as_str(), "und-fonipa");
        assert_eq!(ipa.value, "ni˨˩ xɑʊ̯˧˥");
    }
}
