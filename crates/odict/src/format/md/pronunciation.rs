use crate::schema::{Entry, Pronunciation};

pub fn write_pronunciation(
    lines: &mut Vec<String>,
    pronunciation: &Pronunciation,
    _entry: &Entry, // Prefix with underscore to indicate intentional non-use
) -> crate::Result<()> {
    // Label the value with its language tag, if it has one.
    match &pronunciation.lang {
        Some(lang) => lines.push(format!("*{}:* {}", lang, pronunciation.value)),
        None => lines.push(pronunciation.value.to_string()),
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
