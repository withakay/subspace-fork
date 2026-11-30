//! The Output panel's logs, and the watch that reloads a running draft
//! when it is built again.

use gpui_kit::component::input::EditorState;
use gpui_kit::{AppContext as _, Context, Window};

use super::{Output, RELOAD_POLL};
use crate::TsxSpaces;
use crate::toolchain::{self, Log};

// qual:allow(coupling, oi) reason: "One file per concern of the TSX Space's studio; this one owns the Output panel and the build watch."
impl TsxSpaces {
    /// Shows `log` of the selected draft in the Output panel.
    pub(crate) fn show_log(&mut self, log: Log, window: &mut Window, cx: &mut Context<Self>) {
        let text = self
            .selected_draft()
            .map(|draft| toolchain::read_log(draft, log))
            .unwrap_or_default();
        let output = self.output.get_or_insert_with(|| Output {
            log,
            view: cx.new(|cx| {
                let mut view = EditorState::new(window, cx)
                    .language("text")
                    .line_number(false);
                view.set_readonly(true, cx);
                view
            }),
        });
        output.log = log;
        let shown = if text.is_empty() {
            format!("No {} output yet.", log.title().to_lowercase())
        } else {
            text
        };
        output
            .view
            .update(cx, |view, cx| view.set_value(shown, window, cx));
        cx.notify();
    }

    pub(crate) fn output_log(&self) -> Log {
        self.output.as_ref().map_or(Log::Build, |output| output.log)
    }

    /// Checks the running draft for a newer build every second, while the
    /// Space shows, and reloads it; the runtime log follows too.
    pub(crate) fn watch_builds(window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(RELOAD_POLL).await;
                let alive = this.update_in(cx, |this, window, cx| this.check_build(window, cx));
                if alive.is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    fn check_build(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.visible || self.working.is_some() {
            return;
        }
        let Some(draft) = self.selected_draft() else {
            return;
        };
        let stamp = toolchain::stamp(&draft.dir);
        if stamp != self.draft_stamp {
            self.restart(window, cx);
            self.show_log(self.output_log(), window, cx);
        } else if self.output_shown && self.output_log() == Log::Runtime {
            self.show_log(Log::Runtime, window, cx);
        }
    }
}
