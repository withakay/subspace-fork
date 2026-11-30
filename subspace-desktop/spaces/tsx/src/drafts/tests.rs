use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::path::Path;

use super::{APP_ID_PREFIX, Drafts, KEY_ID, MANIFEST, Name, Origin, RelPath, Template, app_id};
use crate::store::Paths;

fn store() -> (tempfile::TempDir, Paths, Drafts) {
    let folder = tempfile::tempdir().unwrap();
    let paths = Paths::beside(&folder.path().join("config.json"));
    let drafts = Drafts::of(&paths);
    (folder, paths, drafts)
}

fn name(text: &str) -> Name {
    Name::parse(text).unwrap()
}

fn minimal(drafts: &Drafts, text: &str) -> super::Draft {
    drafts
        .create(&name(text), Origin::Template(Template::Minimal))
        .unwrap()
}

#[test]
fn names_and_paths_refuse_anything_outside_the_draft() {
    for bad in [
        "",
        "A",
        "1x",
        "a/b",
        "a..b.",
        "../x",
        "x y",
        &"a".repeat(41),
    ] {
        assert!(Name::parse(bad).is_err(), "{bad:?}");
    }
    assert!(Name::parse("cpu-panel-2").is_ok());
    for bad in [
        "",
        "/etc/passwd",
        "../x",
        "a/../../x",
        ".nsh/out",
        "src/.hidden",
        "a\\b",
        "a//b",
    ] {
        assert!(RelPath::parse(bad).is_err(), "{bad:?}");
    }
    assert_eq!(RelPath::parse("src/App.tsx").unwrap().language(), "tsx");
}

#[test]
fn a_new_draft_is_an_owner_only_project_with_its_own_identity() {
    let (_folder, paths, drafts) = store();
    let draft = minimal(&drafts, "hello");
    let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&paths.drafts()), 0o700);
    assert_eq!(mode(&draft.dir), 0o700);
    assert_eq!(draft.identity.app_id, format!("{APP_ID_PREFIX}hello"));
    assert_eq!(draft.identity.key_id, KEY_ID);
    assert!(!draft.identity.install.is_empty());
    let manifest = draft.read(&RelPath::parse(MANIFEST).unwrap()).unwrap();
    assert!(manifest.contains("\"id\": \"draft.hello\""), "{manifest}");
    let files: Vec<String> = draft
        .files()
        .unwrap()
        .iter()
        .map(|f| f.path.to_string())
        .collect();
    assert!(files.contains(&"App.tsx".to_owned()), "{files:?}");
    assert_eq!(drafts.list().len(), 1);
}

#[test]
fn a_symlink_in_a_draft_is_refused_for_reading_writing_and_listing() {
    let (folder, _paths, drafts) = store();
    let draft = minimal(&drafts, "escape");
    let outside = folder.path().join("secret.txt");
    std::fs::write(&outside, "secret").unwrap();
    symlink(&outside, draft.dir.join("link.tsx")).unwrap();
    symlink(folder.path(), draft.dir.join("up")).unwrap();
    let link = RelPath::parse("link.tsx").unwrap();
    assert!(draft.read(&link).unwrap_err().contains("symlink"));
    assert!(draft.write(&link, "x").unwrap_err().contains("symlink"));
    assert!(
        draft
            .write(&RelPath::parse("up/x.tsx").unwrap(), "x")
            .unwrap_err()
            .contains("symlink")
    );
    assert!(draft.files().unwrap_err().contains("symlink"));
    assert_eq!(std::fs::read_to_string(&outside).unwrap(), "secret");
    assert!(!folder.path().join("x.tsx").exists());
}

#[test]
fn a_symlinked_draft_folder_is_not_a_draft() {
    let (folder, paths, drafts) = store();
    minimal(&drafts, "real");
    let elsewhere = folder.path().join("elsewhere");
    std::fs::create_dir(&elsewhere).unwrap();
    symlink(&elsewhere, paths.drafts().join("fake")).unwrap();
    assert!(drafts.open(&name("fake")).is_err());
    let names: Vec<String> = drafts.list().iter().map(|d| d.name.to_string()).collect();
    assert_eq!(names, ["real"]);
}

