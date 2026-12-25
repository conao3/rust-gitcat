<p align="center"><img src="docs/assets/banner.png" alt="gitcat: Preview your repository as GitHub would see it, before publishing" width="880"></p>
<p align="center"><strong>Preview your repository as GitHub would see it, before publishing</strong></p>
<p align="center"><a href="https://github.com/conao3/rust-gitcat/stargazers"><img src="https://img.shields.io/github/stars/conao3/rust-gitcat?style=flat" alt="GitHub stars"></a></p>
<p align="center"><a href="#installation">Installation</a> | <a href="#usage">Usage</a> | <a href="#development">Development</a> | <a href="#license">License</a></p>
<h1>gitcat</h1>

`gitcat` displays the Git index as a GitHub-style directory tree, along with counts for untracked and ignored files in the working tree. Use it to catch `.gitignore` misconfigurations or accidentally committed secrets before publishing your work.

## Why?

After vibe-coding sessions, AI agents can create many files. Before pushing to GitHub, you want to confirm:

- No secrets accidentally tracked
- No test/temp files committed
- Your `.gitignore` is actually working

Instead of pushing to see the file tree, use `gitcat` to preview the paths in your local index, including staged changes. It does not contact GitHub, scan file contents, change the working tree, or run the repository's `core.fsmonitor` hook.

## Installation

```bash
cargo install conao3-gitcat
```

This installs the `gitcat` binary.

## Usage

The CLI takes input in the AWS CLI grammar: `gitcat [global options] <command> <subcommand> [--parameter value ...]`.

### Basic tree view

Run anywhere inside a Git working tree, including a subdirectory:

```bash
gitcat repository preview-repository --output text
```

**Example output:**

```
rust-gitcat
├── .gitignore
├── Cargo.lock
├── Cargo.toml
├── Makefile
├── flake.lock
├── flake.nix
└── src
    └── main.rs

● 7 tracked file(s)
● 8 untracked file(s)
● 562 gitignored file(s)
```

The summary tells you at a glance:
- 🟢 **tracked** — distinct paths in the Git index (conflict stages count once)
- 🟡 **untracked** — files in the working tree that are neither indexed nor ignored
- ⚫ **gitignored** — untracked files matched by Git's standard ignore rules

Symbolic links and submodules appear as single entries; the tree does not traverse them. A newly initialized repository is valid, even before the first commit.

JSON is the default; use `--output table` for a human-readable table.

```json
{
  "RepositoryName": "rust-gitcat",
  "TrackedFiles": [".gitignore", "Cargo.lock", "Cargo.toml", "Makefile", "flake.lock", "flake.nix", "src/main.rs"],
  "TrackedFileCount": 7,
  "UntrackedFileCount": 8,
  "IgnoredFileCount": 562,
  "Readme": null
}
```

JSON preserves UTF-8 names exactly, including whitespace. Text and table escape
tabs, newlines, and other control characters in names to keep each entry on one
line. Names that are not valid UTF-8 use quoted octal escapes in all formats.

### Limit the tree or show counts only

```bash
gitcat repository preview-repository --output text --max-depth 2
gitcat repository preview-repository --summary
```

Depth counts levels below the repository root: `0` shows the root only and `1`
shows its immediate children. A directory with hidden descendants ends in `/`.
Depth does not change the repository-wide counts. `--summary` omits the tree in
text and the `TrackedFiles` field in JSON and table; all counts stay the same.

### Show README.md

```bash
gitcat repository preview-repository --readme --output text
```

Displays the raw UTF-8 text of the root `README.md` from the Git index, not the
unstaged working-tree copy. If it is missing, a symbolic link, or unresolved
during a merge, there is no README preview. A README that is not UTF-8, or whose
content a partial clone has not downloaded, is an error (exit code `254`). In JSON the content is in `Readme`.

### Preview another directory

```bash
gitcat repository preview-repository --repository-path ~/src/my-project --output text
```

## Parameters

`gitcat repository preview-repository`:

- `--repository-path <DIR>`: directory inside the git repository to preview (default `.`).
- `--readme` / `--no-readme`: include the indexed root `README.md` (default `--no-readme`).
- `--max-depth <N>`: limit the text tree to N levels below the root. Requires `--output text` and cannot be combined with `--summary`.
- `--summary`: show counts without listing tracked paths in any format.

Common to every subcommand:

- A value starting with `file://` is replaced by the content of that file. Read stdin with `file:///dev/stdin`.
- Global options: `--output json|text|table` (default `json`; `text` prints the tree), `--debug`, `--version`.
- `help` works at every level: `gitcat help`, `gitcat repository help`, `gitcat repository preview-repository help`.
- Exit codes: `0` success, `252` syntax or parameter error, `254` the path is not inside a git repository or git failed on it, `255` other failures, such as a failed write to standard output. A reader that closes the pipe early, such as `head`, is not a failure.

## Development

### Prerequisites

This project uses [Nix flakes](https://nixos.wiki/wiki/Flakes) for reproducible development environments.

```bash
# Enter the development shell (provides cargo, rustc, etc.)
nix develop

# Build
cargo build

# Run (prints the tree of this repository)
cargo run -- repository preview-repository --output text

# Test
cargo test
```

On non-NixOS systems, rustup installs the Rust version pinned in `rust-toolchain.toml` (1.100.1):

```bash
cargo build
cargo run -- repository preview-repository --output text
```

## Release

Dispatch the Release workflow from `master`. It bumps the version, verifies the crate, pushes the version commit and the tag `v<version>`, publishes `conao3-gitcat` to crates.io through trusted publishing, and creates the GitHub Release with the binaries for Linux and macOS.

```sh
gh workflow run release.yml --ref master -f version_bump=patch
```

Use `minor` or `major` for the other bumps.

## Links

- **crates.io:** https://crates.io/crates/conao3-gitcat
- **GitHub:** https://github.com/conao3/rust-gitcat

## License

Apache-2.0
