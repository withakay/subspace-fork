//! A draft's files. Every path is checked twice: its text by
//! [`RelPath`], and on disk, where each existing component under the draft
//! folder must be a plain folder or file, never a symlink. Folders are
//! created owner-only.

use std::fs;
use std::io::Write as _;
use std::os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _, PermissionsExt as _};
use std::path::{Path, PathBuf};

use super::names::RelPath;

/// The largest file a draft may hold.
pub(crate) const FILE_MAX: usize = 256 * 1024;
/// The most files a draft may hold.
pub(crate) const FILES_MAX: usize = 200;
/// Owner-only folders.
const FOLDER_MODE: u32 = 0o700;
/// Owner-only files.
const FILE_MODE: u32 = 0o600;
/// The deepest a draft's files are listed, in folders.
const LIST_DEPTH: usize = 8;

/// One file of a draft and its size.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Entry {
    pub(crate) path: RelPath,
    pub(crate) bytes: u64,
}

/// Creates `folder` owner-only if missing, and refuses it if it is a
/// symlink or not a folder.
pub(crate) fn owner_folder(folder: &Path) -> Result<(), String> {
    match fs::symlink_metadata(folder) {
        Ok(meta) if meta.file_type().is_symlink() => Err(symlink(folder)),
        Ok(meta) if !meta.is_dir() => Err(format!("{} is not a folder.", folder.display())),
        Ok(_) => fs::set_permissions(folder, fs::Permissions::from_mode(FOLDER_MODE))
            .map_err(|error| error.to_string()),
        Err(_) => fs::DirBuilder::new()
            .mode(FOLDER_MODE)
            .create(folder)
            .map_err(|error| format!("{}: {error}", folder.display())),
    }
}

/// The file `path` under `draft`, if no component on the way is a symlink.
/// A missing tail is allowed: it is created later.
pub(crate) fn resolve(draft: &Path, path: &RelPath) -> Result<PathBuf, String> {
    let mut at = draft.to_path_buf();
    check_plain(&at)?;
    for part in path.components() {
        refuse_case_twin(&at, part)?;
        at.push(part);
        if !check_plain(&at)? {
            break;
        }
    }
    Ok(path.under(draft))
}

/// Refuses `part` if `folder` holds an entry of the same name in another
/// case: on macOS's default file system they are one file, so a write to
/// `NSH.JSON` would reach `nsh.json`.
fn refuse_case_twin(folder: &Path, part: &str) -> Result<(), String> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Ok(());
    };
    let twin = entries.flatten().find_map(|entry| {
        let name = entry.file_name().to_string_lossy().into_owned();
        (name != part && name.eq_ignore_ascii_case(part)).then_some(name)
    });
    match twin {
        Some(name) => Err(format!(
            "{part} differs from the existing {name} only in case; use {name}."
        )),
        None => Ok(()),
    }
}

/// Whether `path` exists; an error if it is a symlink.
fn check_plain(path: &Path) -> Result<bool, String> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() => Err(symlink(path)),
        Ok(_) => Ok(true),
        Err(_) => Ok(false),
    }
}

fn symlink(path: &Path) -> String {
    format!(
        "{} is a symlink. Drafts never follow symlinks; remove it.",
        path.display()
    )
}

/// The text of `path` in `draft`.
pub(crate) fn read(draft: &Path, path: &RelPath) -> Result<String, String> {
    let file = resolve(draft, path)?;
    let meta = fs::metadata(&file).map_err(|_| format!("{path} does not exist."))?;
    if !meta.is_file() {
        return Err(format!("{path} is not a file."));
    }
    if meta.len() > FILE_MAX as u64 {
        return Err(format!("{path} is larger than {} KiB.", FILE_MAX / 1024));
    }
    fs::read_to_string(&file).map_err(|_| format!("{path} is not UTF-8 text."))
}

/// Writes `text` to `path` in `draft`, creating owner-only folders on the
/// way. The file is written beside its target and renamed over it, never
/// through a symlink.
pub(crate) fn write(draft: &Path, path: &RelPath, text: &str) -> Result<(), String> {
    if text.len() > FILE_MAX {
        return Err(format!(
            "{path} would be larger than {} KiB.",
            FILE_MAX / 1024
        ));
    }
    let file = resolve(draft, path)?;
    if fs::metadata(&file).is_err() && list(draft)?.len() >= FILES_MAX {
        return Err(format!("A draft holds at most {FILES_MAX} files."));
    }
    create_parents(draft, path)?;
    let staged = file.with_file_name(format!(
        ".{}.staged",
        path.components().last().map_or("file", String::as_str)
    ));
    let _ = fs::remove_file(&staged);
    let written = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(FILE_MODE)
        .open(&staged)
        .and_then(|mut out| out.write_all(text.as_bytes()))
        .and_then(|()| fs::rename(&staged, &file));
    written.map_err(|error| {
        let _ = fs::remove_file(&staged);
        format!("{path} was not saved: {error}")
    })
}

/// Creates the folders above `path`, each owner-only and checked.
fn create_parents(draft: &Path, path: &RelPath) -> Result<(), String> {
    let parts = path.components();
    let mut at = draft.to_path_buf();
    for part in &parts[..parts.len().saturating_sub(1)] {
        at.push(part);
        owner_folder(&at)?;
    }
    Ok(())
}

/// Deletes the file `path` from `draft`.
pub(crate) fn delete(draft: &Path, path: &RelPath) -> Result<(), String> {
    let file = resolve(draft, path)?;
    match fs::symlink_metadata(&file) {
        Ok(meta) if meta.is_file() => fs::remove_file(&file).map_err(|error| error.to_string()),
        Ok(_) => Err(format!("{path} is not a file.")),
        Err(_) => Err(format!("{path} does not exist.")),
    }
}

/// The draft's visible files, by path. Hidden names, such as nsh's `.nsh`
/// build folder, are left out; a symlink anywhere is an error.
pub(crate) fn list(draft: &Path) -> Result<Vec<Entry>, String> {
    let mut entries = Vec::new();
    walk(draft, &mut Vec::new(), &mut entries)?;
    entries.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(entries)
}

fn walk(folder: &Path, prefix: &mut Vec<String>, out: &mut Vec<Entry>) -> Result<(), String> {
    let read = fs::read_dir(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    for entry in read.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || name == "node_modules" {
            continue;
        }
        let meta = fs::symlink_metadata(entry.path()).map_err(|error| error.to_string())?;
        prefix.push(name);
        if meta.file_type().is_symlink() {
            return Err(symlink(&entry.path()));
        } else if meta.is_dir() && prefix.len() < LIST_DEPTH {
            walk(&entry.path(), prefix, out)?;
        } else if meta.is_file()
            && let Ok(path) = RelPath::parse(&prefix.join("/"))
        {
            out.push(Entry {
                path,
                bytes: meta.len(),
            });
        }
        prefix.pop();
    }
    Ok(())
}
