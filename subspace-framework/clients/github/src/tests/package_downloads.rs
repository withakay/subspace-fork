use super::{client, package_reads::discovery_reply, serve, token};
use serde_json::json;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

#[test]
fn configured_archive_limit_rejects_response_bytes_with_actionable_guidance() {
    let url = serve(Arc::new(move |request| {
        if request.line.contains("/zipball/") {
            return (200, "x".repeat(1_048_577));
        }
        (200, discovery_reply(&request.line).to_string())
    }));
    let bound = client(url, &token("dummy-test-only-token"))
        .bind_read("ann")
        .unwrap()
        .with_package_download_limit_mib(1)
        .unwrap();
    let error = bound
        .download_repository("acme/board", &"a".repeat(40))
        .unwrap_err();
    assert!(matches!(
        error,
        subspace_core::http::Error::Status { status: 413, .. }
    ));
    let message = error.to_string();
    assert!(message.contains("1048577 bytes"));
    assert!(message.contains("1 MiB"));
    assert!(message.contains("github.packageDownloadLimitMiB"));
    assert!(message.contains("folder path"));
}

#[test]
fn configured_archive_limit_rejects_release_metadata_before_asset_request() {
    let downloads = Arc::new(AtomicUsize::new(0));
    let seen = downloads.clone();
    let url = serve(Arc::new(move |request| {
        if request.line.contains("/releases/assets/") {
            seen.fetch_add(1, Ordering::SeqCst);
        }
        let mut reply = discovery_reply(&request.line);
        if request.line.contains("/releases/7 ") {
            reply["assets"][0]["size"] = json!(2_097_152);
        }
        (200, reply.to_string())
    }));
    let bound = client(url, &token("dummy-test-only-token"))
        .bind_read("ann")
        .unwrap()
        .with_package_download_limit_mib(1)
        .unwrap();
    let message = bound
        .download_release("acme/board", 7, "board.zip", false)
        .unwrap_err()
        .to_string();
    assert!(message.contains("2.00 MiB"));
    assert!(message.contains("1 MiB"));
    assert!(message.contains("github.packageDownloadLimitMiB"));
    assert!(!message.contains("folder path"));
    assert_eq!(downloads.load(Ordering::SeqCst), 0);
}

#[test]
fn invalid_archive_cap_cannot_be_installed_on_a_binding() {
    let url = serve(Arc::new(move |request| {
        (200, discovery_reply(&request.line).to_string())
    }));
    for cap in [0, 1025] {
        let message = client(url.clone(), &token("dummy-test-only-token"))
            .bind_read("ann")
            .unwrap()
            .with_package_download_limit_mib(cap)
            .err()
            .unwrap()
            .to_string();
        assert!(message.contains("github.packageDownloadLimitMiB"));
    }
}

#[test]
fn git_folder_operation_rechecks_authorization_before_rejecting_invalid_sha() {
    let memberships = Arc::new(AtomicUsize::new(0));
    let seen = memberships.clone();
    let url = serve(Arc::new(move |request| {
        assert_eq!(request.authorization, "Bearer dummy-test-only-bound-token");
        if request.line.contains("/memberships/orgs/acme ") {
            seen.fetch_add(1, Ordering::SeqCst);
        }
        (200, discovery_reply(&request.line).to_string())
    }));
    let credential = token("dummy-test-only-bound-token");
    let bound = client(url, &credential).bind_read("ann").unwrap();
    *credential.lock().unwrap() = "dummy-test-only-switched-token".into();
    for read in [&bound, &bound.clone()] {
        let error = read
            .checkout_repository_folder(
                "acme/board",
                "invalid-sha",
                "board",
                std::path::Path::new("unused-test-destination"),
            )
            .unwrap_err();
        assert!(error.to_string().contains("40-character"));
        assert!(!error.to_string().contains("dummy-test-only"));
    }
    assert_eq!(memberships.load(Ordering::SeqCst), 2);
}
