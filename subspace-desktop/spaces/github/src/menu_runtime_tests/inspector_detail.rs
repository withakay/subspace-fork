//! The inspector's pull request: the arrow keys, the full detail and the
//! state glyphs' slot.

use super::workspace::{load_detail, load_sample_view};
use super::{settle, setup};
use crate::Github;
use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt as _;
use subspace_framework::dashboard::density::Density;

#[gpui_kit::test]
fn arrow_keys_show_the_next_pull_request_in_the_inspector(cx: &mut TestAppContext) {
    let (board, cx) = setup(cx, 1600.);
    board.update(cx, load_sample_view);
    settle(cx);
    let rows: Vec<String> = board.read_with(cx, |board, _| {
        board.list.rows().map(|row| row.key.to_string()).collect()
    });
    let selected = |board: &gpui_kit::Entity<Github>, cx: &mut gpui_kit::VisualTestContext| {
        board.read_with(cx, |board, _| {
            let key = board.list.selected().map(ToString::to_string);
            (key.unwrap_or_default(), board.list.open_row().is_some())
        })
    };
    board.update_in(cx, |board, window, cx| board.focus.focus(window, cx));
    cx.simulate_keystrokes("down");
    settle(cx);
    assert_eq!(selected(&board, cx), (rows[0].clone(), false));
    cx.simulate_keystrokes("down down up");
    settle(cx);
    assert_eq!(
        selected(&board, cx),
        (rows[1].clone(), false),
        "past the headers"
    );
    cx.update(|window, _| assert!(window.try_find("gh-peek-title").is_some()));
}

#[gpui_kit::test]
fn the_full_detail_fills_the_inspector_and_its_header_is_a_strip(cx: &mut TestAppContext) {
    let (board, cx) = setup(cx, 1600.);
    board.update(cx, load_detail);
    board.update(cx, |board, cx| {
        assert!(!board.full_detail(), "summary remains the default");
        board.list.close_detail();
        board.set_full_detail(true, cx);
    });
    settle(cx);
    cx.update(|window, _| {
        assert!(window.try_find("gh-full-detail").is_some());
        assert!(window.try_find("gh-peek-title").is_none());
        assert!(window.try_find("gh-peek-actions").is_none());
        assert_eq!(window.find("gh-detail-state").label(), Some("State: Open"));
        let strip = window.find("workspace-tab-strip").bounds();
        let inspector = window.find("github-inspector").bounds();
        assert_eq!(inspector.top(), strip.top(), "the headers start level");
    });
    cx.update(|window, cx| window.click(("gh-assign", 3usize), cx));
    settle(cx);
    cx.update(|window, _| assert!(window.try_find("menu").is_some()));
    cx.simulate_keystrokes("escape");
    settle(cx);
    board.update(cx, |board, cx| board.set_full_detail(false, cx));
    settle(cx);
    cx.update(|window, _| assert!(window.try_find("gh-full-detail").is_none()));
}

#[gpui_kit::test]
fn every_state_glyph_takes_one_slot_so_titles_line_up(cx: &mut TestAppContext) {
    use subspace_framework::client_github::model::PrState;
    let (board, cx) = setup(cx, 1600.);
    board.update(cx, |board, cx| {
        load_sample_view(board, cx);
        let states = [
            PrState::Draft,
            PrState::Open,
            PrState::Merged,
            PrState::Closed,
        ];
        let account = board.data.get_mut("test-alpha").expect("loaded");
        let items = &mut account.sections.get_mut(board.section).expect("view").items;
        for (item, state) in items.iter_mut().zip(states) {
            item.state = state;
        }
        board.rebuild(cx);
    });
    settle(cx);
    let keys: Vec<String> = board.read_with(cx, |board, _| {
        board
            .list
            .rows()
            .take(4)
            .map(|row| row.key.to_string())
            .collect()
    });
    assert_eq!(keys.len(), 4);
    cx.update(|window, _| {
        let slots: Vec<_> = keys
            .iter()
            .map(|key| window.find(format!("gh-row:{key}")).bounds())
            .collect();
        for slot in &slots {
            assert_eq!(slot.size.width, slots[0].size.width, "one slot width");
            assert_eq!(slot.right(), slots[0].right(), "the titles start level");
        }
    });
}

#[gpui_kit::test]
fn full_detail_title_respects_the_heading_size(cx: &mut TestAppContext) {
    let (board, cx) = setup(cx, 1600.);
    board.update(cx, load_detail);
    board.update(cx, |board, cx| {
        board.list.close_detail();
        board.set_full_detail(true, cx);
    });
    settle(cx);
    let title_height = cx.update(|window, _| window.find("gh-detail-title").bounds().size.height);
    board.update(cx, |_, cx| {
        cx.set_global(Density::from_json(r#"{"--heading-font":"10px"}"#));
        cx.notify();
    });
    settle(cx);
    cx.update(|window, _| {
        let compact = window.find("gh-detail-title").bounds().size.height;
        assert!(
            compact < title_height,
            "reducing the heading setting did not shrink the title: {title_height:?} to {compact:?}"
        );
    });
}

#[gpui_kit::test]
fn only_full_detail_uses_classic_pr_metadata_in_the_list(cx: &mut TestAppContext) {
    let (board, cx) = setup(cx, 1600.);
    board.update(cx, load_sample_view);
    settle(cx);
    let additions = "github-pr-metadata:octo-org/api#421:2";
    cx.update(|window, _| assert!(window.try_find(additions).is_none()));
    board.update(cx, |board, cx| board.set_full_detail(true, cx));
    settle(cx);
    cx.update(|window, cx| {
        assert!(
            window.try_find(additions).is_some(),
            "missing Classic metadata"
        );
        let width = subspace_framework::dashboard::Tokens::current(cx).row_font
            * subspace_framework::dashboard::list::GLYPH_SLOT_EM;
        for index in 0..2 {
            let slot = window.find(format!("github-pr-metadata:octo-org/api#421:{index}"));
            // Bounds round fractional em widths to rendered pixels.
            let error = f32::from(slot.bounds().size.width - width).abs();
            assert!(error * window.scale_factor() <= 1.0, "fixed status slot");
        }
    });
    board.update(cx, |board, cx| board.set_full_detail(false, cx));
    settle(cx);
    cx.update(|window, _| assert!(window.try_find(additions).is_none()));
}
