//! Checks on a dictionary's terms and the references between them.
//!
//! A term identifies its entry, so two entries can't share one. References are
//! more lenient: a `see`, `lemma` or form may name a term that has no entry. The
//! dictionary still compiles, and the term is stored as a stub that entries can
//! point to but that can't be looked up.
//!
//! A `see` or `lemma` that names such a term is probably a mistake, because it
//! sends the reader to an entry that isn't there.
//! [`Dictionary::unresolved_references`] lists those, so that callers can warn
//! about them or refuse to compile. A form is different: inflected forms
//! usually have no entry of their own, so they are not listed.

use indexmap::IndexSet;

use crate::{
    graph::{Relation, TermRelationship},
    schema::{Dictionary, Entry, EntryRef},
    Error, Result,
};

impl Entry {
    /// Every term this entry refers to, in source order: its `see`, then each
    /// sense's lemma and forms.
    pub(crate) fn references(&self) -> impl Iterator<Item = &EntryRef> {
        let from_senses = self
            .etymologies
            .iter()
            .flat_map(|etymology| etymology.senses.iter())
            .flat_map(|sense| {
                let forms = sense.forms.iter().map(|form| &form.term);
                sense.lemma.iter().chain(forms)
            });
        self.see_also.iter().chain(from_senses)
    }

    /// The same references as [`Entry::references`], in the same order, with
    /// their kind. `LocatedEntry::links` in [`crate::archive`] is the same walk
    /// over a compiled entry.
    fn relationships(&self) -> Vec<TermRelationship<'_>> {
        let source = self.term.as_str();
        let mut relationships = Vec::new();
        if let Some(target) = &self.see_also {
            let relation = Relation::Redirect;
            relationships.push(TermRelationship {
                source,
                target,
                relation,
            });
        }
        for sense in self.etymologies.iter().flat_map(|e| e.senses.iter()) {
            if let Some(target) = &sense.lemma {
                let relation = Relation::Lemma;
                relationships.push(TermRelationship {
                    source,
                    target,
                    relation,
                });
            }
            for form in &sense.forms {
                let target = &form.term;
                let relation = Relation::Form {
                    kind: form.kind.clone(),
                    tags: form.tags.clone(),
                };
                relationships.push(TermRelationship {
                    source,
                    target,
                    relation,
                });
            }
        }
        relationships
    }
}

/// Finds the terms that are used more than once, in order of first repetition.
pub(crate) fn repeated_terms<'a>(terms: impl Iterator<Item = &'a str>) -> Vec<&'a str> {
    let mut seen = IndexSet::new();
    let mut repeated = IndexSet::new();
    for term in terms {
        if !seen.insert(term) {
            repeated.insert(term);
        }
    }
    repeated.into_iter().collect()
}

pub(crate) fn duplicate_terms_message(terms: &[&str]) -> String {
    let quoted = terms
        .iter()
        .map(|term| format!("\"{term}\""))
        .collect::<Vec<_>>();
    format!(
        "Every term can only have one entry, but more than one was found for: {}",
        quoted.join(", ")
    )
}

impl Dictionary {
    /// The terms that more than one entry uses.
    ///
    /// A dictionary that has any can't be compiled. Dictionaries read from XML
    /// never have them, because parsing already fails.
    pub fn duplicate_terms(&self) -> Vec<&str> {
        repeated_terms(self.entries.iter().map(|entry| entry.term.as_str()))
    }

    /// Every `see` and `lemma` that names a term without an entry, in source
    /// order.
    ///
    /// These don't stop the dictionary from compiling. Each such term is stored
    /// as a stub: entries can point to it, but looking it up finds nothing.
    ///
    /// Forms that name a term without an entry are stored the same way, but
    /// are not listed, because that is the usual case for an inflected form.
    pub fn unresolved_references(&self) -> Vec<TermRelationship<'_>> {
        self.entries
            .iter()
            .flat_map(|entry| entry.relationships())
            .filter(|relationship| !matches!(relationship.relation, Relation::Form { .. }))
            .filter(|relationship| !self.entries.contains(relationship.target))
            .collect()
    }

    pub(crate) fn require_unique_terms(&self) -> Result<()> {
        let duplicates = self.duplicate_terms();
        if duplicates.is_empty() {
            Ok(())
        } else {
            Err(Error::DuplicateTerms(duplicate_terms_message(&duplicates)))
        }
    }
}

#[cfg(test)]
mod tests {
    use std::str::FromStr;

    use super::*;

    #[test]
    fn parsing_rejects_entries_that_share_a_term() {
        let different = Dictionary::from_str(
            r#"<dictionary><entry term="a" see="b" /><entry term="b" /><entry term="a" /></dictionary>"#,
        );
        let identical = Dictionary::from_str(
            r#"<dictionary><entry term="a" /><entry term="a" /></dictionary>"#,
        );

        for result in [different, identical] {
            let error = result.unwrap_err().to_string();
            assert!(
                error.contains(r#"more than one was found for: "a""#),
                "{error}"
            );
        }
    }

    #[test]
    fn building_rejects_entries_that_share_a_term() {
        let mut dictionary =
            Dictionary::from_str(r#"<dictionary><entry term="a" /></dictionary>"#).unwrap();
        dictionary.entries.insert(Entry {
            term: "a".into(),
            see_also: Some("b".into()),
            ..Entry::default()
        });

        assert_eq!(dictionary.duplicate_terms(), ["a"]);
        assert!(matches!(
            dictionary.build(),
            Err(Error::DuplicateTerms(message)) if message.contains("\"a\"")
        ));
    }

    #[test]
    fn unresolved_references_are_listed_with_their_kind_except_forms() {
        let dictionary = Dictionary::from_str(
            r#"<dictionary>
                <entry term="run">
                    <ety><sense pos="v" lemma="move">
                        <form term="ran" /><form term="running" kind="inflection" />
                    </sense></ety>
                </entry>
                <entry term="ran" see="run" />
                <entry term="lost" see="missing" />
            </dictionary>"#,
        )
        .unwrap();
        let unresolved = dictionary
            .unresolved_references()
            .into_iter()
            .map(|reference| (reference.source, reference.target, reference.relation))
            .collect::<Vec<_>>();

        // `running` is a form without an entry, which isn't reported
        assert_eq!(unresolved.len(), 2);
        assert_eq!(unresolved[0], ("run", "move", Relation::Lemma));
        assert_eq!(unresolved[1], ("lost", "missing", Relation::Redirect));
        assert!(dictionary.build().is_ok());
    }
}
