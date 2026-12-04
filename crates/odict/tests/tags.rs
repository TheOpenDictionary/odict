use odict::schema::{
    Entry, EntryRef, LexicalKind, LexicalRelation, Morphology, Sense, SenseSet, Upos,
};

/// A `<lexical>` relation carrying only a term, kind and tags.
fn lexical(term: &str, kind: LexicalKind, tags: Vec<String>) -> LexicalRelation {
    LexicalRelation {
        term: EntryRef(term.to_string()),
        kind: Some(kind),
        qualifier: None,
        morphology: None,
        usage: None,
        note: None,
        tags,
    }
}

fn noun_sense() -> Sense {
    Sense {
        morphology: Some(Morphology {
            pos: Some(Upos::Noun),
            ..Default::default()
        }),
        ..Default::default()
    }
}

#[test]
fn test_form_tags_serialization() {
    let form = lexical(
        "word",
        LexicalKind::Inflection,
        vec!["possessive".to_string(), "archaic".to_string()],
    );

    let xml = quick_xml::se::to_string(&form).unwrap();

    assert!(xml.contains("<tag>possessive</tag>"));
    assert!(xml.contains("<tag>archaic</tag>"));

    let deserialized: LexicalRelation = quick_xml::de::from_str(&xml).unwrap();

    assert_eq!(deserialized.tags.len(), 2);
    assert!(deserialized.tags.contains(&"possessive".to_string()));
    assert!(deserialized.tags.contains(&"archaic".to_string()));
}

#[test]
fn test_sense_tags_serialization() {
    let sense = Sense {
        tags: vec!["informal".to_string(), "slang".to_string()],
        ..noun_sense()
    };

    let xml = quick_xml::se::to_string(&sense).unwrap();

    assert!(xml.contains("<tag>informal</tag>"));
    assert!(xml.contains("<tag>slang</tag>"));

    let deserialized: Sense = quick_xml::de::from_str(&xml).unwrap();

    assert_eq!(deserialized.tags.len(), 2);
    assert!(deserialized.tags.contains(&"informal".to_string()));
    assert!(deserialized.tags.contains(&"slang".to_string()));
}

#[test]
fn test_empty_tags() {
    let form = lexical("word", LexicalKind::Inflection, vec![]);

    let xml = quick_xml::se::to_string(&form).unwrap();

    // Empty tags should be skipped in serialization
    assert!(!xml.contains("<tag"));

    let deserialized: LexicalRelation = quick_xml::de::from_str(&xml).unwrap();
    assert_eq!(deserialized.tags.len(), 0);
}

#[test]
fn test_form_with_tags() {
    let form = lexical("words", LexicalKind::Inflection, vec!["plural".to_string()]);

    let sense = Sense {
        lexical: vec![form],
        ..noun_sense()
    };

    let mut senses = SenseSet::new();
    senses.insert(sense);

    let etymology = odict::schema::Etymology {
        id: None,
        pronunciations: vec![],
        description: None,
        senses,
    };

    let entry = Entry {
        media: vec![],
        rank: None,
        term: "word".to_string(),
        see_also: None,
        etymologies: vec![etymology],
    };

    let xml = quick_xml::se::to_string(&entry).unwrap();

    assert!(xml.contains("<lexical"));
    assert!(xml.contains("<tag>plural</tag>"));

    let deserialized: Entry = quick_xml::de::from_str(&xml).unwrap();

    let sense = deserialized.etymologies[0].senses.iter().next().unwrap();
    assert_eq!(sense.lexical[0].tags.len(), 1);
    assert_eq!(sense.lexical[0].tags[0], "plural");
}

#[test]
fn test_forms_in_sense() {
    let form1 = lexical("words", LexicalKind::Inflection, vec!["plural".to_string()]);
    let form2 = lexical("worded", LexicalKind::Inflection, vec!["past".to_string()]);

    let sense = Sense {
        lexical: vec![form1, form2],
        ..noun_sense()
    };

    let xml = quick_xml::se::to_string(&sense).unwrap();

    assert!(xml.contains("<lexical"));
    assert!(xml.contains("<tag>plural</tag>"));
    assert!(xml.contains("<tag>past</tag>"));

    let deserialized: Sense = quick_xml::de::from_str(&xml).unwrap();

    assert_eq!(deserialized.lexical.len(), 2);
    assert_eq!(deserialized.lexical[0].tags.len(), 1);
    assert_eq!(deserialized.lexical[0].tags[0], "plural");
    assert_eq!(deserialized.lexical[1].tags.len(), 1);
    assert_eq!(deserialized.lexical[1].tags[0], "past");
}
