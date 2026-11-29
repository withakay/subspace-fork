use std::path::Path;

use super::{Checkout, checkout_with_tool, paths};
use subspace_core::Secret;
use subspace_core::credentials::{Credential, Scheme, Source};

pub(super) mod fixture;
use fixture::Repository;

fn credential() -> Credential {
    Credential::new(
        Secret::new("dummy-test-only-canary-token"),
        Scheme::Bearer,
        Source::ConfigFile("github.token"),
    )
}

#[test]
fn rejects_empty_escaping_and_git_metadata_paths_before_writes() {
    for folder in [
        "",
        "/board",
        "../board",
        "a/../board",
        "a//b",
        "a\\b",
        "a/.git/b",
        "a/./b",
        "a\nb",
        "a:b",
        "a/b.",
        "a/CON",
    ] {
        assert!(paths::folder(folder).is_err(), "{folder:?}");
    }
    assert!(paths::folder("boards/web [literal]").is_ok());
    assert_eq!(
        paths::pattern("boards/web [literal]"),
        "/boards/web \\[literal\\]/\n"
    );
}

#[test]
fn missing_git_is_the_only_fallback_and_never_touches_destination() {
    let repo = Repository::new();
    let destination = repo.root.join("absent");
    let credential = credential();
    let request = repo.request(&credential, &destination, "boards/web [literal]");
    assert!(!checkout_with_tool(request, None).unwrap());
    assert!(!destination.exists());
    let request = repo.request(&credential, &destination, "boards/web [literal]");
    assert!(checkout_with_tool(request, Some(repo.root.join("missing-git"))).is_err());
}

#[test]
fn sparse_partial_checkout_keeps_pinned_commit_after_branch_moves() {
    let repo = Repository::new();
    assert_ne!(
        repo.run_at(
            &repo.root.join("bare.git"),
            &["rev-parse", "refs/heads/main"]
        )
        .trim(),
        repo.pinned
    );
    let destination = repo.root.join("checkout");
    let credential = credential();
    let request = repo.request(&credential, &destination, "boards/web [literal]");
    assert!(checkout_with_tool(request, Some(repo.git.clone())).unwrap());
    assert_eq!(
        std::fs::read_to_string(destination.join("boards/web [literal]/index.html")).unwrap(),
        "pinned board\n"
    );
    assert!(!destination.join("unrelated.txt").exists());
    assert!(!destination.join("boards/other").exists());
    assert_eq!(
        repo.run_at(&destination, &["rev-parse", "HEAD"]).trim(),
        repo.pinned
    );
    assert_eq!(
        repo.run_at(
            &destination,
            &["config", "--get", "remote.origin.partialclonefilter"]
        )
        .trim(),
        "blob:none"
    );
}

#[test]
fn selected_and_ancestor_symlink_and_gitlink_modes_are_rejected_before_checkout() {
    for (mode, folder) in [
        ("120000", "boards/web [literal]/link"),
        ("160000", "boards/web [literal]/submodule"),
        ("120000", "alias"),
        ("160000", "module"),
    ] {
        let mut repo = Repository::new();
        repo.add_mode(mode, folder);
        let selected = if folder.starts_with("boards/") {
            "boards/web [literal]"
        } else {
            folder
        };
        let destination = repo.root.join(format!("reject-{mode}-{}", folder.len()));
        let credential = credential();
        let request = repo.request(&credential, &destination, selected);
        assert!(checkout_with_tool(request, Some(repo.git.clone())).is_err());
        assert!(!destination.join(selected).exists());
    }
}

#[test]
fn selected_folder_below_a_symlink_is_rejected() {
    for mode in ["120000", "160000"] {
        let mut repo = Repository::new();
        repo.add_mode(mode, "alias");
        let destination = repo.root.join("ancestor");
        let credential = credential();
        assert!(
            checkout_with_tool(
                repo.request(&credential, &destination, "alias/board"),
                Some(repo.git.clone())
            )
            .is_err()
        );
        assert!(!destination.join("alias").exists());
    }
}

#[test]
fn existing_destination_is_never_reused_or_removed() {
    let repo = Repository::new();
    let destination = repo.root.join("existing");
    std::fs::create_dir(&destination).unwrap();
    std::fs::write(destination.join("sentinel"), "preserve").unwrap();
    let credential = credential();
    assert!(
        checkout_with_tool(
            repo.request(&credential, &destination, "boards/web [literal]"),
            Some(repo.git.clone())
        )
        .is_err()
    );
    assert_eq!(
        std::fs::read_to_string(destination.join("sentinel")).unwrap(),
        "preserve"
    );
}

#[test]
fn untrusted_transport_cannot_be_chosen_by_production_repository_name() {
    assert!(super::remote("https://attacker.test/repo").is_err());
    assert!(super::remote("acme/repo.git/extra").is_err());
    assert_eq!(
        super::remote("acme/board").unwrap(),
        "https://github.com/acme/board.git"
    );
}

fn request<'a>(credential: &'a Credential, destination: &'a Path) -> Checkout<'a> {
    Checkout {
        credential,
        destination,
        commit: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        folder: "board",
        remote: "https://github.com/acme/board.git".into(),
        local_test: false,
    }
}

#[test]
fn credential_is_only_in_ephemeral_child_environment_not_arguments_or_errors() {
    let credential = credential();
    let checkout = request(&credential, Path::new("/dummy-test-only/checkout"));
    let command = super::environment::command(Path::new("git"), &checkout, &["fetch", "origin"]);
    let arguments = format!("{:?}", command.get_args().collect::<Vec<_>>());
    assert!(!arguments.contains(credential.value.expose()));
    assert!(!arguments.contains("Authorization"));
    let environment = command
        .get_envs()
        .filter_map(|(key, value)| {
            value.map(|value| {
                (
                    key.to_string_lossy().into_owned(),
                    value.to_string_lossy().into_owned(),
                )
            })
        })
        .collect::<Vec<_>>();
    assert!(
        environment
            .iter()
            .any(|(key, value)| key.starts_with("GIT_CONFIG_VALUE_")
                && value.starts_with("Authorization: Basic "))
    );
    assert!(
        !environment
            .iter()
            .any(|(key, _)| key.starts_with("GIT_TRACE") || key == "GH_TOKEN")
    );
    let message = super::failed().to_string();
    assert!(!message.contains(credential.value.expose()));
}
