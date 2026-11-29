use std::collections::BTreeMap;

use subspace_core::http::Error;

use super::{Checkout, failed, paths, process::Git};
use crate::validate;

const FILE_BYTES: u64 = 32 * 1024 * 1024;
const TOTAL_BYTES: u64 = 256 * 1024 * 1024;
const ENTRY_COUNT: usize = 10_000;
const TREE_FIELDS: usize = 4;
const MAX_PATH_BYTES: usize = 1024;
const MAX_COMPONENT_BYTES: usize = 255;
const MAX_DEPTH: usize = 32;

pub(super) fn validate(git: &Git<'_>, request: &Checkout<'_>) -> Result<(), Error> {
    validate_ancestors(git, request)?;
    let path = format!(":(literal){}/", request.folder);
    let bytes = git.run(&["ls-tree", "-r", "-z", "-l", request.commit, "--", &path])?;
    validate_contents(&bytes, request.folder)
}

fn validate_ancestors(git: &Git<'_>, request: &Checkout<'_>) -> Result<(), Error> {
    let mut prefix = String::new();
    for component in request.folder.split('/') {
        if !prefix.is_empty() {
            prefix.push('/');
        }
        prefix.push_str(component);
        let literal = format!(":(literal){prefix}");
        let bytes = git.run(&["ls-tree", "-z", request.commit, "--", &literal])?;
        let row = std::str::from_utf8(&bytes).map_err(|_| failed())?;
        let (header, path) = row
            .trim_end_matches('\0')
            .split_once('\t')
            .ok_or_else(unsafe_tree)?;
        if !header.starts_with("040000 tree ") || path != prefix {
            return Err(unsafe_tree());
        }
    }
    Ok(())
}

fn validate_contents(bytes: &[u8], folder: &str) -> Result<(), Error> {
    let mut total = 0_u64;
    let mut names = Names::default();
    let prefix = format!("{folder}/");
    for record in bytes.split(|byte| *byte == 0).filter(|row| !row.is_empty()) {
        let row = std::str::from_utf8(record).map_err(|_| unsafe_tree())?;
        let (header, path) = row.split_once('\t').ok_or_else(unsafe_tree)?;
        let fields = header.split_whitespace().collect::<Vec<_>>();
        if fields.len() != TREE_FIELDS
            || !matches!(fields[0], "100644" | "100755")
            || fields[1] != "blob"
            || !path.starts_with(&prefix)
        {
            return Err(unsafe_tree());
        }
        paths::folder(path)?;
        names.add(&path[prefix.len()..])?;
        let size = fields[3].parse::<u64>().map_err(|_| unsafe_tree())?;
        total = total.saturating_add(size);
        if size > FILE_BYTES || total > TOTAL_BYTES || names.0.len() > ENTRY_COUNT {
            return Err(validate::invalid(
                "The selected Git folder exceeds the package limits: 32 MiB per file, 256 MiB total, or 10,000 entries. Select a smaller folder or a built release ZIP.",
            ));
        }
    }
    if names.0.is_empty() {
        return Err(validate::invalid(
            "The selected Git folder contains no package files.",
        ));
    }
    Ok(())
}

#[derive(Default)]
struct Names(BTreeMap<String, (String, bool)>);

impl Names {
    fn add(&mut self, path: &str) -> Result<(), Error> {
        // The installer accepts portable ASCII names only. Check before Git
        // writes so Unicode normalization cannot hide an unsupported entry.
        let parts = path.split('/').collect::<Vec<_>>();
        if !portable(path, &parts) {
            return Err(unsafe_tree());
        }
        for end in 1..=parts.len() {
            let spelling = parts[..end].join("/");
            let key = spelling.to_ascii_lowercase();
            let directory = end < parts.len();
            if let Some((old, old_directory)) = self.0.get(&key) {
                if *old != spelling || !old_directory || !directory {
                    return Err(validate::invalid(
                        "The selected Git folder has duplicate or platform-colliding paths. Select a package with unique portable paths.",
                    ));
                }
            } else {
                self.0.insert(key, (spelling, directory));
            }
        }
        Ok(())
    }
}

