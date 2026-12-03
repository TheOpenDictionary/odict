#[cfg(test)]
mod pronunciation_tests {
    use odict::schema::MediaURL;
    use quick_xml::de::from_str;

    #[test]
    fn test_pronunciation_without_lang() {
        let xml = r#"<pronunciation value="ni hao" />"#;
        let pronunciation: odict::schema::Pronunciation = from_str(xml).unwrap();
        assert!(pronunciation.lang.is_none());
    }

    #[test]
    fn test_pronunciation_with_malformed_lang_is_rejected() {
        let xml = r#"<pronunciation lang="wadegiles" value="Pei-ching" />"#;
        assert!(from_str::<odict::schema::Pronunciation>(xml).is_err());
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
            <pronunciation lang="zh-Latn-pinyin" value="ni hao">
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
        assert_eq!(
            pronunciation.lang.as_ref().unwrap().as_str(),
            "zh-Latn-pinyin"
        );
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
          <pronunciation lang="en-GB-fonipa" value="həˈləʊ wɜːld">
            <url src="./hello.mp3" />
          </pronunciation>
        </example>
        "#;

        let example: odict::schema::Example = from_str(xml).unwrap();
        assert_eq!(example.value, "Hello, world!");
        assert_eq!(example.pronunciations.len(), 1);
        let pronunciation = &example.pronunciations[0];
        assert_eq!(
            pronunciation.lang.as_ref().unwrap().as_str(),
            "en-GB-fonipa"
        );
        assert_eq!(pronunciation.value, "həˈləʊ wɜːld");
        assert_eq!(pronunciation.media.len(), 1);
        assert_eq!(pronunciation.media[0].src, "./hello.mp3");
    }

    #[test]
    fn test_entry_with_multiple_pronunciations() {
        let xml = r#"
        <entry term="你好">
          <ety>
            <pronunciation lang="zh-Latn-pinyin" value="ni hao">
              <url src="./audio1.mp3" />
            </pronunciation>
            <pronunciation lang="zh-fonipa" value="ni˨˩ xɑʊ̯˧˥">
              <url src="./audio2.mp3" />
            </pronunciation>
          </ety>
        </entry>
        "#;

        let entry: odict::schema::Entry = from_str(xml).unwrap();

        assert_eq!(entry.etymologies.len(), 1);
        assert_eq!(entry.etymologies[0].pronunciations.len(), 2);

        let pinyin = &entry.etymologies[0].pronunciations[0];
        assert_eq!(pinyin.lang.as_ref().unwrap().as_str(), "zh-Latn-pinyin");
        assert_eq!(pinyin.value, "ni hao");

        let ipa = &entry.etymologies[0].pronunciations[1];
        assert_eq!(ipa.lang.as_ref().unwrap().as_str(), "zh-fonipa");
        assert_eq!(ipa.value, "ni˨˩ xɑʊ̯˧˥");
    }
}
