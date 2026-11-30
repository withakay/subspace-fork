//! Developer mode's studio: a draft's or a signed package's source in a code
//! editor, the draft actions (New, Fork, Save, Test, Run, Delete) and the
//! Output panel with the last build, test and runtime output. A signed
//! package's source is read-only; only a draft's files are saved.

use std::time::Duration;

use gpui_kit::component::input::{EditorState, InputEvent};
use gpui_kit::{AppContext as _, Context, Entity, Window};

use crate::TsxSpaces;
use crate::drafts::{self, Draft, Name, RelPath};
use crate::toolchain::Log;

mod actions;
mod output;

/// How often a running draft is checked for a newer build.
const RELOAD_POLL: Duration = Duration::from_secs(1);

/// What the pane shows: the panel itself, or its source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tab {
    Panel,
    Source,
}

/// Whose source the editor holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Owner {
    Draft(Name),
    /// A signed package, read-only.
    Package(String),
}

/// The source pane: the files, the open one and its editor.
pub(crate) struct Source {
    pub(crate) owner: Owner,
    pub(crate) files: Vec<RelPath>,
    pub(crate) open: Option<RelPath>,
    pub(crate) editor: Entity<EditorState>,
    /// A signed package's files, held from its verified source map.
    package_files: Vec<(RelPath, String)>,
    pub(crate) dirty: bool,
    pub(crate) error: Option<String>,
}

/// The Output panel: which log shows, in a read-only editor.
pub(crate) struct Output {
    pub(crate) log: Log,
    pub(crate) view: Entity<EditorState>,
}

impl Source {
    pub(crate) fn read_only(&self) -> bool {
        matches!(self.owner, Owner::Package(_))
    }
}

// qual:allow(coupling, oi) reason: "One file per concern of the TSX Space; this one owns the studio's source editor."
impl TsxSpaces {
    pub(crate) fn selected_draft(&self) -> Option<&Draft> {
        let name = self.selected_draft.as_ref()?;
        self.drafts.iter().find(|draft| &draft.name == name)
    }

    pub(crate) fn select_draft(&mut self, name: Name, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_draft.as_ref() != Some(&name) {
            self.selected = None;
            self.selected_draft = Some(name);
            self.source = None;
            self.restart(window, cx);
            if self.tab == Tab::Source {
                self.open_source(window, cx);
            }
            self.show_log(self.output_log(), window, cx);
        }
    }

    pub(crate) fn set_tab(&mut self, tab: Tab, window: &mut Window, cx: &mut Context<Self>) {
        self.tab = tab;
        if tab == Tab::Source && self.source.is_none() {
            self.open_source(window, cx);
        }
        cx.notify();
    }

    /// Loads the selected draft's or package's file list and its first file.
    pub(crate) fn open_source(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let editor = self
            .source
            .take()
            .map_or_else(|| code_editor(window, cx), |s| s.editor);
        let loaded = match (self.selected_draft(), self.selected_package()) {
            (Some(draft), _) => draft.files().map(|files| {
                (
                    Owner::Draft(draft.name.clone()),
                    files.into_iter().map(|f| f.path).collect(),
                    Vec::new(),
                )
            }),
            (None, Some(package)) => package_files(package).map(|(app_id, files)| {
                (
                    Owner::Package(app_id),
                    files.iter().map(|(path, _)| path.clone()).collect(),
                    files,
                )
            }),
            (None, None) => return,
        };
        let (owner, files, package_files, error) = match loaded {
            Ok((owner, files, package_files)) => (owner, files, package_files, None),
            Err(reason) => (
                Owner::Package(String::new()),
                Vec::new(),
                Vec::new(),
                Some(reason),
            ),
        };
        let source = Source {
            owner,
            files,
            open: None,
            editor,
            package_files,
            dirty: false,
            error,
        };
        let first = preferred_file(&source.files);
        self.source = Some(source);
        if let Some(first) = first {
            self.open_file(first, window, cx);
        }
        cx.notify();
    }

    /// Opens `path` in the editor. Unsaved changes to a draft file are
    /// saved first, so switching files never loses them.
    pub(crate) fn open_file(&mut self, path: RelPath, window: &mut Window, cx: &mut Context<Self>) {
        if self.source.as_ref().is_some_and(|source| source.dirty) {
            self.save(window, cx);
        }
        let text = self.file_text(&path);
        let Some(source) = &mut self.source else {
            return;
        };
        let read_only = source.read_only();
        match text {
            Ok(text) => {
                source.editor.update(cx, |editor, cx| {
                    editor.set_highlighter(path.language(), cx);
                    editor.set_value(text, window, cx);
                    editor.set_readonly(read_only, cx);
                });
                source.open = Some(path);
                source.error = None;
                source.dirty = false;
            }
            Err(reason) => source.error = Some(reason),
        }
        cx.notify();
    }

    fn file_text(&self, path: &RelPath) -> Result<String, String> {
        let source = self.source.as_ref().ok_or("Nothing is open.")?;
        match &source.owner {
            Owner::Draft(_) => self
                .selected_draft()
                .ok_or("The draft is gone.")?
                .read(path),
            Owner::Package(_) => source
                .package_files
                .iter()
                .find(|(file, _)| file == path)
                .map(|(_, text)| text.clone())
                .ok_or_else(|| format!("The package has no file {path}.")),
        }
    }

    /// Saves the open draft file.
    pub(crate) fn save(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(draft) = self.selected_draft().cloned() else {
            return;
        };
        let Some(source) = &mut self.source else {
            return;
        };
        let (Some(path), false) = (source.open.clone(), source.read_only()) else {
            return;
        };
        let text = source.editor.read(cx).value().to_string();
        match draft.write(&path, &text) {
            Ok(()) => {
                source.dirty = false;
                source.error = None;
            }
            Err(reason) => source.error = Some(reason),
        }
        cx.notify();
    }
}

/// A code editor for TSX source, with line numbers.
fn code_editor(window: &mut Window, cx: &mut Context<TsxSpaces>) -> Entity<EditorState> {
    let editor = cx.new(|cx| {
        EditorState::new(window, cx)
            .language("tsx")
            .line_number(true)
            .searchable(true)
    });
    cx.subscribe_in(
        &editor,
        window,
        |this: &mut TsxSpaces, _, event: &InputEvent, _, cx| {
            if matches!(event, InputEvent::Change)
                && let Some(source) = &mut this.source
                && !source.read_only()
            {
                source.dirty = true;
                cx.notify();
            }
        },
    )
    .detach();
    editor
}

/// A package's app ID and its source files, from its verified source map.
fn package_files(
    package: &crate::store::Installed,
) -> Result<(String, Vec<(RelPath, String)>), String> {
    let verified = package.state.as_ref().map_err(Clone::clone)?;
    let map = verified
        .bundle
        .source_map
        .as_deref()
        .ok_or("This package carries no source to show.")?;
    Ok((
        verified.identity.app_id.clone(),
        drafts::package_sources(map)?,
    ))
}

/// The file to open first: the entry, else the first file.
fn preferred_file(files: &[RelPath]) -> Option<RelPath> {
    files
        .iter()
        .find(|path| path.to_string() == "App.tsx")
        .or_else(|| files.first())
        .cloned()
}
