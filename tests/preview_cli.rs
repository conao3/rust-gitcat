use std::ffi::OsStr;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::{Value, json};
use unicode_width::UnicodeWidthStr;

static NEXT_ID: AtomicUsize = AtomicUsize::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        loop {
            let path = std::env::temp_dir().join(format!(
                "gitcat-test-{}-{}",
                std::process::id(),
                NEXT_ID.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(err) => panic!("cannot create fixture directory: {err}"),
            }
        }
    }

    fn command(&self, program: impl AsRef<OsStr>) -> Command {
        let mut command = Command::new(program);
        command.env_clear();
        for key in ["PATH", "SystemRoot"] {
            if let Some(value) = std::env::var_os(key) {
                command.env(key, value);
            }
        }
        command
            .env("HOME", &self.0)
            .env("XDG_CONFIG_HOME", &self.0)
            .env("GIT_CONFIG_GLOBAL", self.0.join("unused-git-config"))
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env(
                "GIT_CEILING_DIRECTORIES",
                self.0.parent().unwrap().canonicalize().unwrap(),
            )
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("LC_ALL", "C")
            .env("NO_COLOR", "1");
        command
    }

    fn git(&self, repo: &Path, args: &[&str]) -> String {
        let output = self
            .command("git")
            .current_dir(repo)
            .args(args)
            .output()
            .unwrap();
        successful(output)
    }

    fn repo(&self, name: impl AsRef<Path>) -> PathBuf {
        let repo = self.0.join(name);
        fs::create_dir(&repo).unwrap();
        self.git(&repo, &["init", "-q", "--template="]);
        self.git(&repo, &["config", "core.quotePath", "true"]);
        repo
    }

    fn preview(&self, repo: &Path, options: &[&str]) -> Output {
        self.command(env!("CARGO_BIN_EXE_gitcat"))
            .current_dir(&self.0)
            .args(["repository", "preview-repository", "--repository-path"])
            .arg(repo)
            .args(options)
            .output()
            .unwrap()
    }

    fn report(&self, repo: &Path, options: &[&str]) -> Value {
        serde_json::from_str(&successful(self.preview(repo, options))).unwrap()
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn successful(output: Output) -> String {
    assert!(
        output.status.success(),
        "{:?}: {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

fn write_file(repo: &Path, path: impl AsRef<Path>, value: &str) {
    let path = repo.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, value).unwrap();
}

#[test]
fn root_index_and_counts_are_the_same_from_a_subdirectory() {
    let fixture = TempDir::new();
    let repo = fixture.repo("work tree");
    write_file(&repo, ".gitignore", "*.cache\n");
    write_file(&repo, "README.md", "indexed\n");
    write_file(&repo, "nested/file name.txt", "tracked");
    fixture.git(&repo, &["add", "."]);
    write_file(&repo, "README.md", "unindexed edit\n");
    write_file(&repo, "root untracked", "untracked");
    write_file(&repo, "nested/untracked.txt", "untracked");
    write_file(&repo, "root.cache", "ignored");

    let expected = json!({
        "RepositoryName": "work tree",
        "TrackedFiles": [".gitignore", "README.md", "nested/file name.txt"],
        "TrackedFileCount": 3,
        "UntrackedFileCount": 2,
        "IgnoredFileCount": 1,
        "Readme": "indexed\n"
    });
    assert_eq!(fixture.report(&repo, &["--readme"]), expected);
    let nested = repo.join("nested");
    assert_eq!(fixture.report(&nested, &["--readme"]), expected);
    assert!(fixture.report(&nested, &["--readme", "--no-readme"])["Readme"].is_null());
}

#[cfg(unix)]
#[test]
fn filenames_preserve_utf8_and_escape_non_utf8_and_controls() {
    use std::os::unix::ffi::OsStrExt;

    let fixture = TempDir::new();
    let repo = fixture.repo("work tree \n");
    for path in [
        "space name",
        "日本語",
        "line\nbreak",
        "tab\tname",
        "back\\slash",
        "ctl\x1bfile",
    ] {
        write_file(&repo, path, "");
    }
    write_file(&repo, OsStr::from_bytes(b"non-utf8-\xff"), "");
    fixture.git(&repo, &["add", "."]);

    let report = fixture.report(&repo, &[]);
    assert_eq!(report["RepositoryName"], "work tree \n");
    assert_eq!(
        report["TrackedFiles"],
        json!([
            "back\\slash",
            "ctl\x1bfile",
            "line\nbreak",
            "\"non-utf8-\\377\"",
            "space name",
            "tab\tname",
            "日本語"
        ])
    );
    assert_eq!(report["TrackedFileCount"], 7);

    for format in ["text", "table"] {
        let display = successful(fixture.preview(&repo, &["--output", format]));
        for label in [
            "work tree \\n",
            "line\\nbreak",
            "tab\\tname",
            "back\\\\slash",
            "ctl\\u{1b}file",
            "\"non-utf8-\\377\"",
            "日本語",
        ] {
            assert!(display.contains(label), "missing {label:?} in {display}");
        }
        assert!(!display.contains(['\t', '\x1b']), "{display}");
        if format == "table" {
            let width = display.lines().next().unwrap().width();
            assert!(
                display.lines().all(|line| line.width() == width),
                "{display}"
            );
        }
    }
}

#[cfg(unix)]
#[test]
fn explicit_non_utf8_repository_path_is_accepted() {
    use std::os::unix::ffi::OsStrExt;

    let fixture = TempDir::new();
    let repo = fixture.repo(Path::new(OsStr::from_bytes(b"repo-\xff")));
    assert_eq!(
        fixture.report(&repo, &[])["RepositoryName"],
        "\"repo-\\377\""
    );
}

#[cfg(unix)]
#[test]
fn symlinks_and_gitlinks_are_leaves_and_readme_does_not_follow_links() {
    use std::os::unix::fs::symlink;

    let fixture = TempDir::new();
    let repo = fixture.repo("links");
    let external = fixture.0.join("outside");
    fs::write(&external, "outside fixture").unwrap();
    symlink(&external, repo.join("README.md")).unwrap();
    symlink("missing", repo.join("dangling")).unwrap();
    fixture.git(&repo, &["add", "."]);
    fixture.git(
        &repo,
        &[
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=fixture@example.test",
            "commit",
            "-qm",
            "Fixture",
        ],
    );
    let commit = fixture.git(&repo, &["rev-parse", "HEAD"]);
    let gitlink = format!("160000,{},modules/example", commit.trim_end());
    fixture.git(&repo, &["update-index", "--add", "--cacheinfo", &gitlink]);
    write_file(&repo, "modules/example/nested", "not a superproject path");

    let report = fixture.report(&repo, &["--readme"]);
    assert_eq!(
        report["TrackedFiles"],
        json!(["README.md", "dangling", "modules/example"])
    );
    assert_eq!(report["TrackedFileCount"], 3);
    assert_eq!(report["UntrackedFileCount"], 0);
    assert!(report["Readme"].is_null());
    let tree = successful(fixture.preview(&repo, &["--output", "text"]));
    assert!(tree.contains("└── example\n"), "{tree}");
    assert!(!tree.contains("nested"), "{tree}");
}

#[test]
fn overlap_and_conflict_stages_do_not_duplicate_paths_or_break_tree() {
    let fixture = TempDir::new();
    let repo = fixture.repo("conflicts");
    write_file(&repo, "blob", "data");
    let object = fixture.git(&repo, &["hash-object", "-w", "blob"]);
    let object = object.trim_end();
    let mut git = fixture
        .command("git")
        .current_dir(&repo)
        .args(["update-index", "--index-info"])
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    writeln!(
        git.stdin.take().unwrap(),
        "100644 {object} 1\toverlap\n100644 {object} 2\toverlap\n100644 {object} 3\toverlap/child\n100644 {object} 2\tREADME.md"
    )
    .unwrap();
    assert!(git.wait().unwrap().success());

    let report = fixture.report(&repo, &["--readme"]);
    assert_eq!(report["TrackedFileCount"], 3);
    assert_eq!(
        report["TrackedFiles"],
        json!(["README.md", "overlap", "overlap/child"])
    );
    assert!(report["Readme"].is_null());
    let tree = successful(fixture.preview(&repo, &["--output", "text"]));
    assert!(
        tree.contains("overlap [also a file in the index]"),
        "{tree}"
    );
    assert!(tree.contains("└── child"), "{tree}");
}

#[test]
fn empty_and_bare_repositories_are_distinguished() {
    let fixture = TempDir::new();
    let repo = fixture.repo("empty");
    assert_eq!(
        fixture.report(&repo, &[]),
        json!({
            "RepositoryName": "empty",
            "TrackedFiles": [],
            "TrackedFileCount": 0,
            "UntrackedFileCount": 0,
            "IgnoredFileCount": 0,
            "Readme": null
        })
    );
    let tree = successful(fixture.preview(&repo, &["--readme", "--output", "text"]));
    assert!(tree.starts_with("empty\n\n"));
    assert!(tree.contains("No regular, resolved README.md"));

    let bare = fixture.0.join("bare");
    fs::create_dir(&bare).unwrap();
    fixture.git(&bare, &["init", "-q", "--bare", "--template="]);
    for path in [&bare, &fixture.0, &repo.join("missing")] {
        let output = fixture.preview(path, &[]);
        assert_eq!(
            output.status.code(),
            Some(254),
            "{}: {:?}",
            path.display(),
            output
        );
        assert!(output.stdout.is_empty());
    }
}

#[test]
fn depth_and_summary_are_opt_in_and_keep_counts() {
    let fixture = TempDir::new();
    let repo = fixture.repo("options");
    write_file(&repo, "a/b/deep.txt", "");
    write_file(&repo, "a/near.txt", "");
    write_file(&repo, "top.txt", "");
    fixture.git(&repo, &["add", "."]);

    let shallow = successful(fixture.preview(&repo, &["--output", "text", "--max-depth", "1"]));
    assert!(shallow.contains("├── a/\n└── top.txt\n"), "{shallow}");
    assert!(!shallow.contains("deep.txt") && !shallow.contains("near.txt"));
    assert!(shallow.contains("3 tracked file(s)"));
    let root_only = successful(fixture.preview(&repo, &["--output", "text", "--max-depth", "0"]));
    assert!(root_only.starts_with("options\n\n"));
    assert!(!root_only.contains("top.txt"));
    let summary = fixture.report(&repo, &["--summary"]);
    assert!(summary.get("TrackedFiles").is_none());
    assert_eq!(summary["TrackedFileCount"], 3);
    let table = successful(fixture.preview(&repo, &["--output", "table", "--summary"]));
    assert!(table.contains("TrackedFileCount") && !table.contains("TrackedFiles"));
    let text = successful(fixture.preview(&repo, &["--output", "text", "--summary"]));
    assert_eq!(text, root_only);

    for options in [
        &["--max-depth", "1"][..],
        &["--output", "text", "--max-depth", "1", "--summary"][..],
        &["--output", "text", "--max-depth", "-1"][..],
    ] {
        assert_eq!(fixture.preview(&repo, options).status.code(), Some(252));
    }
}

#[test]
fn operation_help_explains_the_new_options() {
    let fixture = TempDir::new();
    let help = successful(
        fixture
            .command(env!("CARGO_BIN_EXE_gitcat"))
            .args(["repository", "preview-repository", "help"])
            .output()
            .unwrap(),
    );
    assert!(
        help.contains("--max-depth") && help.contains("--summary"),
        "{help}"
    );
}

#[cfg(unix)]
#[test]
fn preview_never_runs_the_configured_fsmonitor_hook() {
    use std::os::unix::fs::PermissionsExt;

    let fixture = TempDir::new();
    let repo = fixture.repo("monitored");
    write_file(&repo, "README.md", "indexed\n");
    fixture.git(&repo, &["add", "."]);
    let hook = fixture.0.join("monitor");
    fs::write(&hook, "#!/bin/sh\n: > mutated\nprintf 'token\\0/\\0'\n").unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    fixture.git(&repo, &["config", "core.fsmonitor", hook.to_str().unwrap()]);

    let report = fixture.report(&repo, &["--readme"]);
    assert!(!repo.join("mutated").exists(), "the hook changed the tree");
    assert_eq!(report["UntrackedFileCount"], 0);
    assert_eq!(report["Readme"], "indexed\n");
}

#[test]
fn readme_missing_from_a_partial_clone_is_not_fetched() {
    let fixture = TempDir::new();
    let origin = fixture.repo("origin");
    write_file(&origin, "README.md", "remote only\n");
    fixture.git(&origin, &["add", "."]);
    fixture.git(&origin, &["config", "uploadpack.allowFilter", "true"]);
    fixture.git(
        &origin,
        &[
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=fixture@example.test",
            "commit",
            "-qm",
            "Fixture",
        ],
    );
    let url = format!("file://{}", origin.display());
    fixture.git(
        &fixture.0,
        &[
            "clone",
            "-q",
            "--no-checkout",
            "--filter=blob:none",
            &url,
            "partial",
        ],
    );
    let partial = fixture.0.join("partial");
    fixture.git(&partial, &["read-tree", "HEAD"]);
    let objects = fixture.git(&partial, &["count-objects", "-v"]);

    assert_eq!(fixture.report(&partial, &[])["TrackedFileCount"], 1);
    let output = fixture.preview(&partial, &["--readme"]);
    assert_eq!(output.status.code(), Some(254), "{output:?}");
    assert!(output.stdout.is_empty());
    assert_eq!(
        fixture.git(&partial, &["count-objects", "-v"]),
        objects,
        "the preview downloaded objects"
    );
}

#[test]
fn closed_output_pipe_ends_the_preview_quietly() {
    let fixture = TempDir::new();
    let repo = fixture.repo("pipe");
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    let output = fixture
        .command(env!("CARGO_BIN_EXE_gitcat"))
        .args(["repository", "preview-repository", "--repository-path"])
        .arg(&repo)
        .stdout(writer)
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
        .wait_with_output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
}

#[cfg(target_os = "linux")]
#[test]
fn output_write_failure_is_reported_with_exit_code_255() {
    let fixture = TempDir::new();
    let repo = fixture.repo("full");
    let output = fixture
        .command(env!("CARGO_BIN_EXE_gitcat"))
        .args(["repository", "preview-repository", "--repository-path"])
        .arg(&repo)
        .stdout(
            fs::OpenOptions::new()
                .write(true)
                .open("/dev/full")
                .unwrap(),
        )
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
        .wait_with_output()
        .unwrap();
    assert_eq!(output.status.code(), Some(255), "{output:?}");
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.starts_with("error: failed to write output: "),
        "{stderr}"
    );
}

#[test]
fn binary_files_are_listed_and_a_binary_readme_is_an_error() {
    let fixture = TempDir::new();
    let repo = fixture.repo("binary");
    for path in ["README.md", "image.bin"] {
        fs::write(repo.join(path), b"\x89PNG\0\xff\xfe").unwrap();
    }
    fixture.git(&repo, &["add", "."]);
    assert_eq!(
        fixture.report(&repo, &[])["TrackedFiles"],
        json!(["README.md", "image.bin"])
    );
    let output = fixture.preview(&repo, &["--readme"]);
    assert_eq!(output.status.code(), Some(254), "{output:?}");
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("README.md is not UTF-8"));
}
