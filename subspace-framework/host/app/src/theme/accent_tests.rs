//! Theme lint: every bundled theme draws each accent mark at its contrast
//! minimum after the accent rule (`subspace_dashboard::accent`). The test
//! prints the marks whose theme colour failed on its own, so a theme author
//! can see which ones the rule adjusts: run it with `--nocapture`.

use subspace_dashboard::accent::{self, VariantMarks};

use super::{GPUI_KIT_THEMES, SUBSPACE_THEMES};

fn bundled() -> Vec<VariantMarks> {
    SUBSPACE_THEMES
        .iter()
        .chain(GPUI_KIT_THEMES)
        .flat_map(|(file, document)| {
            accent::theme_marks(document).unwrap_or_else(|error| panic!("{file}: {error}"))
        })
        .collect()
}

/// The marks whose theme colour fails on its own, as report lines.
fn adjusted(variants: &[VariantMarks]) -> Vec<String> {
    variants
        .iter()
        .flat_map(|(theme, marks)| {
            marks
                .iter()
                .filter(|mark| mark.raw() < mark.minimum())
                .map(move |mark| {
                    format!(
                        "{theme}: {} {:.2}:1 -> {:.2}:1 (needs {}:1)",
                        mark.name(),
                        mark.raw(),
                        mark.measured(),
                        mark.minimum()
                    )
                })
        })
        .collect()
}

#[test]
fn every_bundled_theme_draws_its_accent_marks_legibly() {
    let variants = bundled();
    assert_eq!(variants.len(), 43);
    let failures: Vec<String> = variants
        .iter()
        .flat_map(|(theme, marks)| {
            marks
                .iter()
                .filter(|mark| mark.measured() < mark.minimum())
                .map(move |mark| format!("{theme}: {} {:.2}", mark.name(), mark.measured()))
        })
        .collect();
    assert!(failures.is_empty(), "{failures:#?}");
    let report = adjusted(&variants);
    println!("Accent marks the rule adjusts:\n{}", report.join("\n"));
    assert!(!report.is_empty(), "some bundled accents need the rule");
}
