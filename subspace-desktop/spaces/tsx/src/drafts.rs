//! Unsigned drafts, for developer mode: one nsh project per folder under
//! `tsx/drafts/`, which is owner-only. A draft never runs from anywhere
//! else: its name is checked, every file path is checked, and a symlink
//! anywhere in it is refused. A draft has an app ID of its own,
//! `draft.<name>`, the release key `unsigned` and an install of its own, so
//! it never reaches a signed package's storage or grants.

mod files;
mod names;
mod template;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

pub(crate) use files::{Entry, FILE_MAX, list as list_files, owner_folder, read as read_file};
pub(crate) use names::{Name, RelPath};
pub(crate) use template::{Template, package_sources};

use crate::grant::Identity;
use crate::guard;
use crate::store::{self, Paths};

/// The app ID prefix of every draft. A signed package never runs under it.
pub(crate) const APP_ID_PREFIX: &str = "draft.";
/// The release key of every draft.
pub(crate) const KEY_ID: &str = "unsigned";
/// A draft's nsh manifest.
pub(crate) const MANIFEST: &str = "nsh.json";
/// The record of each draft's install, beside the drafts.
const INSTALLS: &str = ".installs.json";
/// The most drafts one person keeps.
const DRAFTS_MAX: usize = 50;
/// The longest name a draft takes from its title, in characters.
const SLUG_MAX: usize = 30;

/// The drafts folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Drafts {
    root: PathBuf,
}

/// One draft, as its manifest describes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Draft {
    pub(crate) name: Name,
    /// The panel's name from `nsh.json`, or the folder name.
    pub(crate) title: String,
    pub(crate) identity: Identity,
    pub(crate) dir: PathBuf,
}

/// Where a new draft starts from.
pub(crate) enum Origin {
    Template(Template),
    /// A signed package: its name, source map and declared host names.
    Package {
        name: String,
        source_map: String,
        host: Vec<String>,
    },
}

impl Drafts {
    pub(crate) fn of(paths: &Paths) -> Self {
        Self {
            root: paths.drafts(),
        }
    }

