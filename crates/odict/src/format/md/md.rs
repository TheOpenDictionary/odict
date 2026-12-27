use crate::{graph::CompiledEntry, schema::Entry};

use super::{entry::write_entry, utils::divider};

pub trait ToMarkdown {
    fn to_markdown(self) -> crate::Result<String>;
}

impl<T: AsRef<Entry>> ToMarkdown for T {
    fn to_markdown(self) -> crate::Result<String> {
        write_entry(self.as_ref())
    }
}

impl<T: AsRef<Entry>> ToMarkdown for Vec<T> {
    fn to_markdown(self) -> crate::Result<String> {
        let mut buffer = String::new();

        for entry in self {
            buffer.push_str(&entry.to_markdown()?);
            buffer.push_str(&format!("\n{}\n", divider()));
        }

        Ok(buffer)
    }
}

impl ToMarkdown for CompiledEntry<'_> {
    fn to_markdown(self) -> crate::Result<String> {
        write_entry(&self.deserialize()?)
    }
}

impl ToMarkdown for Vec<CompiledEntry<'_>> {
    fn to_markdown(self) -> crate::Result<String> {
        self.iter()
            .map(CompiledEntry::deserialize)
            .collect::<crate::Result<Vec<Entry>>>()?
            .to_markdown()
    }
}
