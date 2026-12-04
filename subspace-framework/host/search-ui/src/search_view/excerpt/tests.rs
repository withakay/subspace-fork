use super::{Kind, LineKind, apply_syntax, normalise, prepare};

fn highlight(text: &str, metadata: &str) -> super::Prepared {
    let mut excerpt = prepare(text, metadata);
    apply_syntax(
        &mut excerpt,
        &*gpui_kit::component::highlighter::HighlightTheme::default_dark(),
        subspace_dashboard::Tokens::one_dark().hair,
    );
    excerpt
}

#[test]
fn diff_lines_have_no_syntax_runs_but_plain_code_does() {
    let excerpt = highlight(
        "+checkout(total)\n-checkout(old_total)\nreturn checkout",
        "checkout.py",
    );
    assert_eq!(excerpt.kind, Kind::Diff);
    assert_eq!(excerpt.lines[0].kind, LineKind::Added);
    assert_eq!(excerpt.lines[1].kind, LineKind::Removed);
    assert!(excerpt.lines[0].syntax.is_empty());
    assert!(excerpt.lines[1].syntax.is_empty());
    assert_eq!(excerpt.lines[2].kind, LineKind::Plain);
    assert!(!excerpt.lines[2].syntax.is_empty());
}

#[test]
fn identifies_paired_inline_code_without_changing_plain_text() {
    let markdown = highlight("Run `make test` now", "");
    assert_eq!(markdown.kind, Kind::InlineCode);
    assert_eq!(markdown.lines[0].text, "Run `make test` now");
    assert_eq!(markdown.lines[0].syntax[0].0, 4..15);
    assert!(markdown.lines[0].syntax[0].1.background_color.is_some());
    let prose = prepare("A normal sentence.", "");
    assert_eq!(prose.kind, Kind::Plain);
    assert_eq!(prose.lines[0].text, "A normal sentence.");
    assert_eq!(prepare("a fragment `without a close", "").kind, Kind::Plain);
    assert_eq!(prepare("`paired` and `unclosed", "").kind, Kind::Plain);
}

#[test]
fn recognised_path_uses_the_existing_syntax_highlighter() {
    let excerpt = highlight("def greet():\n    return 1", "src/main.py");
    assert_eq!(excerpt.language, Some("python"));
    assert!(excerpt.lines.iter().any(|line| !line.syntax.is_empty()));
    assert!(prepare("def greet():", "unknown").language.is_none());
    assert!(
        prepare("def greet():", "discussion about main.py")
            .language
            .is_none()
    );
}

#[test]
fn syntax_takes_precedence_over_inline_code_and_runs_do_not_overlap() {
    let excerpt = highlight("def `checkout`():", "checkout.py");
    let line = &excerpt.lines[0];
    assert!(!line.syntax.is_empty());
    assert!(line.inline.is_empty());
    assert!(
        line.syntax
            .windows(2)
            .all(|pair| pair[0].0.end <= pair[1].0.start)
    );
}

#[test]
fn highlights_respect_multibyte_boundaries_and_empty_lines() {
    let excerpt = highlight("é `checkout` 文\n", "checkout.py");
    for line in &excerpt.lines {
        for (range, _) in &line.syntax {
            assert!(line.text.is_char_boundary(range.start));
            assert!(line.text.is_char_boundary(range.end));
            assert!(range.end <= line.text.len());
        }
    }
    assert_eq!(excerpt.lines.len(), 2);
    assert!(excerpt.lines[1].syntax.is_empty());
    let bad = vec![
        (1..5, gpui_kit::HighlightStyle::default()),
        (0..3, gpui_kit::HighlightStyle::default()),
    ];
    let runs = normalise("éx", bad);
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].0, 0..3);
    let inline = highlight("é `checkout` 文\n", "");
    assert_eq!(inline.lines[0].syntax[0].0, 3..13);
    assert!(inline.lines[1].syntax.is_empty());
}
