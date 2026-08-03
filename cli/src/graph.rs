use std::collections::HashSet;

use anyhow::bail;
use clap::Args;
use console::style;
use odict::{
    download::DictionaryDownloader,
    experimental::term_graph::{ExperimentalCompiledDictionary, Relation},
    LoadOptions, OpenDictionary,
};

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
    let dictionary = file.contents()?.deserialize()?;
    let graph = ExperimentalCompiledDictionary::from_dictionary(dictionary)?;
    let Some(relationships) = graph.connected_relationships(&args.term)? else {
        bail!("Term not found in dictionary: {}", args.term);
    };

    let mut lexical = Tree::new(TreeKind::Lexical);
    let mut redirects = Tree::new(TreeKind::Redirect);
    for relationship in relationships {
        match relationship.relation {
            Relation::Redirect { .. } => {
                redirects.add_edge(relationship.source, relationship.target, None);
            }
            Relation::Lemma { .. } => {
                lexical.add_edge(relationship.target, relationship.source, None);
            }
            Relation::Form { kind, tags, .. } => {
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
        if !tree.edges.is_empty() {
            tree.print(ctx, &args.term);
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

#[derive(Clone, Debug, Eq, PartialEq)]
struct TreeEdge {
    parent: String,
    child: String,
    detail: Option<String>,
}

#[derive(Debug)]
struct Tree {
    kind: TreeKind,
    edges: Vec<TreeEdge>,
}

impl Tree {
    fn new(kind: TreeKind) -> Self {
        Self {
            kind,
            edges: Vec::new(),
        }
    }

    fn add_edge(&mut self, parent: &str, child: &str, detail: Option<String>) {
        if parent == child {
            return;
        }
        if let Some(edge) = self
            .edges
            .iter_mut()
            .find(|edge| edge.parent == parent && edge.child == child)
        {
            if edge.detail.is_none() {
                edge.detail = detail;
            }
            return;
        }
        self.edges.push(TreeEdge {
            parent: parent.to_string(),
            child: child.to_string(),
            detail,
        });
    }

    fn roots(&self) -> Vec<&str> {
        let mut roots = Vec::new();
        for edge in &self.edges {
            if !roots.contains(&edge.parent.as_str())
                && !self.edges.iter().any(|candidate| {
                    candidate.child == edge.parent && candidate.parent != edge.parent
                })
            {
                roots.push(edge.parent.as_str());
            }
        }
        if roots.is_empty() {
            self.edges
                .first()
                .map(|edge| vec![edge.parent.as_str()])
                .unwrap_or_default()
        } else {
            roots
        }
    }

    fn print(&self, ctx: &mut CLIContext<'_>, selected: &str) {
        let mut expanded = HashSet::new();
        for root in self.roots() {
            ctx.println(self.format_term(root, selected));
            expanded.insert(root.to_string());
            let mut path = HashSet::from([root.to_string()]);
            self.print_children(ctx, root, selected, "", &mut path, &mut expanded);
        }
    }

    fn print_children(
        &self,
        ctx: &mut CLIContext<'_>,
        parent: &str,
        selected: &str,
        prefix: &str,
        path: &mut HashSet<String>,
        expanded: &mut HashSet<String>,
    ) {
        let children = self
            .edges
            .iter()
            .filter(|edge| edge.parent == parent)
            .collect::<Vec<_>>();
        for (index, edge) in children.iter().enumerate() {
            let last = index + 1 == children.len();
            let connector = if last { "└── " } else { "├── " };
            let detail = edge
                .detail
                .as_ref()
                .map(|detail| format!(" {}", style(format!("({detail})")).dim()))
                .unwrap_or_default();
            let cycle = path.contains(&edge.child);
            let repeated = expanded.contains(&edge.child);
            let suffix = if cycle {
                format!(" {}", style("(cycle)").dim())
            } else if repeated {
                format!(" {}", style("(already shown)").dim())
            } else {
                String::new()
            };
            ctx.println(format!(
                "{prefix}{connector}{}{detail}{suffix}",
                self.format_term(&edge.child, selected)
            ));

            if cycle || repeated {
                continue;
            }
            expanded.insert(edge.child.clone());
            path.insert(edge.child.clone());
            let child_prefix = format!("{prefix}{}", if last { "    " } else { "│   " });
            self.print_children(ctx, &edge.child, selected, &child_prefix, path, expanded);
            path.remove(&edge.child);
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

    #[test]
    fn combines_form_and_lemma_into_one_tree_edge() {
        let mut tree = Tree::new(TreeKind::Lexical);
        tree.add_edge("run", "ran", Some("inflection; tags: past".into()));
        tree.add_edge("run", "ran", None);

        assert_eq!(
            tree.edges,
            vec![TreeEdge {
                parent: "run".into(),
                child: "ran".into(),
                detail: Some("inflection; tags: past".into()),
            }]
        );
    }

    #[test]
    fn finds_semantic_tree_roots() {
        let mut lexical = Tree::new(TreeKind::Lexical);
        lexical.add_edge("move", "run", None);
        lexical.add_edge("run", "ran", None);
        assert_eq!(lexical.roots(), vec!["move"]);

        let mut redirects = Tree::new(TreeKind::Redirect);
        redirects.add_edge("sprint", "run", None);
        redirects.add_edge("dash", "sprint", None);
        assert_eq!(redirects.roots(), vec!["dash"]);
    }
}
