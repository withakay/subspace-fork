//! The draft actions: Test and Run, New draft, Fork to draft and Delete.

use gpui_kit::{AppContext as _, Context, PromptLevel, Window};

use super::Tab;
use crate::TsxSpaces;
use crate::drafts::{Draft, Drafts, Origin, Template};
use crate::toolchain::{self, Log, Outcome};

// qual:allow(coupling, oi) reason: "One file per concern of the TSX Space's studio; this one owns the draft actions."
impl TsxSpaces {
    /// Saves, then runs the draft's tests headless and shows the result.
    pub(crate) fn test_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.save(window, cx);
        self.run_tool(Log::Test, toolchain::test, window, cx);
    }

    /// Saves, builds and, if the build passes, reloads the draft.
    pub(crate) fn run_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.save(window, cx);
        self.run_tool(Log::Build, toolchain::build, window, cx);
    }

    fn run_tool(
        &mut self,
        log: Log,
        tool: fn(&Draft) -> Outcome,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(draft) = self.selected_draft().cloned() else {
            return;
        };
        if self.working.is_some() {
            return;
        }
        self.working = Some(log);
        cx.notify();
        let task = cx.background_spawn(async move { tool(&draft) });
        cx.spawn_in(window, async move |this, cx| {
            // The outcome is in the draft's log, which the panel and the
            // content state read.
            task.await;
            this.update_in(cx, |this, window, cx| {
                this.working = None;
                this.output_shown = true;
                this.show_log(log, window, cx);
                if log == Log::Build {
                    this.restart(window, cx);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Asks which template, then creates a draft from it.
    pub(crate) fn new_draft(window: &mut Window, cx: &mut Context<Self>) {
        let answer = window.prompt(
            PromptLevel::Info,
            "New draft",
            Some("Start an unsigned draft from a template. It stays in this app's drafts folder until you delete it."),
            &["Minimal panel", "System monitor", "Shader", "Cancel"],
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            let template = match answer.await {
                Ok(0) => Template::Minimal,
                Ok(1) => Template::SystemMonitor,
                Ok(2) => Template::Shader,
                _ => return,
            };
            let base = match template {
                Template::Minimal => "panel",
                Template::SystemMonitor => "system-monitor",
                Template::Shader => "shader",
            };
            this.update_in(cx, |this, window, cx| {
                this.create_draft(base, Origin::Template(template), window, cx);
            })
            .ok();
        })
        .detach();
    }

    /// Copies the selected package's verified source into a new draft.
    pub(crate) fn fork(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Ok(verified)) = self.selected_package().map(|p| p.state.clone()) else {
            return;
        };
        let Some(map) = verified.bundle.source_map.as_deref().map(str::to_owned) else {
            self.notice = Some("This package carries no source to fork.".into());
            cx.notify();
            return;
        };
        let host = verified
            .identity
            .declared
            .iter()
            .map(|tier| tier.host_name().to_owned())
            .collect();
        let base = verified
            .identity
            .app_id
            .rsplit('.')
            .next()
            .unwrap_or("panel")
            .to_owned();
        let origin = Origin::Package {
            name: verified.name.clone(),
            source_map: map,
            host,
        };
        self.create_draft(&format!("{base}-fork"), origin, window, cx);
    }

    fn create_draft(
        &mut self,
        base: &str,
        origin: Origin,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(paths) = self.paths() else {
            return;
        };
        let drafts = Drafts::of(&paths);
        let created = drafts
            .free_name(base)
            .and_then(|name| drafts.create(&name, origin));
        match created {
            Ok(draft) => {
                self.drafts.push(draft.clone());
                self.tab = Tab::Source;
                self.select_draft(draft.name, window, cx);
                self.refresh(false, window, cx);
            }
            Err(reason) => {
                self.notice = Some(reason);
                cx.notify();
            }
        }
    }

    /// Asks, then deletes the selected draft with its files and saved data.
    pub(crate) fn delete_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(paths), Some(draft)) = (self.paths(), self.selected_draft().cloned()) else {
            return;
        };
        let answer = window.prompt(
            PromptLevel::Warning,
            &format!("Delete the draft {}?", draft.title),
            Some("Its files, build output and saved data are deleted. A new draft with its name asks for its capabilities again."),
            &["Delete", "Cancel"],
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            if answer.await != Ok(0) {
                return;
            }
            this.update_in(cx, |this, window, cx| {
                if let Some(running) = this.running.take() {
                    running.stop(cx);
                }
                if let Err(reason) = Drafts::of(&paths).delete(&paths, &draft.name) {
                    this.notice = Some(reason);
                }
                this.selected_draft = None;
                this.source = None;
                this.refresh(true, window, cx);
            })
            .ok();
        })
        .detach();
    }
}
