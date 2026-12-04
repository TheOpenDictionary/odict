#[cfg(test)]
mod merge_tests {

    use odict::{
        entryset,
        schema::{
            Definition, DefinitionType, Dictionary, Entry, Etymology, Morphology, Sense, Upos, ID,
        },
        senseset,
    };

    #[test]
    fn test_merge() {
        let dict1 = Dictionary {
            id: ID::new(),
            name: None,
            bcp47: Default::default(),
            entries: entryset![Entry {
                rank: None,
                media: vec![],
                term: "dog".to_string(),
                see_also: None,
                etymologies: vec![Etymology {
                    id: None,
                    description: None,
                    pronunciations: vec![],
                    senses: senseset![Sense {
                        tags: vec![],
                        translations: vec![],
                        lexical: vec![],
                        usage: None,
                        morphology: Some(Morphology {
                            pos: Some(Upos::Noun),
                            ..Default::default()
                        }),
                        semantic: vec![],
                        lemma: None,
                        definitions: vec![DefinitionType::Definition(Definition {
                            id: None,
                            value: "some definition".into(),
                            examples: vec![],
                            notes: vec![],
                        })],
                    }]
                }]
            }],
        };

        let dict2 = Dictionary {
            id: ID::new(),
            name: None,
            bcp47: Default::default(),
            entries: entryset! {
              Entry {
                  rank: None,
                  media: vec![],
                  see_also: None,
                  term: "cat".to_string(),
                  etymologies: vec![Etymology {
                    id: None,
                    pronunciations: vec![],
                    description: None,
                      senses: senseset! [
                          Sense {
                              tags: vec![],
                              morphology: Some(Morphology { pos: Some(Upos::Noun), ..Default::default() }),
                              lexical: vec![], usage: None,
                              semantic: vec![],
                              translations: vec![],
                              lemma: None,
                              definitions: vec![
                                DefinitionType::Definition(
                                  Definition {
                                    id: None,
                                    value: "some other definition".into(),
                                    examples: vec![],
                                    notes: vec![],
                                }
                              )
                            ],
                          },
                      ]
                  }],
              },
            },
        };

        let expected = Dictionary {
            id: ID::new(),
            name: None,
            bcp47: Default::default(),
            entries: entryset![
                Entry {
                    term: "dog".to_string(),
                    etymologies: vec![Etymology {
                        senses: senseset![Sense {
                            morphology: Some(Morphology {
                                pos: Some(Upos::Noun),
                                ..Default::default()
                            }),
                            definitions: vec![DefinitionType::Definition(Definition {
                                id: None,
                                value: "some definition".into(),
                                examples: vec![],
                                notes: vec![],
                            })],
                            ..Sense::default()
                        }],
                        ..Etymology::default()
                    }],
                    ..Entry::default()
                },
                Entry {
                    term: "cat".to_string(),
                    etymologies: vec![Etymology {
                        senses: senseset![Sense {
                            morphology: Some(Morphology {
                                pos: Some(Upos::Noun),
                                ..Default::default()
                            }),
                            definitions: vec![DefinitionType::Definition(Definition {
                                id: None,
                                value: "some other definition".into(),
                                examples: vec![],
                                notes: vec![],
                            })],
                            ..Sense::default()
                        }],
                        ..Etymology::default()
                    }],
                    ..Entry::default()
                },
            ],
        };

        let mut result = dict1;

        result.merge(&dict2);
        result.id = expected.id.clone(); // Prevent failures based solely on UUIDs

        assert_eq!(expected, result);
    }
}
