# Web Space installs from large repositories

## Intent

A person should be able to install a web Space folder from a GitHub
repository whose archive is larger than the old 64 MiB cap.

## Spec

- The config-only `github.packageDownloadLimitMiB` (default 300, 1 to 1024)
  caps repository, release and local ZIPs.
- With a **Board directory**, the bound GitHub client authorises again, finds
  Git with `find_tool("git")` and fetches only the resolved commit, depth 1
  and blob-filtered, with a sparse checkout of the exact path.
- Tree-mode checks reject symlinks and gitlinks in the folder and its
  ancestors.
- The credential goes to Git only through the child's environment
  configuration, never in arguments, URLs, files or logs.
- The ZIP fallback happens only when Git is missing.

This is a breaking change: `core::config::GitHub` gains
`package_download_limit_mib` and is `non_exhaustive`. Build one with
`GitHub::default()` and set its fields.

## Delivery

Client tests cover the cap, the sparse fetch, the tree checks and the
credential's path, with a fake Git. Web Space tests cover the install paths
and their errors. The web Space's help describes the setting.

## Tasks

- [x] The download cap and its setting.
- [x] The pinned sparse checkout and its checks.
- [x] Web Space install and help.
