mod error;
mod grammar;
mod output;
mod repository;

use std::collections::BTreeMap;
use std::fmt::Write;
use std::io::{self, Write as _};
use std::path::PathBuf;
use std::process;

use clap::{ArgAction, Args, CommandFactory, Parser, Subcommand};
use colored::Colorize;
use serde::Serialize;
use serde_json::Value;

use error::{Result, other, parameter};
use output::{OutputFormat, Response};
use repository::{Preview, human_path, json_path};

#[derive(Parser)]
#[command(
    name = "gitcat",
    version,
    about = "Preview your repository as GitHub would see it"
)]
struct Cli {
    /// Output format (text prints the GitHub-style tree)
    #[arg(long, global = true, help_heading = "Global Options", value_enum, default_value_t = OutputFormat::Json)]
    output: OutputFormat,
    /// Print debug logs to stderr
    #[arg(long, global = true, help_heading = "Global Options")]
    debug: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Preview a git repository
    #[command(subcommand)]
    Repository(RepositoryCommand),
}

#[derive(Subcommand)]
enum RepositoryCommand {
    /// List the tracked files as GitHub shows them and count the untracked and gitignored files
    #[command(name = "preview-repository")]
    Preview(PreviewRepositoryArgs),
}

#[derive(Args)]
struct PreviewRepositoryArgs {
    /// Directory inside the git repository to preview
    #[arg(long, default_value = ".")]
    repository_path: PathBuf,
    /// Include the indexed README.md
    #[arg(long, action = ArgAction::SetTrue, overrides_with = "no_readme")]
    readme: bool,
    /// Leave out README.md (default)
    #[arg(long, action = ArgAction::SetTrue, overrides_with = "readme")]
    no_readme: bool,
    /// Limit the text tree to N levels below the repository root (0 shows only the root)
    #[arg(long, conflicts_with = "summary")]
    max_depth: Option<usize>,
    /// Show counts without listing tracked paths
    #[arg(long)]
    summary: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
struct PreviewRepositoryReport<'a> {
    repository_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    tracked_files: Option<Vec<String>>,
    tracked_file_count: usize,
    untracked_file_count: usize,
    ignored_file_count: usize,
    readme: Option<&'a str>,
}

type Tree<'a> = BTreeMap<&'a [u8], TreeEntry<'a>>;

#[derive(Default)]
struct TreeEntry<'a> {
    leaf: bool,
    directory: bool,
    children: Tree<'a>,
}

impl Drop for TreeEntry<'_> {
    fn drop(&mut self) {
        let mut pending = vec![std::mem::take(&mut self.children)];
        while let Some(children) = pending.pop() {
            for mut child in children.into_values() {
                if !child.children.is_empty() {
                    pending.push(std::mem::take(&mut child.children));
                }
            }
        }
    }
}

fn build_tree(files: &[Vec<u8>], max_depth: Option<usize>) -> Tree<'_> {
    let mut root = Tree::new();
    for file in files {
        let mut parts = file.split(|&byte| byte == b'/').peekable();
        let mut current = &mut root;
        for _ in 0..max_depth.unwrap_or(usize::MAX) {
            let Some(part) = parts.next() else { break };
            let entry = current.entry(part).or_default();
            if parts.peek().is_some() {
                entry.directory = true;
                current = &mut entry.children;
            } else {
                // An unmerged index can have both a path and children at that path.
                entry.leaf = true;
                break;
            }
        }
    }
    root
}

// Neither rendering nor dropping recurses, because the index does not limit depth.
fn write_tree(tree: &Tree<'_>, out: &mut String) {
    let mut prefix = String::new();
    // Each level keeps the prefix length to restore when it ends.
    let mut levels = vec![(tree.iter().peekable(), 0)];
    while let Some((entries, parent_prefix)) = levels.last_mut() {
        let Some((name, entry)) = entries.next() else {
            prefix.truncate(*parent_prefix);
            levels.pop();
            continue;
        };
        let is_last = entries.peek().is_none();
        let connector = if is_last { "└── " } else { "├── " };
        let mut name = human_path(name);
        if entry.directory {
            if entry.children.is_empty() {
                name.push('/');
            }
            let _ = write!(out, "{prefix}{connector}{}", name.bold().cyan());
            if entry.leaf {
                out.push_str(" [also a file in the index]");
            }
            out.push('\n');
            let parent_prefix = prefix.len();
            prefix.push_str(if is_last { "    " } else { "│   " });
            levels.push((entry.children.iter().peekable(), parent_prefix));
        } else {
            let _ = writeln!(out, "{prefix}{connector}{name}");
        }
    }
}

