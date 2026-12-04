use super::{GPUI_KIT_THEMES, SUBSPACE_THEMES};
use subspace_dashboard::accent;

#[test]
fn every_bundled_variant_meets_shared_accent_contrast() {
    let mut variants = 0;
    let mut adjusted = 0;
    let mut failures = Vec::new();
    for (file, document) in SUBSPACE_THEMES.iter().chain(GPUI_KIT_THEMES) {
        let measured =
            accent::theme_marks(document).unwrap_or_else(|error| panic!("{file}: {error}"));
        assert!(!measured.is_empty(), "{file} contains no variants");
        for (variant, marks) in measured {
            variants += 1;
            for mark in marks {
                adjusted += usize::from(mark.raw() < mark.minimum());
                if mark.measured() < mark.minimum() {
                    failures.push(format!(
                        "{variant}: {} {:.2}:1, needs {}",
                        mark.name(),
                        mark.measured(),
                        mark.minimum()
                    ));
                }
            }
        }
    }
    assert!(variants > 0 && adjusted > 0);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
