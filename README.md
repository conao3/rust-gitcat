<p align="center"><img src="docs/assets/banner.png" alt="gitcat: Preview your repository as GitHub would see it, before publishing" width="880"></p>
<p align="center"><strong>Preview your repository as GitHub would see it, before publishing</strong></p>
<p align="center"><a href="https://github.com/conao3/rust-gitcat/stargazers"><img src="https://img.shields.io/github/stars/conao3/rust-gitcat?style=flat" alt="GitHub stars"></a></p>
<p align="center"><a href="#quick-start">Quick Start</a> | <a href="#usage">Usage</a> | <a href="#development">Development</a> | <a href="#license">License</a></p>
<h1>gitcat</h1>

Before pushing a repository or making it public, `.gitignore` mistakes, stray build artifacts, or accidentally staged secrets can slip into Git history. `gitcat` reads your local Git index and ignore rules to display a GitHub-style directory tree alongside exact counts of tracked, untracked, and ignored working-tree files. It stays local and read-only: it never contacts GitHub, scans file contents, modifies the working tree, or triggers `core.fsmonitor`.

## Quick Start

Install the published crate `conao3-gitcat` from crates.io (provides the `gitcat` binary):

```bash
cargo install conao3-gitcat
```

Run a text preview in any Git repository:

```bash
gitcat repository preview-repository --output text
```

Example output:

```text
rust-gitcat/
├── Cargo.lock
├── Cargo.toml
├── LICENSE
├── README.md
└── src/
    └── main.rs

Tracked: 6  Untracked: 1  Ignored: 42
```

## Usage

```bash
gitcat [GLOBAL OPTIONS] repository preview-repository [OPTIONS]
```

### Subcommand Options

| Option | Description |
| --- | --- |
| `--repository-path <DIR>` | Target repository directory (supports `file://` values; works in subdirectories and freshly initialized repos) |
| `--readme` / `--no-readme` | Include or omit README content in the output |
| `--max-depth <N>` | Limit tree depth in text output (conflicts with `--summary`) |
| `--summary` | Print file counts without the directory tree |

### Global Options

| Option | Description |
| --- | --- |
| `--output <FORMAT>` | Output format: `json` (default), `text`, or `table` |
| `--debug` | Enable debug diagnostics |
| `--version` | Print version information |
| `help` | Available at the root and every subcommand level |

### JSON Output and Behavior

The default `--output json` mode emits these top-level keys:

- `RepositoryName`
- `TrackedFiles`
- `TrackedFileCount`
- `UntrackedFileCount`
- `IgnoredFileCount`
- `Readme`

Symlinks and submodules appear as single entries. Exit codes distinguish outcomes: `0` on success, and `252`, `254`, or `255` for error conditions.

## Development

Build from source using Nix or `rustup`:

```bash
nix develop
cargo build
```

## License

Licensed under the [Apache-2.0](LICENSE) license.