    /// Creates the drafts folder owner-only, with the folders above it.
    fn ensure(&self) -> Result<(), String> {
        if let Some(parent) = self.root.parent() {
            fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        files::owner_folder(&self.root)
    }

    /// Every draft, by name. A folder that is not a draft is left out.
    pub(crate) fn list(&self) -> Vec<Draft> {
        let installs = self.installs();
        let mut drafts: Vec<Draft> = fs::read_dir(&self.root)
            .map(|entries| {
                entries
                    .flatten()
                    .filter_map(|entry| Name::parse(&entry.file_name().to_string_lossy()).ok())
                    .filter_map(|name| self.open_with(&name, &installs).ok())
                    .collect()
            })
            .unwrap_or_default();
        drafts.sort_by(|a, b| a.name.cmp(&b.name));
        drafts
    }

    /// The draft `name`, if its folder is a real folder in the drafts folder.
    pub(crate) fn open(&self, name: &Name) -> Result<Draft, String> {
        self.open_with(name, &self.installs())
    }

    fn open_with(&self, name: &Name, installs: &BTreeMap<String, String>) -> Result<Draft, String> {
        let dir = self.dir(name)?;
        let manifest = read_manifest(&dir);
        let install = installs.get(name.as_str()).cloned().unwrap_or_default();
        Ok(Draft {
            title: manifest_title(&manifest).unwrap_or_else(|| name.to_string()),
            identity: Identity {
                app_id: app_id(name),
                key_id: KEY_ID.into(),
                install,
                declared: Identity::declared_tiers(&manifest_host(&manifest)),
            },
            name: name.clone(),
            dir,
        })
    }

    /// The folder of the draft `name`: a plain folder, never a symlink.
    fn dir(&self, name: &Name) -> Result<PathBuf, String> {
        let dir = self.root.join(name.as_str());
        let meta = fs::symlink_metadata(&dir).map_err(|_| format!("There is no draft {name}."))?;
        if meta.file_type().is_symlink() || !meta.is_dir() {
            return Err(format!("The draft {name} is not a plain folder."));
        }
        Ok(dir)
    }

    /// Creates the draft `name` from `origin`.
    pub(crate) fn create(&self, name: &Name, origin: Origin) -> Result<Draft, String> {
        self.ensure()?;
        if self.root.join(name.as_str()).exists() {
            return Err(format!("A draft named {name} already exists."));
        }
        if self.list().len() >= DRAFTS_MAX {
            return Err(format!(
                "Keep at most {DRAFTS_MAX} drafts; delete one first."
            ));
        }
        let start = match origin {
            Origin::Template(template) => template.start(),
            Origin::Package {
                name: title,
                source_map,
                host,
            } => template::from_package(&title, &source_map, host)?,
        };
        let dir = self.root.join(name.as_str());
        files::owner_folder(&dir)?;
        let app_id = app_id(name);
        let manifest = template::manifest(&app_id, &start);
        // Every file, a fork's included, goes through the same checks as an
        // edit.
        let written = std::iter::once((RelPath::parse(MANIFEST)?, manifest))
            .chain(start.files)
            .try_for_each(|(path, text)| write_checked(&dir, &app_id, &path, &text));
        if let Err(error) = written {
            let _ = fs::remove_dir_all(&dir);
            return Err(error);
        }
        let mut installs = self.installs();
        installs.insert(name.to_string(), store::new_install_id());
        self.write_installs(&installs)?;
        self.open(name)
    }

    /// A free name for a new draft, from `base`: `base`, then `base-2`, ...
    pub(crate) fn free_name(&self, base: &str) -> Result<Name, String> {
        let base = slug(base);
        (1..=DRAFTS_MAX + 1)
            .map(|n| {
                if n == 1 {
                    base.clone()
                } else {
                    format!("{base}-{n}")
                }
            })
            .find(|candidate| !self.root.join(candidate).exists())
            .ok_or_else(|| "No free draft name.".to_owned())
            .and_then(|candidate| Name::parse(&candidate))
    }

    /// Deletes the draft `name`, its files, build output and saved data,
    /// and its install, so a new draft of that name asks again.
    pub(crate) fn delete(&self, paths: &Paths, name: &Name) -> Result<(), String> {
        let dir = self.dir(name)?;
        fs::remove_dir_all(&dir).map_err(|error| error.to_string())?;
        let data = paths.data(&app_id(name), KEY_ID);
        if data.exists() {
            fs::remove_dir_all(data).map_err(|error| error.to_string())?;
        }
        let mut installs = self.installs();
        installs.remove(name.as_str());
        self.write_installs(&installs)
    }

    fn installs(&self) -> BTreeMap<String, String> {
        fs::read_to_string(self.root.join(INSTALLS))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    fn write_installs(&self, installs: &BTreeMap<String, String>) -> Result<(), String> {
        let text = serde_json::to_string_pretty(installs).map_err(|error| error.to_string())?;
        store::replace(&self.root.join(INSTALLS), text.as_bytes())
    }
}

impl Draft {
    /// The draft's files, checked for symlinks.
    pub(crate) fn files(&self) -> Result<Vec<Entry>, String> {
        files::list(&self.dir)
    }

    pub(crate) fn read(&self, path: &RelPath) -> Result<String, String> {
        files::read(&self.dir, path)
    }

    /// Writes a file. `nsh.json` is rebuilt from its allowed keys with the
    /// draft's own app ID, so a draft cannot take another app's ID or ask
    /// nsh for native code; Rust, Cargo, mise and package files are refused.
    pub(crate) fn write(&self, path: &RelPath, text: &str) -> Result<(), String> {
        write_checked(&self.dir, &self.identity.app_id, path, text)
    }

    pub(crate) fn delete_file(&self, path: &RelPath) -> Result<(), String> {
        if path.is(MANIFEST) {
            return Err("A draft keeps its nsh.json; edit it instead.".into());
        }
        files::delete(&self.dir, path)
    }

    /// nsh's build and log folder, which agents and the editor never write.
    pub(crate) fn output_dir(&self) -> PathBuf {
        self.dir.join(".nsh")
    }
}

/// The app ID of the draft `name`.
pub(crate) fn app_id(name: &Name) -> String {
    format!("{APP_ID_PREFIX}{name}")
}

/// Writes `path` in the draft folder `dir` of `app_id`, through the draft
/// guard.
fn write_checked(dir: &Path, app_id: &str, path: &RelPath, text: &str) -> Result<(), String> {
    guard::check_path(path)?;
    if path.is(MANIFEST) {
        let manifest_path = RelPath::parse(MANIFEST)?;
        return files::write(dir, &manifest_path, &guard::manifest(text, app_id)?);
    }
    files::write(dir, path, text)
}

fn read_manifest(dir: &Path) -> Value {
    RelPath::parse(MANIFEST)
        .and_then(|path| files::read(dir, &path))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or(Value::Null)
}

fn manifest_title(manifest: &Value) -> Option<String> {
    manifest["name"]
        .as_str()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
}

/// The host capability names a manifest declares.
fn manifest_host(manifest: &Value) -> Vec<String> {
    manifest["capabilities"]["host"]
        .as_array()
        .map(|names| {
            names
                .iter()
                .filter_map(|name| name.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

/// `text` as a draft name: lower case, other characters as dashes.
fn slug(text: &str) -> String {
    let mut slug: String = text
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    if !slug.starts_with(|c: char| c.is_ascii_lowercase()) {
        slug.insert_str(0, "panel-");
    }
    slug.truncate(SLUG_MAX);
    slug.trim_end_matches('-').to_owned()
}
