//! The inspector's checks: a collapsible list, collapsed to the failing
//! checks above `CHECKS_SHOWN` until all are asked for.

use gpui_kit::component::Selectable as _;
use gpui_kit::{AnyElement, App, IntoElement as _, ParentElement as _};
use subspace_framework::client_github::model::GhCheck;
use subspace_framework::dashboard::action::{Intent, action_button};
use subspace_framework::dashboard::detail_list::DetailList;
use subspace_framework::dashboard::panel::IconName;
use subspace_framework::dashboard::{Dashboard, Tokens};

use super::status_rows::status_row;
use crate::Github;
use crate::model::{CHECKS_SHOWN, check_summary};
use crate::peek;

// qual:allow(coupling, oi) reason: "One file per concern of the PRs board, as its page and inspector files already are; this one owns the inspector's checks."
impl Github {
    /// Checks, a collapsible list: one row per check, collapsed to the failing ones above
    /// `CHECKS_SHOWN` until all are asked for.
    pub(super) fn checks(&self, key: &str, runs: &[GhCheck], cx: &App) -> AnyElement {
        let tokens = Tokens::current(cx);
        let show_all = self.checks_open.contains(key);
        let toggle = (runs.len() > CHECKS_SHOWN).then(|| self.checks_toggle(key, runs, show_all));
        let rows = peek::check_rows(runs, show_all)
            .into_iter()
            .enumerate()
            .map(|(index, row)| status_row("gh-check", index, row, false, &tokens));
        DetailList::new("gh-inspector-checks", "Checks", <Github as Dashboard>::ID)
            .subject(key.to_owned())
            .count(runs.len())
            .children(toggle)
            .children(rows)
            .into_any_element()
    }

    /// The line that shows all checks or only the failing ones.
    fn checks_toggle(&self, key: &str, runs: &[GhCheck], show_all: bool) -> AnyElement {
        let verb = if show_all { "show failing" } else { "show all" };
        let weak = self.weak.clone();
        let key = key.to_owned();
        action_button(
            "gh-checks-toggle",
            Intent::Quiet,
            Some(IconName::ListChecks),
            format!("{} · {verb}", check_summary(runs)),
        )
        .selected(show_all)
        .toggled(show_all)
        .on_click(move |_, _, cx| {
            _ = weak.update(cx, |this, cx| {
                if !this.checks_open.remove(&key) {
                    this.checks_open.insert(key.clone());
                }
                cx.notify();
            });
        })
        .into_any_element()
    }
}
