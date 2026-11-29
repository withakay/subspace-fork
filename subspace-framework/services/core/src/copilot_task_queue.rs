//! Prompts queued for one Copilot cloud task, and the one prompt a batch of
//! them becomes.
//!
//! A Space that writes Copilot prompts can queue a prompt instead of
//! starting a task. The Copilot Agents Space lists the queue and sends a
//! selection from one repository as one task. The file holds prompts,
//! repositories and local subject keys, never credentials. It is written
//! owner-only, beside the state file.

use std::io;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};

use crate::{config, state};

mod combine;
pub use combine::{CombineError, Combined, combine};

/// The file beside the state file.
const FILE_NAME: &str = "copilot-task-queue.json";
const FILE_VERSION: u32 = 1;
/// The most prompts the queue keeps. Adding one more fails.
pub const MAX_QUEUED: usize = 200;
/// The longest prompt one item may hold, in UTF-16 code units, as GitHub
/// counts them. The same limit applies to a combined prompt.
pub const MAX_PROMPT_UTF16: usize = 60_000;
/// An id is 16 hexadecimal digits; allow some room.
const MAX_ID_CHARS: usize = 32;
const MAX_REPO_CHARS: usize = 140;
const MAX_SOURCE_CHARS: usize = 64;
const MAX_TITLE_CHARS: usize = 300;
const MAX_SUBJECT_CHARS: usize = 265;
// Several Spaces share one file. Keep each read-modify-write atomic within
// the process, across separately constructed handles.
static WRITES: Mutex<()> = Mutex::new(());

/// One queued prompt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueuedPrompt {
    /// Local and random; never sent to GitHub.
    pub id: String,
    /// `owner/name`, as the queuing Space validated it.
    pub repo: String,
    /// What kind of item it came from, in words, such as "Code scanning alert".
    pub source: String,
    /// The task store's subject key (`kind:id`), so a sent task can be
    /// linked back to the item. `None` when the item has no subject.
    #[serde(default)]
    pub subject: Option<String>,
    pub title: String,
    pub prompt: String,
    /// RFC 3339.
    pub queued_at: String,
}

/// What a Space gives to the queue's `add`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewPrompt {
    pub repo: String,
    pub source: String,
    pub subject: Option<String>,
    pub title: String,
    pub prompt: String,
}

#[derive(Serialize, Deserialize)]
struct File {
    version: u32,
    items: Vec<QueuedPrompt>,
}

impl Default for File {
    fn default() -> Self {
        Self {
            version: FILE_VERSION,
            items: Vec::new(),
        }
    }
}

/// The queue file. Each call reads the file again, so separate handles agree.
// qual:api
#[derive(Debug, Clone)]
pub struct TaskQueue {
    file: PathBuf,
}

impl TaskQueue {
    /// `copilot-task-queue.json` beside the state file; `None` without one.
    pub fn from_system() -> Option<Self> {
        state::sibling(FILE_NAME).map(Self::new)
    }

    pub fn new(file: PathBuf) -> Self {
        Self { file }
    }

    /// Every queued prompt, oldest first. Entries that fail validation are
    /// left out.
    pub fn items(&self) -> io::Result<Vec<QueuedPrompt>> {
        let _guard = WRITES.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(self.read()?.items)
    }

    /// Queues a prompt. A prompt for a subject that is already queued in the
    /// same repository replaces the older one, so a subject is queued once.
    pub fn add(&self, prompt: NewPrompt) -> io::Result<QueuedPrompt> {
        let item = QueuedPrompt {
            id: format!("{:016x}", rand::random::<u64>()),
            repo: prompt.repo,
            source: prompt.source,
            subject: prompt.subject,
            title: prompt.title,
            prompt: prompt.prompt,
            queued_at: chrono::Utc::now().to_rfc3339(),
        };
        if !valid_item(&item) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "The prompt cannot be queued: it is empty, too long or has no valid repository.",
            ));
        }
        let _guard = WRITES.lock().unwrap_or_else(PoisonError::into_inner);
        let mut file = self.read()?;
        file.items.retain(|old| !same_subject(old, &item));
        if file.items.len() >= MAX_QUEUED {
            return Err(io::Error::new(
                io::ErrorKind::QuotaExceeded,
                format!("The queue holds {MAX_QUEUED} prompts. Send or remove some first."),
            ));
        }
        file.items.push(item.clone());
        self.save(&file)?;
        Ok(item)
    }

    /// Removes the items with these ids. Returns how many it removed.
    pub fn remove(&self, ids: &[String]) -> io::Result<usize> {
        let _guard = WRITES.lock().unwrap_or_else(PoisonError::into_inner);
        let mut file = self.read()?;
        let before = file.items.len();
        file.items.retain(|item| !ids.contains(&item.id));
        let removed = before - file.items.len();
        if removed > 0 {
            self.save(&file)?;
        }
        Ok(removed)
    }

    fn read(&self) -> io::Result<File> {
        let mut file = state::read_versioned_json(
            &self.file,
            |file: &File| file.version,
            FILE_VERSION,
            "Unknown Copilot task queue file version.",
        )?;
        file.items.retain(valid_item);
        Ok(file)
    }

    fn save(&self, file: &File) -> io::Result<()> {
        state::write_private_json(&self.file, file)
    }
}

/// Both name the same subject in the same repository.
fn same_subject(old: &QueuedPrompt, new: &QueuedPrompt) -> bool {
    old.subject.is_some() && old.subject == new.subject && old.repo.eq_ignore_ascii_case(&new.repo)
}

fn valid_item(item: &QueuedPrompt) -> bool {
    valid_repo(&item.repo)
        && !item.id.is_empty()
        && item.id.len() <= MAX_ID_CHARS
        && bounded(&item.source, MAX_SOURCE_CHARS)
        && bounded(&item.title, MAX_TITLE_CHARS)
        && item
            .subject
            .as_deref()
            .is_none_or(|subject| bounded(subject, MAX_SUBJECT_CHARS) && subject.contains(':'))
        && !item.prompt.trim().is_empty()
        && item.prompt.encode_utf16().count() <= MAX_PROMPT_UTF16
}

/// Non-empty, one line and no longer than `max` characters.
fn bounded(text: &str, max: usize) -> bool {
    !text.trim().is_empty() && text.chars().count() <= max && !text.contains(['\n', '\r'])
}

/// `owner/name`, in the characters GitHub allows.
fn valid_repo(repo: &str) -> bool {
    repo.len() <= MAX_REPO_CHARS && config::is_repo(repo)
}

#[cfg(test)]
mod tests;
