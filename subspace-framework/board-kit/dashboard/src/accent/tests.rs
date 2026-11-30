use gpui_kit::{Hsla, rgb};

use super::{marks, text, theme_marks};
use crate::Tokens;

fn solid(hex: u32) -> Hsla {
    rgb(hex).into()
}

/// A fictional light theme's colours: a yellow accent on light surfaces.
fn yellow_light() -> Tokens {
    let (light, white, ink) = (solid(0xf5f5f5), solid(0xffffff), solid(0x292929));
    Tokens {
        accent: solid(0xffcc00),
        bg: light,
        pane: white,
        surface: white,
        sidebar: light,
        chrome: light,
        select: solid(0xeef6f9),
        fg: ink,
        fg_strong: ink,
        line: solid(0xe0e0e0),
        ..Tokens::one_dark()
    }
}

#[test]
fn an_accent_that_already_passes_is_drawn_as_it_is() {
    let tokens = Tokens::one_dark();
    let mark = text(&tokens);
    assert!(mark.raw() >= mark.minimum(), "{}", mark.raw());
    assert_eq!(mark.drawn(), tokens.accent);
}

#[test]
fn a_faint_accent_darkens_towards_the_strong_text_until_it_passes() {
    let tokens = yellow_light();
    let mark = text(&tokens);
    assert!(mark.raw() < 2.0, "yellow on light grey: {:.2}", mark.raw());
    assert!(mark.measured() >= 4.5, "{:.2}", mark.measured());
    assert!(mark.drawn().l < tokens.accent.l, "darker than the accent");
}

#[test]
fn every_mark_passes_after_the_rule_in_light_and_dark() {
    for tokens in [yellow_light(), Tokens::one_dark()] {
        for mark in marks(&tokens) {
            assert!(
                mark.measured() >= mark.minimum(),
                "{}: {:.2}",
                mark.name(),
                mark.measured()
            );
        }
    }
}

#[test]
fn a_theme_document_gives_each_variant_its_marks_with_its_tones() {
    let document = r##"{
        "name": "Test",
        "themes": [{
            "name": "Test Light",
            "mode": "light",
            "colors": {
                "background": "#ffffff",
                "foreground": "#202020",
                "caret": "#000000",
                "primary.background": "#ffff00"
            },
            "subspace": { "tones": { "accent": "#0000ff" } }
        }]
    }"##;
    let variants = theme_marks(document).unwrap();
    assert_eq!(variants.len(), 1);
    let (name, marks) = &variants[0];
    assert_eq!(name, "Test Light");
    let text = marks
        .iter()
        .find(|mark| mark.name() == "accent text")
        .unwrap();
    // The tone wins over `primary`: blue on white passes as it is.
    assert!(text.raw() >= 4.5, "{:.2}", text.raw());
    assert!(theme_marks("not json").is_err());
}
