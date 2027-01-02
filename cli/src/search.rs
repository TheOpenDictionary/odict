use clap::Args;
use odict::{
    download::DictionaryDownloader, index::get_default_index_dir, search::SearchOptions,
    LoadOptions, OpenDictionary,
};

use crate::{enums::PrintFormat, print_entries, CLIContext, IndexArgs, DEFAULT_INDEX_MEMORY};

#[derive(Debug, Args)]
#[command(args_conflicts_with_subcommands = true)]
#[command(flatten_help = true)]
pub struct SearchArgs {
    /// Path to a compiled dictionary or an alias
    #[arg(required = true)]
    dictionary: String,

    /// Format in which to print the results
    #[arg(short, long, default_value_t = PrintFormat::JSON)]
    format: PrintFormat,

    /// Creates an index if there is none, or replaces one built from another version of the dictionary
    #[arg(long, default_value_t = false)]
    index: bool,

    /// Search query
    #[arg(required = true)]
    query: String,

    #[arg(
        short = 'r',
        long,
        default_value_t = crate::DEFAULT_RETRIES,
        help = "Number of times to retry loading the dictionary (remote-only)"
    )]
    retries: u32,
}

pub async fn search<'a>(ctx: &mut CLIContext<'a>, args: &SearchArgs) -> anyhow::Result<()> {
    let file = OpenDictionary::load_with_options(
        &args.dictionary,
        LoadOptions::default()
            .with_downloader(DictionaryDownloader::default().with_retries(args.retries)),
    )
    .await?;

    let dict = file.contents()?;

    let index_path = get_default_index_dir().join(dict.id.as_str());

    if args.index && !index_path.exists() {
        build_index(ctx, args, false).await?;
    }

    let results = match dict.search(args.query.as_str(), SearchOptions::default()) {
        // The index is for another version of the dictionary.
        Err(odict::Error::StaleIndex(_)) if args.index => {
            build_index(ctx, args, true).await?;
            dict.search(args.query.as_str(), SearchOptions::default())?
        }
        results => results?,
    };

    print_entries(ctx, results, &args.format)?;

    Ok(())
}

async fn build_index<'a>(
    ctx: &mut CLIContext<'a>,
    args: &SearchArgs,
    overwrite: bool,
) -> anyhow::Result<()> {
    let index_args = IndexArgs {
        dictionary: args.dictionary.clone(),
        directory: None,
        retries: crate::DEFAULT_RETRIES,
        overwrite,
        memory: DEFAULT_INDEX_MEMORY,
    };

    crate::index(ctx, &index_args).await
}
