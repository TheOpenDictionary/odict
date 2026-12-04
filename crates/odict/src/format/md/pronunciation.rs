use crate::schema::{Entry, Pronunciation};

pub fn write_pronunciation(
    lines: &mut Vec<String>,
    pronunciation: &Pronunciation,
    _entry: &Entry, // Prefix with underscore to indicate intentional non-use
) -> crate::Result<()> {
    // Show the BCP 47 tag as the label, unless it's the undetermined default.
    let tag = pronunciation.bcp47.as_str();
    if tag.is_empty() || tag == crate::schema::UND {
        lines.push(pronunciation.value.to_string());
    } else {
        lines.push(format!("*{}:* {}", tag, pronunciation.value));
    }

    // Add URLs as markdown links if they exist
    if !pronunciation.media.is_empty() {
        let url_lines: Vec<String> = pronunciation
            .media
            .iter()
            .map(|url| {
                let desc = url.description.as_deref().unwrap_or("Audio");
                format!("- [{}]({})", desc, url.src)
            })
            .collect();

        lines.push(String::new()); // Empty line
        lines.push(String::from("*Audio:*"));
        lines.extend(url_lines);
        lines.push(String::new()); // Another empty line
    }

    Ok(())
}
