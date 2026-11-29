//! The inspector's shared detail header: the record's kind and repository,
//! and its controls.

use gpui_kit::Context;
use subspace_framework::dashboard::links;
use subspace_framework::dashboard::list::{self, ServiceLink};
use subspace_framework::dashboard::panel::{PanelActions, PanelHeader};
use subspace_framework::lucide::IconName;

use super::empty_words;
use crate::Actions;
use crate::model::Record;

/// The shared detail header: the kind, then the repository, with the
/// record's page on GitHub.
pub(super) fn detail_header(this: &Actions, record: &Record) -> PanelHeader {
    let repo = record.repo.rsplit('/').next().unwrap_or(&record.repo);
    PanelHeader {
        icon: this.list.selected_row().map(|row| row.icon.clone()),
        kind: empty_words(this.view).0.into(),
        id: record.key.clone().into(),
        label: Some(repo.to_owned().into()),
        link: links::safe_url(&record.link).map(|url| ServiceLink::new("GitHub", url)),
    }
}

/// Previous, next, Refresh, Open (the record in a tab beside the view, as
/// Enter or a double click, while no record is open) and Close.
pub(super) fn detail_controls(
    this: &Actions,
    record: &Record,
    cx: &mut Context<Actions>,
) -> PanelActions {
    let entity = cx.entity().downgrade();
    let on_close = list::board_callback(cx, Actions::toggle_inspector);
    let key = record.key.clone();
    let actions = list::detail_actions(this, key.clone().into(), on_close, cx);
    if this.opened().is_some() {
        return actions;
    }
    actions.button(
        "actions-inspector-open",
        IconName::PanelRight,
        "Open",
        move |_, cx| {
            _ = entity.update(cx, |this, cx| {
                list::update(this, cx, |list| {
                    list.reveal(&key);
                });
            });
        },
    )
}
