//! Lists and tables: the shared list and its captions, collapsible detail
//! lists, the native grid and charts.
//!
//! `panel::frame` is not here: its resize handle saves the app-wide panel
//! width, and the gallery must not write preferences.

pub(crate) mod fixture;

use gpui_kit::component::v_flex;
use gpui_kit::{Context, ParentElement as _, Styled as _, Window, div, px};
use subspace_charts::{ChartKind, ChartModel, Series};
use subspace_dashboard::chart::Chart;
use subspace_dashboard::detail_list::DetailList;
use subspace_dashboard::{Tokens, list};

use super::{Sample, bounded, sample};
use crate::ComponentGallery;
use crate::catalog::Item;

const GRID_BOX: (f32, f32) = (420., 160.);
const LIST_BOX: (f32, f32) = (420., 260.);
const NOTES_BOX: (f32, f32) = (420., 240.);
const CAPTIONS_BOX: (f32, f32) = (420., 220.);
const CHART_BOX: (f32, f32) = (420., 220.);
const CHART_HEIGHT: f32 = 200.;
const BUILDS: [f64; 3] = [4., 9., 6.];

pub(crate) const ITEMS: &[Item] = &[
    Item {
        name: "list::render",
        source: "board-kit/dashboard/src/list/view.rs",
        used_in: "The heading and context used by Issues, PRs and Actions, and grouped rows. Select a row, fold a group or use the arrow keys. Actions adds a note while a repository loads or when its filter matches nothing.",
        samples: list_render,
        kit: None,
    },
    Item {
        name: "list::GroupCaption",
        source: "board-kit/dashboard/src/list/view/rows.rs",
        used_in: "Captions inside a group from ListDashboard::group_captions, such as SHIPS and PEOPLE in a fleet's group. Not rows: the arrow keys pass over them, and folding the group hides them.",
        samples: group_captions,
        kit: None,
    },
    Item {
        name: "detail_list::DetailList",
        source: "board-kit/dashboard/src/detail_list.rs",
        used_in: "Every list in a detail pane or inspector: PRs reviewers, checks and activity, Copilot Agents sessions and Actions jobs. More than three items start collapsed; a board's `detail.collapse-after` changes the threshold.",
        samples: detail_lists,
        kit: None,
    },
    Item {
        name: "native_grid::NativeGrid",
        source: "board-kit/dashboard/src/native_grid.rs",
        used_in: "Tabular results in the Space Lab project view.",
        samples: native_grid,
        kit: None,
    },
    Item {
        name: "chart::Chart",
        source: "board-kit/dashboard/src/chart.rs",
        used_in: "Result charts in Space Lab and chat canvases.",
        samples: chart,
        kit: None,
    },
];

/// A short list, expanded, and a long one, collapsed to its header. A
/// click, Enter or Space on a header folds or unfolds it.
pub(super) fn detail_lists(
    _: &ComponentGallery,
    tokens: &Tokens,
    _: &mut Window,
    _: &mut Context<ComponentGallery>,
) -> Vec<Sample> {
    let rows = |count: usize| {
        (1..=count).map(|number| {
            div()
                .text_size(tokens.row_font)
                .child(format!("tools/example-{number}/Cargo.toml"))
        })
    };
    let list = |id: &'static str, count: usize| {
        DetailList::new(id, "Risks", "component-gallery")
            .subject("gallery")
            .children(rows(count))
    };
    vec![
        sample(
            "Three items: expanded",
            div()
                .w(px(LIST_BOX.0))
                .child(list("gallery-sample:detail-list-short", 3)),
        ),
        sample(
            "Twelve items: collapsed",
            div()
                .w(px(LIST_BOX.0))
                .child(list("gallery-sample:detail-list-long", 12)),
        ),
    ]
}

pub(super) fn group_captions(
    gallery: &ComponentGallery,
    tokens: &Tokens,
    _: &mut Window,
    _: &mut Context<ComponentGallery>,
) -> Vec<Sample> {
    vec![sample(
        "A fleet's ships and people, each under its caption",
        bounded(CAPTIONS_BOX, tokens, gallery.retained.list_captions.clone()),
    )]
}

pub(super) fn native_grid(
    gallery: &ComponentGallery,
    tokens: &Tokens,
    _: &mut Window,
    _: &mut Context<ComponentGallery>,
) -> Vec<Sample> {
    gallery
        .retained
        .grid
        .iter()
        .map(|grid| sample("3 × 3 fixture", bounded(GRID_BOX, tokens, grid.clone())))
        .collect()
}

pub(super) fn bar_model() -> ChartModel {
    ChartModel {
        kind: ChartKind::Bar,
        title: "Fixture builds per day".into(),
        labels: ["Mon", "Tue", "Wed"].map(str::to_owned).to_vec(),
        category_axis_title: "day".into(),
        value_axis_title: "builds".into(),
        series: vec![Series::new("builds", BUILDS.map(Some).to_vec())],
        ..ChartModel::default()
    }
}

pub(super) fn chart(
    _: &ComponentGallery,
    tokens: &Tokens,
    _: &mut Window,
    _: &mut Context<ComponentGallery>,
) -> Vec<Sample> {
    let chart = Chart::new("gallery-sample:chart", bar_model()).height(px(CHART_HEIGHT));
    vec![sample("Bar", bounded(CHART_BOX, tokens, chart))]
}

pub(super) fn list_render(
    gallery: &ComponentGallery,
    tokens: &Tokens,
    _: &mut Window,
    cx: &mut Context<ComponentGallery>,
) -> Vec<Sample> {
    let heading = list::header(
        "gallery-list",
        "Pull requests",
        "GitHub · Signed in as octo-dev",
        tokens.pad_x,
        cx,
    );
    let list = v_flex().size_full().child(heading).child(
        div()
            .flex_1()
            .min_h_0()
            .child(gallery.retained.list.clone()),
    );
    vec![
        sample(
            "Heading, account context and grouped rows",
            bounded(LIST_BOX, tokens, list),
        ),
        sample(
            "Group notes: loading and empty",
            bounded(NOTES_BOX, tokens, gallery.retained.list_notes.clone()),
        ),
    ]
}
