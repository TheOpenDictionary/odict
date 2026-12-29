use clap::Args;
use odict::{download::DictionaryDownloader, LoadOptions, OpenDictionary};

#[derive(Debug, Args)]
#[command(args_conflicts_with_subcommands = true)]
#[command(flatten_help = true)]
pub struct MergeArgs {
    #[arg(
        required = true,
        help = "Path of the dictionary to merge into (unless --output is specified)"
    )]
    destination: String,

    #[arg(required = true, help = "Paths of dictionaries to merge")]
    sources: Vec<String>,

    #[arg(short, long, help = "Separate output path for the compiled dictionary")]
    output: Option<String>,

    #[arg(
        short = 'r',
        long,
        default_value_t = crate::DEFAULT_RETRIES,
        help = "Number of times to retry loading the dictionary (remote-only)"
    )]
    retries: u32,
}

pub async fn merge(args: &MergeArgs) -> anyhow::Result<()> {
    let downloader = DictionaryDownloader::default().with_retries(args.retries);
    let load_opts = LoadOptions::default().with_downloader(downloader);
    let mut dict = OpenDictionary::load_with_options(&args.destination, load_opts.clone())
        .await?
        .contents()?
        .deserialize()?;

    for source in &args.sources {
        let source_dict = OpenDictionary::load_with_options(source, load_opts.clone())
            .await?
            .contents()?
            .deserialize()?;

        let skipped = dict.merge(&source_dict);

        if !skipped.is_empty() {
            eprintln!("warning: {}", describe_skipped(source, &skipped));
        }
    }

    dict.build()?
        .to_disk(args.output.as_ref().unwrap_or(&args.destination))?;

    Ok(())
}

/// The most skipped terms to list before summarizing the rest.
const MAX_LISTED: usize = 10;

/// Describes the entries of a source that a merge left out.
fn describe_skipped(source: &str, skipped: &[String]) -> String {
    let count = skipped.len();
    let entries = if count == 1 { "entry" } else { "entries" };
    let mut terms = skipped
        .iter()
        .take(MAX_LISTED)
        .map(|term| format!("\"{term}\""))
        .collect::<Vec<_>>()
        .join(", ");

    if count > MAX_LISTED {
        terms.push_str(&format!(" and {} more", count - MAX_LISTED));
    }

    format!(
        "{count} {entries} from {source} left out, because the destination already has a different entry for the same term: {terms}"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn describes_skipped_entries_and_summarizes_the_rest() {
        let one = describe_skipped("b.odict", &["run".to_string()]);
        assert_eq!(
            one,
            "1 entry from b.odict left out, because the destination already has a different entry for the same term: \"run\""
        );

        let terms = (0..12).map(|i| format!("t{i}")).collect::<Vec<_>>();
        let many = describe_skipped("b.odict", &terms);
        assert!(many.starts_with("12 entries from b.odict left out"));
        assert!(many.ends_with("\"t9\" and 2 more"));
    }
}