fn render_text(report: &Preview, readme: bool, max_depth: Option<usize>) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "{}", human_path(&report.name).bold().cyan());
    if let Some(files) = &report.tracked_files {
        write_tree(&build_tree(files, max_depth), &mut out);
    }

    out.push('\n');
    let _ = writeln!(
        out,
        "{} {} tracked file(s)",
        "●".green(),
        report.tracked_count
    );
    let _ = writeln!(
        out,
        "{} {} untracked file(s)",
        "●".yellow(),
        report.untracked_count
    );
    let _ = writeln!(
        out,
        "{} {} gitignored file(s)",
        "●".bright_black(),
        report.ignored_count
    );

    if readme {
        out.push('\n');
        match &report.readme {
            Some(content) => {
                let _ = writeln!(out, "{}", "─── README.md from the Git index ───".dimmed());
                let _ = writeln!(out, "{content}");
            }
            None => {
                let _ = writeln!(
                    out,
                    "{}",
                    "No regular, resolved README.md found in the Git index.".dimmed()
                );
            }
        }
    }
    out
}

fn main() {
    let code = match run() {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("error: {error}");
            error.exit_code()
        }
    };
    process::exit(code);
}

fn to_value<T: Serialize>(value: &T) -> Result<Value> {
    serde_json::to_value(value).map_err(|error| other(error.to_string()))
}

fn run() -> Result<()> {
    let mut root = Cli::command();
    root.build();
    let argv = grammar::prepare(&root, std::env::args_os().collect())?;
    let debug = argv.iter().any(|token| token == "--debug");
    if debug {
        eprintln!("debug: argv {:?}", &argv[1..]);
    }

    let cli = match Cli::try_parse_from(&argv) {
        Ok(cli) => cli,
        Err(error) => {
            let code = if error.use_stderr() { 252 } else { 0 };
            let _ = error.print();
            process::exit(code);
        }
    };

    let Command::Repository(RepositoryCommand::Preview(args)) = cli.command;
    if args.max_depth.is_some() && cli.output != OutputFormat::Text {
        return Err(parameter("--max-depth requires --output text"));
    }
    let readme = args.readme && !args.no_readme;
    let report = repository::preview(&args.repository_path, readme, args.summary)?;
    let response = match cli.output {
        OutputFormat::Text => Response {
            value: Value::Null,
            text: Some(render_text(&report, readme, args.max_depth)),
        },
        OutputFormat::Json | OutputFormat::Table => {
            let path = if cli.output == OutputFormat::Json {
                json_path
            } else {
                human_path
            };
            Response {
                value: to_value(&PreviewRepositoryReport {
                    repository_name: path(&report.name),
                    tracked_files: report
                        .tracked_files
                        .as_ref()
                        .map(|files| files.iter().map(|name| path(name)).collect()),
                    tracked_file_count: report.tracked_count,
                    untracked_file_count: report.untracked_count,
                    ignored_file_count: report.ignored_count,
                    readme: report.readme.as_deref(),
                })?,
                text: None,
            }
        }
    };
    write_output(&output::render(
        &grammar::pascal_case("preview-repository"),
        response,
        cli.output,
    )?)
}

fn write_output(text: &str) -> Result<()> {
    let mut stdout = io::stdout().lock();
    match stdout
        .write_all(text.as_bytes())
        .and_then(|()| stdout.flush())
    {
        // The reader, such as `head`, has all the output it wants.
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        result => result.map_err(|error| other(format!("failed to write output: {error}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tree_nests_directories_under_their_parent() {
        let files = vec![
            b"Cargo.toml".to_vec(),
            b"src/main.rs".to_vec(),
            b"src/output.rs".to_vec(),
        ];
        colored::control::set_override(false);
        let mut out = String::new();
        write_tree(&build_tree(&files, None), &mut out);
        assert_eq!(
            out,
            "├── Cargo.toml\n└── src\n    ├── main.rs\n    └── output.rs\n"
        );
    }

    #[test]
    fn deep_trees_do_not_exhaust_the_stack() {
        std::thread::Builder::new()
            .stack_size(128 * 1024)
            .spawn(|| {
                const DEPTH: usize = 2000;
                let files = vec![format!("{}file", "d/".repeat(DEPTH)).into_bytes()];
                let mut out = String::new();
                write_tree(&build_tree(&files, None), &mut out);
                assert_eq!(out.lines().count(), DEPTH + 1);
                assert!(out.ends_with("└── file\n"));
            })
            .unwrap()
            .join()
            .unwrap();
    }
}
