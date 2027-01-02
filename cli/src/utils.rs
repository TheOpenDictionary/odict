use std::time::Duration;

use odict::{lookup::LookupResult, schema::Entry};

pub fn t<F>(cb: F) -> anyhow::Result<Duration>
where
    F: FnOnce() -> anyhow::Result<()>,
{
    let start = std::time::Instant::now();

    cb()?;

    let end = std::time::Instant::now();

    Ok(end.duration_since(start))
}

pub fn get_lookup_entries(results: Vec<LookupResult<Entry>>) -> Vec<Entry> {
    results.into_iter().map(|result| result.entry).collect()
}
