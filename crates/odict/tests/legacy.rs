//! Deprecated input spellings (ADR-0000 lifecycle step 1): pre-ADR sources keep
//! compiling and read the same as their modern spelling.

use std::str::FromStr;

use odict::format::xml::ToXML;
use odict::schema::{Dictionary, LexicalKind, Sense, Upos, LEGACY_POS_SCHEME};

fn first_sense(xml: &str) -> Sense {
    let dict = Dictionary::from_str(xml).expect("parses");
    let entry = dict.entries.into_iter().next().expect("one entry");
    let ety = entry.etymologies.into_iter().next().expect("one ety");
    ety.senses.into_iter().next().expect("one sense")
}

fn wrap(sense: &str) -> String {
    format!(r#"<dictionary><entry term="t"><ety>{sense}</ety></entry></dictionary>"#)
}

#[test]
fn sense_pos_attribute_reads_as_morphology() {
    let legacy = first_sense(&wrap(r#"<sense pos="n"><definition value="d"/></sense>"#));
    let modern = first_sense(&wrap(
        r#"<sense><morphology pos="NOUN"/><definition value="d"/></sense>"#,
    ));
    assert_eq!(legacy, modern);
    assert_eq!(legacy.upos(), Some(Upos::Noun));
}

#[test]
fn unmapped_legacy_pos_is_kept_as_xpos() {
    let sense = first_sense(&wrap(
        r#"<sense pos="adj_pn"><definition value="d"/></sense>"#,
    ));
    let m = sense.morphology.expect("morphology");
    assert_eq!(m.pos, Some(Upos::X));
    let xpos = m.xpos();
    assert_eq!(xpos.len(), 1);
    assert_eq!(xpos[0].scheme.as_deref(), Some(LEGACY_POS_SCHEME));
    assert_eq!(xpos[0].value, "adj_pn");
}

#[test]
fn explicit_morphology_wins_over_legacy_pos() {
    let sense = first_sense(&wrap(
        r#"<sense pos="n"><morphology pos="VERB"/><definition value="d"/></sense>"#,
    ));
    assert_eq!(sense.upos(), Some(Upos::Verb));
}

#[test]
fn form_reads_as_lexical() {
    let legacy = first_sense(&wrap(
        r#"<sense><definition value="d"/><form kind="conjugation" term="ran"><tag>past</tag></form></sense>"#,
    ));
    let modern = first_sense(&wrap(
        r#"<sense><definition value="d"/><lexical kind="inflection" term="ran"><tag>past</tag></lexical></sense>"#,
    ));
    assert_eq!(legacy, modern);
}

#[test]
fn morphological_form_kinds_become_features() {
    let sense = first_sense(&wrap(
        r#"<sense><definition value="d"/><form kind="plural" term="mice"/><form kind="superlative" term="best"/></sense>"#,
    ));
    let feats: Vec<_> = sense
        .lexical
        .iter()
        .map(|l| {
            assert_eq!(l.kind, Some(LexicalKind::Inflection));
            l.morphology.as_ref().expect("feature").to_conllu_feats()
        })
        .collect();
    assert_eq!(feats, ["Number=Plur", "Degree=Sup"]);
}

#[test]
fn legacy_spellings_are_never_emitted() {
    let dict = Dictionary::from_str(&wrap(
        r#"<sense pos="v"><definition value="d"/><form term="x"/></sense>"#,
    ))
    .unwrap();
    let xml = dict.to_xml(false).unwrap();
    assert!(xml.contains("<morphology"), "{xml}");
    assert!(xml.contains("<lexical"), "{xml}");
    assert!(
        !xml.contains("<form") && !xml.contains(r#"sense pos="#),
        "{xml}"
    );
}
