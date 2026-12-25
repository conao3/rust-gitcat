use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::error::{Result, other, target};

pub struct Preview {
    pub name: Vec<u8>,
    pub tracked_files: Option<Vec<Vec<u8>>>,
    pub tracked_count: usize,
    pub untracked_count: usize,
    pub ignored_count: usize,
    pub readme: Option<String>,
}

fn git(path: &Path, args: &[&str]) -> Result<Vec<u8>> {
    // A preview must neither run the repository's fsmonitor hook, which can
    // write to the working tree, nor fetch objects missing from a partial clone.
    // An empty protocol allowlist also covers Git without GIT_NO_LAZY_FETCH.
    let output = Command::new("git")
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_ALLOW_PROTOCOL", "")
        .args(["-c", "core.fsmonitor=false"])
        .arg("-C")
        .arg(path)
        .args(args)
        .output()
        .map_err(|error| other(format!("failed to run git: {error}")))?;
    if !output.status.success() {
        return Err(target(format!(
            "git {} in {} failed: {}",
            args.join(" "),
            human_path(path.as_os_str().as_encoded_bytes()),
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    Ok(output.stdout)
}

fn git_path(bytes: &[u8]) -> Result<PathBuf> {
    #[cfg(unix)]
    {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;

        Ok(PathBuf::from(OsStr::from_bytes(bytes)))
    }
    #[cfg(not(unix))]
    {
        std::str::from_utf8(bytes)
            .map(PathBuf::from)
            .map_err(|_| target("git returned a repository root path that is not UTF-8"))
    }
}

fn records(output: &[u8]) -> impl Iterator<Item = &[u8]> {
    output
        .split(|&byte| byte == 0)
        .filter(|path| !path.is_empty())
}

fn read_index_readme(root: &Path) -> Result<Option<String>> {
    let entries = git(root, &["ls-files", "-z", "--stage", "--", "README.md"])?;
    for entry in records(&entries) {
        // Git prints "<mode> <object> <stage>\t<path>". Only use a regular
        // stage-zero blob; a symlink or a conflicted README is not a preview.
        let Some(separator) = entry.iter().position(|&byte| byte == b'\t') else {
            continue;
        };
        let (metadata, path) = entry.split_at(separator);
        if &path[1..] != b"README.md" {
            continue;
        }
        let mut fields = metadata.split(|&byte| byte == b' ');
        if let (Some(b"100644" | b"100755"), Some(object), Some(b"0")) =
            (fields.next(), fields.next(), fields.next())
        {
            let object = std::str::from_utf8(object)
                .map_err(|_| target("git returned an invalid object ID for README.md"))?;
            let bytes = git(root, &["cat-file", "blob", object])?;
            return String::from_utf8(bytes)
                .map(Some)
                .map_err(|_| target("the indexed README.md is not UTF-8"));
        }
    }
    Ok(None)
}

pub fn preview(directory: &Path, include_readme: bool, summary: bool) -> Result<Preview> {
    // Unlike trim(), stripping Git's single trailing newline preserves
    // whitespace (including newlines) that is part of the directory name.
    let root_output = git(directory, &["rev-parse", "--show-toplevel"])?;
    let root = git_path(root_output.strip_suffix(b"\n").unwrap_or(&root_output))?;
    let name = root
        .file_name()
        .unwrap_or(root.as_os_str())
        .as_encoded_bytes()
        .to_vec();

    // -z avoids Git's C-quoting and keeps every byte and record boundary.
    // --deduplicate counts an unmerged path only once.
    let tracked = git(&root, &["ls-files", "-z", "--cached", "--deduplicate"])?;
    let untracked = git(&root, &["ls-files", "-z", "--others", "--exclude-standard"])?;
    let ignored = git(
        &root,
        &[
            "ls-files",
            "-z",
            "--others",
            "--ignored",
            "--exclude-standard",
        ],
    )?;

    Ok(Preview {
        name,
        tracked_files: (!summary).then(|| records(&tracked).map(<[u8]>::to_vec).collect()),
        tracked_count: records(&tracked).count(),
        untracked_count: records(&untracked).count(),
        ignored_count: records(&ignored).count(),
        readme: if include_readme {
            read_index_readme(&root)?
        } else {
            None
        },
    })
}

// JSON can represent valid UTF-8 literally. For other paths, use an ASCII,
// Git-style quoted representation rather than replacing potentially distinct bytes.
pub fn json_path(path: &[u8]) -> String {
    std::str::from_utf8(path).map_or_else(|_| quote_bytes(path), str::to_owned)
}

pub fn human_path(path: &[u8]) -> String {
    let Ok(path) = std::str::from_utf8(path) else {
        return quote_bytes(path);
    };
    let mut out = String::new();
    for ch in path.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            // Keep records on one display line, including Unicode line separators
            // and bidi controls that can rearrange neighboring tree/table text.
            ch if ch.is_control()
                || matches!(ch, '\u{061c}' | '\u{200e}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}') =>
            {
                out.extend(ch.escape_unicode());
            }
            ch => out.push(ch),
        }
    }
    out
}

fn quote_bytes(path: &[u8]) -> String {
    let mut out = String::from("\"");
    for &byte in path {
        match byte {
            b'\\' => out.push_str("\\\\"),
            b'"' => out.push_str("\\\""),
            b' '..=b'~' => out.push(char::from(byte)),
            _ => {
                let _ = write!(out, "\\{byte:03o}");
            }
        }
    }
    out.push('"');
    out
}
