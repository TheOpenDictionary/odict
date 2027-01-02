use std::{path::PathBuf, time::Duration};

use anyhow::{bail, Context};
use clap::Args;
use indicatif::{HumanDuration, ProgressBar};
use odict::{
    compile::CompilerOptions,
    fs::infer_path,
    relationships::{Relation, TermRelationship},
    schema::Dictionary,
    CompressOptions,
};

use crate::t;

#[derive(Debug, Args)]
#[command(args_conflicts_with_subcommands = true)]
#[command(flatten_help = true)]
pub struct CompileArgs {
    #[arg(required = true, help = "Path to ODXML file")]
    input: PathBuf,

    #[arg(short, help = "Output path of compiled dictionary")]
    output: Option<PathBuf>,

    #[arg(short, value_parser = clap::value_parser!(u32).range(0..=11), help = "Brotli compression level (between 0 and 11)", default_value_t = 8)]
    quality: u32,

    #[arg(short, value_parser = clap::value_parser!(u32).range(0..=22), help = "Brotli large window size (between 0 and 22)", default_value_t = 22)]
    window_size: u32,

    #[arg(
        long,
        help = "Fail if a `see` or `lemma` names a term that has no entry"
    )]
    strict: bool,
}

/// The most unresolved references to list before summarizing the rest.
const MAX_LISTED: usize = 10;

/// Describes the references that name a term without an entry.
fn describe_unresolved(unresolved: &[TermRelationship<'_>]) -> String {
    let count = unresolved.len();
    let mut lines = vec![match count {
        1 => "1 reference names a term that has no entry:".to_string(),
        _ => format!("{count} references name a term that has no entry:"),
    }];
    for reference in unresolved.iter().take(MAX_LISTED) {
        let kind = match reference.relation {
            Relation::Redirect => "see",
            Relation::Lemma => "lemma",
            Relation::Form { .. } => "form",
        };
        lines.push(format!(
            "  {} -> {} ({kind})",
            reference.source, reference.target
        ));
    }
    if count > MAX_LISTED {
        lines.push(format!("  ...and {} more", count - MAX_LISTED));
    }
    lines.join("\n")
}

pub fn compile(args: &CompileArgs) -> anyhow::Result<()> {
    let CompileArgs {
        input,
        output,
        quality,
        window_size,
        strict,
    } = args;

    let out = output.to_owned().unwrap_or_else(|| infer_path(input));

    let compress_opts = CompressOptions::default()
        .quality(*quality)
        .window_size(*window_size);

    let spinner = ProgressBar::new_spinner();

    spinner.set_message(format!(
        "Compiling {}...",
        input.file_stem().unwrap().to_str().unwrap()
    ));

    spinner.enable_steady_tick(Duration::from_millis(100));

    let duration = t(|| {
        let dictionary = Dictionary::from_path(input)?;
        let unresolved = dictionary.unresolved_references();

        if !unresolved.is_empty() {
            let description = describe_unresolved(&unresolved);
            if *strict {
                bail!(description);
            }
            spinner.suspend(|| {
                eprintln!("warning: {description}");
                eprintln!("These terms are stored as stubs. Pass --strict to fail instead.");
            });
        }

        dictionary
            .build()?
            .to_disk_with_options(
                &out,
                CompilerOptions::default().with_compression(compress_opts),
            )
            .with_context(|| "An error occurred compiling your XML")
    })?;

    spinner.finish_with_message(format!("Compiled in {}!", HumanDuration(duration)));

    Ok(())
}

#[cfg(test)]
mod tests {
    use std::str::FromStr;

    use super::*;

    #[test]
    fn lists_unresolved_references_and_summarizes_the_rest() {
        let entries = (0..12)
            .map(|i| format!(r#"<entry term="a{i}" see="b{i}" />"#))
            .collect::<String>();
        let dictionary = Dictionary::from_str(&format!(
            r#"<dictionary><entry term="run"><ety><sense lemma="move"><form term="ran" /></sense></ety></entry>{entries}</dictionary>"#
        ))
        .unwrap();

        let description = describe_unresolved(&dictionary.unresolved_references());
        let lines = description.lines().collect::<Vec<_>>();

        // The form `ran` has no entry either, but forms aren't reported
        assert_eq!(lines[0], "13 references name a term that has no entry:");
        assert_eq!(lines[1], "  run -> move (lemma)");
        assert_eq!(lines[2], "  a0 -> b0 (see)");
        assert_eq!(lines.len(), 12);
        assert_eq!(lines[11], "  ...and 3 more");
    }
}
