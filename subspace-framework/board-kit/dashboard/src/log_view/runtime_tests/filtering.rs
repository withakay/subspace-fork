use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{TestAppContext, px, size};
use subspace_core::log::Level;

use super::virtualization::{mount, record};

#[gpui_kit::test]
fn equal_count_filters_replace_rows_and_copy_all_matches(cx: &mut TestAppContext) {
    let records = (1..=200)
        .map(|seq| {
            let mut record = record(seq);
            record.target = if seq % 2 == 0 { "beta" } else { "alpha" }.into();
            record
        })
        .collect();
    let (view, cx) = mount(cx, records);
    cx.simulate_resize(size(px(2400.), px(600.)));
    super::toolbar::settle(cx);
    cx.update(|window, cx| {
        window.click("log-search", cx);
        window.input("alpha", cx);
    });
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.render_frame(cx);
        assert!(window.find(("log-message", 1_u64)).visible());
        assert!(window.try_find(("log-message", 199_u64)).is_none());
        window.click("log-copy", cx);
        let copied = cx.read_from_clipboard().unwrap().text().unwrap();
        assert_eq!(copied.lines().count(), 100);
        assert!(copied.contains("Synthetic offline record 199"));
        assert!(!copied.contains("beta"));
        window.click("log-search", cx);
        for _ in 0..5 {
            window.press("backspace", cx);
        }
        window.input("beta", cx);
    });
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.render_frame(cx);
        assert!(window.find(("log-message", 2_u64)).visible());
        assert!(window.try_find(("log-message", 1_u64)).is_none());
    });
    view.update(cx, |view, cx| {
        view.set_target("alpha");
        cx.notify();
    });
    cx.update(|window, cx| {
        window.render_frame(cx);
        assert!(window.try_find(("log-message", 2_u64)).is_none());
        window.click("log-copy", cx);
        assert_eq!(
            cx.read_from_clipboard().unwrap().text().unwrap_or_default(),
            ""
        );
    });
}

#[gpui_kit::test]
fn level_and_target_changes_refresh_matching_identities(cx: &mut TestAppContext) {
    let mut warning = record(2);
    warning.level = Level::Warn;
    warning.target = "other".into();
    let (view, cx) = mount(cx, vec![record(1), warning]);
    view.update(cx, |view, cx| view.set_level(Level::Warn, cx));
    cx.update(|window, cx| {
        window.render_frame(cx);
        assert!(window.find(("log-message", 2_u64)).visible());
        assert!(window.try_find(("log-message", 1_u64)).is_none());
    });
    view.update(cx, |view, cx| {
        view.set_level(Level::Info, cx);
        view.set_target("virtual-log-fixture");
    });
    cx.update(|window, cx| {
        window.render_frame(cx);
        assert!(window.find(("log-message", 1_u64)).visible());
        assert!(window.try_find(("log-message", 2_u64)).is_none());
    });
    view.update(cx, |view, cx| {
        view.set_target("other");
        cx.notify();
    });
    cx.update(|window, cx| {
        window.render_frame(cx);
        assert!(window.find(("log-message", 2_u64)).visible());
        assert!(window.try_find(("log-message", 1_u64)).is_none());
    });
}