fn portable(path: &str, parts: &[&str]) -> bool {
    path.len() <= MAX_PATH_BYTES
        && parts.len() <= MAX_DEPTH
        && parts.iter().all(|part| part.len() <= MAX_COMPONENT_BYTES)
        && path
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"/ -_.@()+,[]{}".contains(&byte))
}

fn unsafe_tree() -> Error {
    validate::invalid(
        "The selected Git folder or a path ancestor is missing, is a symlink or submodule, or contains an unsafe path. Select a folder containing only ordinary files and directories.",
    )
}

#[cfg(test)]
mod tests {
    use super::validate_contents;

    fn rows(count: usize, size: u64) -> Vec<u8> {
        (0..count)
            .map(|ix| format!("100644 blob {} {size}\tboard/file-{ix}\0", "a".repeat(40)))
            .collect::<String>()
            .into_bytes()
    }

    #[test]
    fn content_budget_rejects_file_size_total_bytes_and_entry_count_before_checkout() {
        assert!(validate_contents(&rows(1, 33_554_432), "board").is_ok());
        assert!(validate_contents(&rows(1, 33_554_433), "board").is_err());
        assert!(validate_contents(&rows(8, 33_554_432), "board").is_ok());
        assert!(validate_contents(&rows(9, 33_554_432), "board").is_err());
        assert!(validate_contents(&rows(10_000, 1), "board").is_ok());
        assert!(validate_contents(&rows(10_001, 1), "board").is_err());
    }

    #[test]
    fn selected_entry_budget_counts_directory_prefixes_before_checkout() {
        let rows = (0..5001)
            .map(|ix| {
                format!(
                    "100644 blob {} 1\tboard/directory-{ix}/asset\0",
                    "a".repeat(40)
                )
            })
            .collect::<Vec<_>>();
        assert!(validate_contents(rows[..5000].concat().as_bytes(), "board").is_ok());
        let error = validate_contents(rows.concat().as_bytes(), "board").unwrap_err();
        assert!(error.to_string().contains("10,000 entries"));
    }

    fn named_rows(paths: &[&str]) -> Vec<u8> {
        paths
            .iter()
            .map(|path| format!("100644 blob {} 1\t{path}\0", "a".repeat(40)))
            .collect::<String>()
            .into_bytes()
    }

    #[test]
    fn case_colliding_git_index_entries_are_rejected_before_materialization() {
        use crate::bound::packages::git::{checkout_with_tool, tests::fixture::Repository};
        use subspace_core::{
            Secret,
            credentials::{Credential, Scheme, Source},
        };

        let mut repo = Repository::new();
        let source = repo.root.join("source");
        repo.run_at(&source, &["config", "core.ignorecase", "false"]);
        repo.add_mode("100644", "boards/web [literal]/A.txt");
        repo.add_mode("100644", "boards/web [literal]/a.txt");
        let listing = repo.run_at(&source, &["ls-tree", "-r", "HEAD"]);
        assert!(listing.contains("/A.txt"));
        assert!(listing.contains("/a.txt"));
        let credential = Credential::new(
            Secret::new("dummy-test-only-case-token"),
            Scheme::Bearer,
            Source::ConfigFile("github.token"),
        );
        let destination = repo.root.join("case-collision");
        let request = repo.request(&credential, &destination, "boards/web [literal]");
        let error = checkout_with_tool(request, Some(repo.git.clone())).unwrap_err();
        assert!(error.to_string().contains("colliding"));
        assert!(!destination.join("boards").exists());
    }

    #[test]
    fn rejects_case_colliding_files_directories_and_file_directory_conflicts() {
        for paths in [
            ["board/A.txt", "board/a.txt"],
            ["board/A/one.txt", "board/a/two.txt"],
            ["board/A", "board/a/two.txt"],
            ["board/A/one.txt", "board/a"],
            ["board/A.txt", "board/A.txt"],
            ["board/k.txt", "board/\u{212a}.txt"],
        ] {
            assert!(
                validate_contents(&named_rows(&paths), "board").is_err(),
                "{paths:?}"
            );
        }
        assert!(
            validate_contents(
                &named_rows(&["board/shared/one.txt", "board/shared/two.txt"]),
                "board"
            )
            .is_ok()
        );
    }
}