#[test]
fn a_draft_keeps_its_app_id_whatever_its_manifest_says() {
    let (_folder, paths, drafts) = store();
    let draft = minimal(&drafts, "pinned");
    let manifest = RelPath::parse(MANIFEST).unwrap();
    draft
        .write(&manifest, r#"{"name":"Mine","id":"dev.subspace.system-monitor","capabilities":{"host":["subspace.system.metrics"]}}"#)
        .unwrap();
    let draft = drafts.open(&name("pinned")).unwrap();
    assert_eq!(draft.identity.app_id, "draft.pinned");
    assert_eq!(draft.title, "Mine");
    assert_eq!(draft.identity.declared.len(), 1);
    // Its storage is under its own app ID and the unsigned key.
    assert_eq!(
        paths.data(&draft.identity.app_id, &draft.identity.key_id),
        paths.data("draft.pinned", KEY_ID)
    );
    assert_ne!(
        paths.data(&draft.identity.app_id, &draft.identity.key_id),
        paths.data("dev.subspace.system-monitor", &draft.identity.key_id)
    );
    assert!(draft.delete_file(&manifest).is_err());
}

#[test]
fn a_fork_keeps_the_sources_and_takes_a_new_app_id() {
    let (_folder, _paths, drafts) = store();
    let map = serde_json::json!({
        "version": 3,
        "sources": ["App.tsx", "src/view.tsx", "../outside.ts", "/abs.ts", "NSH.json", "build.rs"],
        "sourcesContent": ["import './src/view';", "export const v = 1;", "no", "no", "{\"rust\":[\"x\"]}", "no"],
    })
    .to_string();
    let draft = drafts
        .create(
            &name("monitor-fork"),
            Origin::Package {
                name: "System monitor".into(),
                source_map: map,
                host: vec!["subspace.system.facts".into()],
            },
        )
        .unwrap();
    assert_eq!(app_id(&draft.name), "draft.monitor-fork");
    assert_eq!(
        draft
            .read(&RelPath::parse("src/view.tsx").unwrap())
            .unwrap(),
        "export const v = 1;"
    );
    let files: Vec<String> = draft
        .files()
        .unwrap()
        .iter()
        .map(|f| f.path.to_string())
        .collect();
    assert!(
        !files
            .iter()
            .any(|f| f.contains("outside") || f.contains("abs")),
        "{files:?}"
    );
    assert!(!files.iter().any(|f| f == "build.rs"), "{files:?}");
    let manifest = draft.read(&RelPath::parse(MANIFEST).unwrap()).unwrap();
    assert!(!manifest.contains("rust"), "{manifest}");
    assert_eq!(draft.title, "System monitor (fork)");
    assert_eq!(draft.identity.declared.len(), 1);
}

#[test]
fn deleting_a_draft_removes_its_files_data_and_install() {
    let (_folder, paths, drafts) = store();
    let first = minimal(&drafts, "gone");
    let data = paths.data(&first.identity.app_id, KEY_ID);
    std::fs::create_dir_all(&data).unwrap();
    drafts.delete(&paths, &name("gone")).unwrap();
    assert!(!first.dir.exists());
    assert!(!data.exists());
    let again = minimal(&drafts, "gone");
    assert_ne!(again.identity.install, first.identity.install);
}

#[test]
fn free_names_count_up_from_a_slug() {
    let (_folder, _paths, drafts) = store();
    assert_eq!(
        drafts.free_name("System monitor").unwrap().as_str(),
        "system-monitor"
    );
    minimal(&drafts, "system-monitor");
    assert_eq!(
        drafts.free_name("System monitor").unwrap().as_str(),
        "system-monitor-2"
    );
    assert_eq!(drafts.free_name("42").unwrap().as_str(), "panel-42");
}

#[test]
fn every_template_passes_the_draft_guard() {
    let (_folder, _paths, drafts) = store();
    for (index, template) in [Template::Minimal, Template::SystemMonitor, Template::Shader]
        .into_iter()
        .enumerate()
    {
        let draft = drafts
            .create(&name(&format!("t{index}")), Origin::Template(template))
            .unwrap();
        let checked = crate::guard::before_run(&draft.dir, &draft.identity.app_id);
        assert!(checked.is_ok(), "{template:?}: {checked:?}");
    }
}
