use std::collections::{HashMap, HashSet};

use anyhow::bail;
use clap::Args;
use console::style;
use odict::{download::DictionaryDownloader, relationships::Relation, LoadOptions, OpenDictionary};

use crate::CLIContext;

#[derive(Debug, Args)]
#[command(args_conflicts_with_subcommands = true)]
#[command(flatten_help = true)]
pub struct GraphArgs {
    #[arg(required = true, help = "Path to a compiled dictionary")]
    dictionary_path: String,

    #[arg(
        required = true,
        help = "Term whose relationship tree should be printed"
    )]
    term: String,

    #[arg(
        short = 'r',
        long,
        default_value_t = crate::DEFAULT_RETRIES,
        help = "Number of times to retry loading the dictionary (remote-only)"
    )]
    retries: u32,
}

pub async fn graph<'a>(ctx: &mut CLIContext<'a>, args: &GraphArgs) -> anyhow::Result<()> {
    let file = OpenDictionary::load_with_options(
        &args.dictionary_path,
        LoadOptions::default()
            .with_downloader(DictionaryDownloader::default().with_retries(args.retries)),
    )
    .await?;
    let Some(relationships) = file.contents()?.connected_relationships(&args.term)? else {
        bail!("Term not found in dictionary: {}", args.term);
    };

    let mut lexical = Tree::new(TreeKind::Lexical);
    let mut redirects = Tree::new(TreeKind::Redirect);
    for relationship in relationships {
        match relationship.relation {
            Relation::Redirect => {
                redirects.add_edge(relationship.source, relationship.target, None);
            }
            Relation::Lemma => {
                lexical.add_edge(relationship.target, relationship.source, None);
            }
            Relation::Form { kind, tags } => {
                let mut details = kind.iter().map(ToString::to_string).collect::<Vec<_>>();
                if !tags.is_empty() {
                    details.push(format!("tags: {}", tags.join(", ")));
                }
                lexical.add_edge(
                    relationship.source,
                    relationship.target,
                    (!details.is_empty()).then(|| details.join("; ")),
                );
            }
        }
    }

    let mut printed = false;
    for tree in [&lexical, &redirects] {
        for line in tree.render(&args.term) {
            ctx.println(line);
            printed = true;
        }
    }
    if !printed {
        ctx.println(format!("{}", style(&args.term).bold()));
    }

    Ok(())
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum TreeKind {
    Lexical,
    Redirect,
}

/// The relationships of one kind, as each term's children in the order they
/// were added.
#[derive(Debug)]
struct Tree<'a> {
    kind: TreeKind,
    /// Every term that has children, in order of first appearance.
    parents: Vec<&'a str>,
    /// Each child comes with a detail to print beside it, if it has one.
    children: HashMap<&'a str, Vec<(&'a str, Option<String>)>>,
    has_parent: HashSet<&'a str>,
}

impl<'a> Tree<'a> {
    fn new(kind: TreeKind) -> Self {
        Self {
            kind,
            parents: Vec::new(),
            children: HashMap::new(),
            has_parent: HashSet::new(),
        }
    }

    fn add_edge(&mut self, parent: &'a str, child: &'a str, detail: Option<String>) {
        if parent == child {
            return;
        }
        let children = self.children.entry(parent).or_insert_with(|| {
            self.parents.push(parent);
            Vec::new()
        });

        // A term can be related to the same term twice, as a form and as a
        // lemma. It is shown once, with the detail of whichever has one.
        match children.iter_mut().find(|(existing, _)| *existing == child) {
            Some((_, existing_detail)) => {
                if existing_detail.is_none() {
                    *existing_detail = detail;
                }
            }
            None => {
                children.push((child, detail));
                self.has_parent.insert(child);
            }
        }
    }

    /// The lines of the tree. Terms without a parent come first, followed by
    /// any that can only be reached through a cycle.
    fn render(&self, selected: &str) -> Vec<String> {
        let mut lines = Vec::new();
        let mut expanded = HashSet::new();
        let roots = self
            .parents
            .iter()
            .filter(|parent| !self.has_parent.contains(*parent));
        for &start in roots.chain(&self.parents) {
            if !expanded.insert(start) {
                continue;
            }
            lines.push(self.format_term(start, selected));
            let mut path = HashSet::from([start]);
            self.render_children(start, selected, "", &mut path, &mut expanded, &mut lines);
        }
        lines
    }

    fn render_children(
        &self,
        parent: &'a str,
        selected: &str,
        prefix: &str,
        path: &mut HashSet<&'a str>,
        expanded: &mut HashSet<&'a str>,
        lines: &mut Vec<String>,
    ) {
        let Some(children) = self.children.get(parent) else {
            return;
        };
        for (index, (child, detail)) in children.iter().enumerate() {
            let last = index + 1 == children.len();
            let connector = if last { "└── " } else { "├── " };
            let detail = detail
                .as_ref()
                .map(|detail| format!(" {}", style(format!("({detail})")).dim()))
                .unwrap_or_default();
            let cycle = path.contains(child);
            let repeated = expanded.contains(child);
            let suffix = if cycle {
                format!(" {}", style("(cycle)").dim())
            } else if repeated {
                format!(" {}", style("(already shown)").dim())
            } else {
                String::new()
            };
            lines.push(format!(
                "{prefix}{connector}{}{detail}{suffix}",
                self.format_term(child, selected)
            ));

            if cycle || repeated {
                continue;
            }
            expanded.insert(child);
            path.insert(child);
            let child_prefix = format!("{prefix}{}", if last { "    " } else { "│   " });
            self.render_children(child, selected, &child_prefix, path, expanded, lines);
            path.remove(child);
        }
    }

    fn format_term(&self, term: &str, selected: &str) -> String {
        let is_selected = term == selected;
        let mut term = style(term);
        if self.kind == TreeKind::Redirect && !is_selected {
            term = term.italic();
        }
        if is_selected {
            term = term.bold();
        }
        format!("{term}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(tree: &Tree<'_>) -> Vec<String> {
        tree.render("")
            .iter()
            .map(|line| console::strip_ansi_codes(line).into_owned())
            .collect()
    }

    #[test]
    fn combines_form_and_lemma_into_one_tree_edge() {
        let mut tree = Tree::new(TreeKind::Lexical);
        tree.add_edge("run", "ran", Some("inflection; tags: past".into()));
        tree.add_edge("run", "ran", None);

        assert_eq!(plain(&tree), ["run", "└── ran (inflection; tags: past)"]);
    }

    #[test]
    fn starts_from_the_terms_without_a_parent() {
        let mut lexical = Tree::new(TreeKind::Lexical);
        lexical.add_edge("move", "run", None);
        lexical.add_edge("run", "ran", None);
        assert_eq!(plain(&lexical), ["move", "└── run", "    └── ran"]);

        let mut redirects = Tree::new(TreeKind::Redirect);
        redirects.add_edge("sprint", "run", None);
        redirects.add_edge("dash", "sprint", None);
        assert_eq!(plain(&redirects), ["dash", "└── sprint", "    └── run"]);
    }

    #[test]
    fn shows_terms_that_are_only_part_of_a_cycle() {
        let mut tree = Tree::new(TreeKind::Lexical);
        tree.add_edge("s", "t", None);
        tree.add_edge("y", "x", None);
        tree.add_edge("x", "y", None);

        assert_eq!(
            plain(&tree),
            ["s", "└── t", "y", "└── x", "    └── y (cycle)"]
        );
    }
}
