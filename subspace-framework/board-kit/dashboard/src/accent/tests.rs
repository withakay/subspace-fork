use super::{marks, text, theme_marks};
use crate::Tokens;
use gpui_kit::{Hsla, rgb};

fn light() -> Tokens {
    let white = Hsla::from(rgb(0xffffff));
    let ink = Hsla::from(rgb(0x202020));
    Tokens {
        accent: rgb(0xffcc00).into(),
        bg: white,
        pane: white,
        surface: white,
        sidebar: white,
        chrome: white,
        select: rgb(0xeeeeee).into(),
        hair: rgb(0xf3f3f3).into(),
        fg: ink,
        fg_strong: ink,
        line: rgb(0xcccccc).into(),
        ..Tokens::one_dark()
    }
}

#[test]
fn a_passing_accent_stays_exactly_the_same() {
    let tokens = Tokens::one_dark();
    let mark = text(&tokens);
    assert!(mark.raw() >= mark.minimum());
    assert_eq!(mark.drawn(), tokens.accent);
}

#[test]
fn faint_accents_meet_each_required_ratio_in_light_and_dark() {
    for tokens in [light(), Tokens::one_dark()] {
        for mark in marks(&tokens) {
            assert!(
                mark.measured() >= mark.minimum(),
                "{}: {}",
                mark.name(),
                mark.measured()
            );
        }
    }
    let tokens = light();
    assert!(text(&tokens).raw() < 2.);
    assert!(text(&tokens).drawn().l < tokens.accent.l);
}

#[test]
fn theme_tones_override_primary_and_invalid_documents_fail() {
    let document = r##"{
        "name": "Example",
        "themes": [{
            "name": "Example Light", "mode": "light",
            "colors": {
                "background": "#ffffff", "foreground": "#202020",
                "caret": "#000000", "primary.background": "#ffff00"
            },
            "subspace": { "tones": { "accent": "#0000ff" } }
        }]
    }"##;
    let variants = theme_marks(document).unwrap();
    assert_eq!(variants.len(), 1);
    assert_eq!(variants[0].0, "Example Light");
    let mark = variants[0]
        .1
        .iter()
        .find(|mark| mark.name() == "accent text")
        .unwrap();
    assert!(mark.raw() >= 4.5);
    assert!(theme_marks("not json").is_err());
    assert!(theme_marks(&document.replace("#0000ff", "invalid")).is_err());
    let mut root: serde_json::Value = serde_json::from_str(document).unwrap();
    let metadata = root["themes"][0]
        .as_object_mut()
        .unwrap()
        .remove("subspace")
        .unwrap();
    root["subspace"] = metadata;
    assert_eq!(theme_marks(&root.to_string()).unwrap(), variants);
}

#[test]
fn glass_geometry_and_joined_dimensions_are_not_changed_by_accent_correction() {
    let original = Tokens::one_dark();
    let mut faint = original;
    faint.accent = faint.bg;
    assert_eq!(
        crate::glass::material(true, &original),
        crate::glass::material(true, &faint)
    );
    assert_eq!(
        faint.controls.joined_lozenge,
        original.controls.joined_lozenge
    );
    assert!(text(&faint).measured() >= 4.5);
}
