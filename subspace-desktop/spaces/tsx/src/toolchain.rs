//! nsh, for drafts: build a draft's bundle, run its tests headless and keep
//! the output, and the runtime log of its last run. Output lives in the
//! draft's `.nsh/` folder, which the editor and agents never write.
//!
//! nsh runs only after the draft guard passes, with a cleared environment,
//! and on macOS in a sandbox: it reads only the draft, its own install and
//! the system, writes only the draft's `.nsh/` folder and has no network.

use std::fs;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use serde_json::Value;
use sha2::Digest as _;
use subspace_framework::core::path::find_tool;

use crate::drafts::Draft;

mod process;
mod sandbox;
#[cfg(test)]
use process::plain;
use process::{failed, wait};
#[cfg(test)]
use sandbox::install_dir;
use sandbox::{SANDBOX_EXEC, sandboxed};

/// How long a build or test run may take.
const RUN_LIMIT: Duration = Duration::from_secs(180);
/// The most output kept from one run, and of the runtime log.
const LOG_MAX: usize = 128 * 1024;
/// The largest bundle a draft may run.
const BUNDLE_MAX: u64 = 8 * 1024 * 1024;

/// What a build or test run said.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Outcome {
    pub(crate) passed: bool,
    pub(crate) output: String,
}

/// Which log of a draft.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Log {
    Build,
    Test,
    Runtime,
}

impl Log {
    pub(crate) const ALL: [Self; 3] = [Self::Build, Self::Test, Self::Runtime];

    fn file(self) -> &'static str {
        match self {
            Self::Build => "build.log",
            Self::Test => "test.log",
            Self::Runtime => "runtime.log",
        }
    }

    pub(crate) fn title(self) -> &'static str {
        match self {
            Self::Build => "Build",
            Self::Test => "Test",
            Self::Runtime => "Runtime",
        }
    }
}

/// A built draft, ready to run.
pub(crate) struct Built {
    pub(crate) source: String,
    pub(crate) source_map: Option<String>,
    /// The bundle's hash: a new build restarts the draft.
    pub(crate) sha256: String,
}

/// The nsh to run, found once: `NSH`, `nsh` at an absolute path from
/// `find_tool`, or the one mise installed (`mise which nsh`, run from `/`, never from a
/// draft). It is the canonical path of the real binary, never a shim, so a
/// draft's folder cannot choose which nsh or which mise configuration runs.
pub(crate) fn find_nsh() -> Result<PathBuf, String> {
    static FOUND: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    if let Some(found) = FOUND.get() {
        return Ok(found.clone());
    }
    let found = locate_nsh()?;
    Ok(FOUND.get_or_init(|| found).clone())
}

fn locate_nsh() -> Result<PathBuf, String> {
    let named = std::env::var_os("NSH").map(PathBuf::from);
    let on_path = find_tool("nsh").ok();
    named
        .into_iter()
        .chain(on_path)
        .filter(|candidate| candidate.is_absolute())
        .filter_map(|candidate| fs::canonicalize(candidate).ok())
        .find(|candidate| candidate.is_file() && !is_shim(candidate))
        .or_else(mise_nsh)
        .ok_or_else(|| {
            "nsh is not installed. Install it with `mise use -g github:longbridge/nsh@0.7.1`, or set NSH to its absolute path, then restart the app.".to_owned()
        })
}

/// Whether `binary` is mise itself, which a shim resolves to.
fn is_shim(binary: &Path) -> bool {
    binary.file_name().is_some_and(|name| name == "mise")
}

/// The nsh mise installed, asked from `/` so only the global configuration
/// counts.
fn mise_nsh() -> Option<PathBuf> {
    let output = mise_which_nsh(mise_binary()?)?;
    installed_nsh(output)
}

/// mise itself: on `PATH`, or where its installer or Homebrew puts it.
fn mise_binary() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    find_tool("mise")
        .ok()
        .filter(|candidate| candidate.is_absolute())
        .into_iter()
        .chain(home.map(|home| home.join(".local/bin/mise")))
        .chain([PathBuf::from("/opt/homebrew/bin/mise")])
        .find(|candidate| candidate.is_file())
}

/// `mise which nsh`, asked from `/`.
fn mise_which_nsh(mise: PathBuf) -> Option<std::process::Output> {
    Command::new(mise)
        .args(["which", "nsh"])
        .current_dir("/")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()
}

/// The canonical nsh that `mise which nsh` printed, if it succeeded and
/// names a real binary rather than a shim.
fn installed_nsh(output: std::process::Output) -> Option<PathBuf> {
    let path = PathBuf::from(String::from_utf8(output.stdout).ok()?.trim());
    let path = fs::canonicalize(path).ok()?;
    // A shim resolves to mise itself.
    let shim = path.file_name().is_some_and(|name| name == "mise");
    (output.status.success() && path.is_absolute() && path.is_file() && !shim).then_some(path)
}

/// Builds `draft` into `.nsh/out` and keeps the output as its build log.
pub(crate) fn build(draft: &Draft) -> Outcome {
    let outcome = run_nsh(draft, &["build", ".", "-o", ".nsh/out"]);
    let outcome = match outcome.passed {
        true => match check_bundle(draft) {
            Ok(()) => outcome,
            Err(reason) => Outcome {
                passed: false,
                output: format!("{}\n{reason}", outcome.output),
            },
        },
        false => outcome,
    };
    keep(draft, Log::Build, &outcome);
    outcome
}

/// Runs `draft`'s tests headless and keeps the output as its test log.
pub(crate) fn test(draft: &Draft) -> Outcome {
    let outcome = run_nsh(draft, &["test", "."]);
    keep(draft, Log::Test, &outcome);
    outcome
}

/// Runs nsh in the draft's folder, in plain text, for at most
/// [`RUN_LIMIT`], once the draft guard passes. The environment holds only
/// `PATH` (nsh's folder and the system's), `HOME` and `TMPDIR` inside the
/// draft's `.nsh/` folder, and the switches for plain output.
fn run_nsh(draft: &Draft, args: &[&str]) -> Outcome {
    match prepare(draft).and_then(|prepared| launch(prepared, args)) {
        Ok(child) => wait(child),
        Err(reason) => failed(reason),
    }
}

/// Starts nsh, checking the draft's folder again just before, so nothing
/// added since the guard ran slips in.
fn launch(prepared: Prepared, args: &[&str]) -> Result<std::process::Child, String> {
    let mut command = command_for(&prepared, args)?;
    crate::guard::check_folder(&prepared.dir, &prepared.dir)?;
    command
        .spawn()
        .map_err(|error| format!("nsh could not start: {error}"))
}

/// What nsh runs with: its binary, the draft's canonical folder and its
/// private home and temporary folders.
struct Prepared {
    nsh: PathBuf,
    dir: PathBuf,
    home: PathBuf,
    temp: PathBuf,
}

fn prepare(draft: &Draft) -> Result<Prepared, String> {
    crate::guard::before_run(&draft.dir, &draft.identity.app_id)?;
    let nsh = find_nsh()?;
    let dir = fs::canonicalize(&draft.dir).map_err(|error| error.to_string())?;
    let output = owned_output(draft)?;
    let home = output.join("home");
    let temp = output.join("tmp");
    for folder in [&home, &temp] {
        crate::drafts::owner_folder(folder)?;
    }
    Ok(Prepared {
        nsh,
        dir,
        home,
        temp,
    })
}

/// The draft's `.nsh/` folder, created owner-only, never a symlink.
fn owned_output(draft: &Draft) -> Result<PathBuf, String> {
    let output = draft.output_dir();
    crate::drafts::owner_folder(&output)?;
    Ok(output)
}

fn command_for(prepared: &Prepared, args: &[&str]) -> Result<Command, String> {
    let mut command = sandboxed(prepared, Path::new(SANDBOX_EXEC))?;
    let path = std::env::join_paths([
        prepared.nsh.parent().unwrap_or(Path::new("/")),
        Path::new("/usr/bin"),
        Path::new("/bin"),
    ])
    .unwrap_or_default();
    command
        .args(args)
        .current_dir(&prepared.dir)
        .env_clear()
        .env("PATH", path)
        .env("HOME", &prepared.home)
        .env("TMPDIR", &prepared.temp)
        .env("NO_COLOR", "1")
        .env("CLICOLOR", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    Ok(command)
}

/// Refuses a bundle built from files outside the draft, such as a relative
/// import that leaves its folder.
fn check_bundle(draft: &Draft) -> Result<(), String> {
    let map = read_output(draft, &["out", "bundle.js.map"], BUNDLE_MAX).unwrap_or_default();
    let outside = outside_sources(&map);
    if outside.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "The build used files outside the draft, so it will not run: {}",
            outside.join(", ")
        ))
    }
}

/// The sources in a source map that are not inside the draft. nsh's own
/// modules are named without a path and are left out.
pub(crate) fn outside_sources(source_map: &str) -> Vec<String> {
    let map: Value = serde_json::from_str(source_map).unwrap_or(Value::Null);
    map["sources"]
        .as_array()
        .map(|sources| {
            sources
                .iter()
                .filter_map(Value::as_str)
                .filter(|source| {
                    source.starts_with('/') || source.split('/').any(|part| part == "..")
                })
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

/// The file `parts` under the draft's `.nsh/` folder, if every component
/// on the way is a plain folder and it is a plain file.
fn output_file(dir: &Path, parts: &[&str]) -> Option<(PathBuf, fs::Metadata)> {
    let mut at = dir.join(".nsh");
    let mut meta = fs::symlink_metadata(&at).ok()?;
    for part in parts {
        if meta.file_type().is_symlink() || !meta.is_dir() {
            return None;
        }
        at.push(part);
        meta = fs::symlink_metadata(&at).ok()?;
    }
    meta.is_file().then_some((at, meta))
}

/// The text of the output file `parts`, at most `max` bytes of it.
fn read_output(draft: &Draft, parts: &[&str], max: u64) -> Option<String> {
    let (file, _) = output_file(&draft.dir, parts)?;
    let mut bytes = Vec::new();
    fs::File::open(file)
        .ok()?
        .take(max)
        .read_to_end(&mut bytes)
        .ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// The draft's last built bundle, if a build passed since its last change.
pub(crate) fn built(draft: &Draft) -> Result<Built, String> {
    let (_, meta) = output_file(&draft.dir, &["out", "bundle.js"])
        .ok_or_else(|| "The draft has not been built. Use Run to build it.".to_owned())?;
    if meta.len() > BUNDLE_MAX {
        return Err("The draft's bundle is too large to run.".into());
    }
    check_bundle(draft)?;
    let source = read_output(draft, &["out", "bundle.js"], BUNDLE_MAX)
        .ok_or("The draft's bundle cannot be read.")?;
    Ok(Built {
        sha256: hex::encode(sha2::Sha256::digest(source.as_bytes())),
        source,
        source_map: read_output(draft, &["out", "bundle.js.map"], BUNDLE_MAX),
    })
}

/// When the draft was last built, by anyone: its bundle or its build log,
/// whichever was written last. A change reloads the draft.
pub(crate) fn stamp(dir: &Path) -> Option<std::time::SystemTime> {
    let modified =
        |parts: &[&str]| output_file(dir, parts).and_then(|(_, meta)| meta.modified().ok());
    let bundle = modified(&["out", "bundle.js"]);
    let log = modified(&[Log::Build.file()]);
    bundle.max(log)
}

/// The output of the draft's last build, if it failed.
pub(crate) fn failed_build(draft: &Draft) -> Option<String> {
    let log = read_log(draft, Log::Build);
    log.strip_prefix("Build failed")
        .map(|output| output.trim_start().to_owned())
}

/// Keeps `outcome` as the draft's `log`.
fn keep(draft: &Draft, log: Log, outcome: &Outcome) {
    let verdict = if outcome.passed { "passed" } else { "failed" };
    let text = format!("{} {verdict}\n\n{}", log.title(), outcome.output);
    let _ = write_log(draft, log, &text);
}

fn write_log(draft: &Draft, log: Log, text: &str) -> Result<(), String> {
    let dir = owned_output(draft)?;
    let tail = tail(text, LOG_MAX);
    crate::store::replace(&dir.join(log.file()), tail.as_bytes())
}

/// The draft's `log`, or an empty string.
pub(crate) fn read_log(draft: &Draft, log: Log) -> String {
    read_output(draft, &[log.file()], LOG_MAX as u64).unwrap_or_default()
}

/// Adds a line to the draft's runtime log, keeping its newest part.
pub(crate) fn append_runtime(draft: &Draft, line: &str) {
    let mut text = read_log(draft, Log::Runtime);
    text.push_str(line.trim_end());
    text.push('\n');
    let _ = write_log(draft, Log::Runtime, &text);
}

/// Starts a fresh runtime log for a new run.
pub(crate) fn clear_runtime(draft: &Draft) {
    let _ = write_log(draft, Log::Runtime, "");
}

/// The last `max` bytes of `text`, cut at a character boundary.
fn tail(text: &str, max: usize) -> &str {
    if text.len() <= max {
        return text;
    }
    let mut start = text.len() - max;
    while !text.is_char_boundary(start) {
        start += 1;
    }
    &text[start..]
}

/// Points `NSH` at a stand-in for nsh, once per test process: `build`
/// copies App.tsx to the bundle and fails on `BROKEN`, maps a source
/// outside the draft on `ESCAPE`; `test` fails on `FAILTEST`.
#[cfg(test)]
pub(crate) fn fake_nsh() {
    static FAKE: std::sync::Once = std::sync::Once::new();
    FAKE.call_once(|| {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = tempfile::tempdir().unwrap().keep();
        let script = dir.join("nsh");
        fs::write(
            &script,
            r#"#!/bin/sh
case "$1" in
build)
  if grep -q BROKEN App.tsx; then printf '\033[31mApp.tsx:1:1 error: BROKEN\033[0m\n' >&2; exit 1; fi
  mkdir -p "$4"; cp App.tsx "$4/bundle.js"
  if grep -q ESCAPE App.tsx; then src='../../secret.ts'; else src='App.tsx'; fi
  printf '{"sources":["%s"]}' "$src" > "$4/bundle.js.map"
  echo "built App.tsx";;
test)
  if grep -q FAILTEST App.tsx; then echo "1 tests: 0 passed, 1 failed"; exit 1; fi
  # RUN <command>: what a test that runs it in nsh's place would see.
  if grep -q '^RUN ' App.tsx; then sh -c "$(sed -n 's/^RUN //p' App.tsx)" 2>&1; fi
  echo "1 tests: 1 passed, 0 failed";;
esac
"#,
        )
        .unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
        // SAFETY: set once, before any test reads it, by this Once.
        unsafe { std::env::set_var("NSH", &script) };
    });
}

#[cfg(test)]
mod tests {
    use super::{Log, build, built, fake_nsh, outside_sources, plain, read_log, stamp, test};
    use crate::drafts::{Drafts, Name, Origin, RelPath, Template};
    use crate::store::Paths;

    fn draft(app: &str) -> (tempfile::TempDir, crate::drafts::Draft) {
        fake_nsh();
        let folder = tempfile::tempdir().unwrap();
        let paths = Paths::beside(&folder.path().join("config.json"));
        let draft = Drafts::of(&paths)
            .create(
                &Name::parse("panel").unwrap(),
                Origin::Template(Template::Minimal),
            )
            .unwrap();
        draft
            .write(&RelPath::parse("App.tsx").unwrap(), app)
            .unwrap();
        (folder, draft)
    }

    #[test]
    fn a_build_error_is_kept_as_plain_text_and_nothing_runs() {
        let (_folder, draft) = draft("BROKEN");
        let outcome = build(&draft);
        assert!(!outcome.passed);
        assert!(outcome.output.contains("App.tsx:1:1 error: BROKEN"));
        assert!(!outcome.output.contains('\u{1b}'));
        assert!(read_log(&draft, Log::Build).starts_with("Build failed"));
        assert!(built(&draft).is_err());
    }

    #[test]
    fn a_failed_build_is_remembered_until_one_passes() {
        let (_folder, draft) = draft("BROKEN");
        build(&draft);
        assert!(
            super::failed_build(&draft)
                .unwrap()
                .contains("error: BROKEN")
        );
        draft
            .write(&RelPath::parse("App.tsx").unwrap(), "fixed")
            .unwrap();
        build(&draft);
        assert!(super::failed_build(&draft).is_none());
    }

    #[test]
    fn a_failing_test_says_so() {
        let (_folder, draft) = draft("FAILTEST");
        let outcome = test(&draft);
        assert!(!outcome.passed);
        assert!(read_log(&draft, Log::Test).contains("1 failed"));
    }

    #[test]
    fn a_rebuild_after_a_change_gives_a_newer_bundle() {
        let (_folder, draft) = draft("first");
        assert!(build(&draft).passed);
        let first = stamp(&draft.dir).unwrap();
        assert_eq!(built(&draft).unwrap().source, "first");
        std::thread::sleep(std::time::Duration::from_millis(20));
        draft
            .write(&RelPath::parse("App.tsx").unwrap(), "second")
            .unwrap();
        assert!(build(&draft).passed);
        assert!(stamp(&draft.dir).unwrap() > first);
        assert_eq!(built(&draft).unwrap().source, "second");
    }

    #[test]
    fn a_bundle_built_from_files_outside_the_draft_does_not_run() {
        let (_folder, draft) = draft("ESCAPE");
        let outcome = build(&draft);
        assert!(!outcome.passed);
        assert!(outcome.output.contains("outside the draft"));
        assert!(built(&draft).is_err());
        assert_eq!(
            outside_sources(r#"{"sources":["App.tsx","nsh","src/a.ts"]}"#),
            Vec::<String>::new()
        );
        assert_eq!(
            outside_sources(r#"{"sources":["/etc/x","a/../../b"]}"#).len(),
            2
        );
    }

    #[test]
    fn native_or_package_files_on_disk_stop_nsh_before_it_runs() {
        for planted in [
            "build.rs",
            "Cargo.toml",
            "mise.toml",
            ".tool-versions",
            "src/lib.RS",
        ] {
            let (_folder, draft) = draft("fine");
            let file = draft.dir.join(planted);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(&file, "x").unwrap();
            let outcome = test(&draft);
            assert!(!outcome.passed, "{planted}");
            assert!(!outcome.output.contains("1 passed"), "{planted}");
        }
        let (_folder, draft) = draft("fine");
        std::fs::write(
            draft.dir.join("nsh.json"),
            r#"{"id":"draft.panel","rust":["native"]}"#,
        )
        .unwrap();
        assert!(test(&draft).output.contains("rust"));
    }

    #[test]
    fn a_test_cannot_import_a_file_outside_the_draft() {
        let outside = tempfile::tempdir().unwrap();
        let secret = outside.path().join("s.json");
        std::fs::write(&secret, r#"{"secret":"outside-secret"}"#).unwrap();
        let (_folder, draft) = draft(&format!(
            "import s from \"{}\";\nconsole.log(s);\n",
            secret.display()
        ));
        let outcome = test(&draft);
        assert!(!outcome.passed);
        assert!(outcome.output.contains("imports"), "{}", outcome.output);
        assert!(!outcome.output.contains("outside-secret"));
        assert!(!read_log(&draft, Log::Test).contains("outside-secret"));
    }

    /// Whatever slips past the import check, nsh itself cannot read outside
    /// the draft on macOS.
    #[cfg(target_os = "macos")]
    #[test]
    fn nsh_runs_in_a_sandbox_that_reads_only_the_draft() {
        let outside = tempfile::tempdir().unwrap();
        let secret = outside.path().join("s.json");
        std::fs::write(&secret, "outside-secret").unwrap();
        let (_folder, draft) = draft(&format!("RUN cat {}\n", secret.display()));
        let outcome = test(&draft);
        assert!(
            !outcome.output.contains("outside-secret"),
            "{}",
            outcome.output
        );
        assert!(
            outcome.output.contains("Operation not permitted"),
            "{}",
            outcome.output
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_sandbox_refuses_launchctl_open_osascript_and_apple_events() {
        let (_folder, draft) = draft(
            "RUN /usr/bin/osascript -e 'tell application \"Finder\" to get name'; /usr/bin/open -h; /bin/launchctl list; echo done\n",
        );
        let output = test(&draft).output;
        assert_eq!(
            output.matches("Operation not permitted").count(),
            3,
            "{output}"
        );
        assert!(output.contains("done"), "{output}");
    }

    #[test]
    fn without_a_sandbox_runner_nothing_runs() {
        let (_folder, draft) = draft("fine");
        let prepared = super::prepare(&draft).unwrap();
        let refused =
            super::sandboxed(&prepared, std::path::Path::new("/nonexistent/sandbox-exec"))
                .err()
                .unwrap();
        assert!(refused.contains("sandbox"), "{refused}");
    }

    #[test]
    fn the_folder_is_checked_again_just_before_nsh_starts() {
        let (_folder, draft) = draft("fine");
        let prepared = super::prepare(&draft).unwrap();
        std::fs::write(draft.dir.join("Cargo.toml"), "[package]").unwrap();
        let refused = super::launch(prepared, &["test", "."]).err().unwrap();
        assert!(refused.contains("Cargo.toml"), "{refused}");
    }

    #[test]
    fn only_an_nsh_install_opens_the_folder_above_bin() {
        let root = tempfile::tempdir().unwrap();
        let bin = root.path().join("bin");
        std::fs::create_dir(&bin).unwrap();
        let nsh = bin.join("nsh");
        assert_eq!(super::install_dir(&nsh), bin);
        std::fs::create_dir(root.path().join("runtime")).unwrap();
        assert_eq!(super::install_dir(&nsh), root.path());
        let loose = root.path().join("tools/nsh");
        assert_eq!(super::install_dir(&loose), root.path().join("tools"));
    }

    #[test]
    fn a_symlinked_log_is_not_read() {
        let outside = tempfile::tempdir().unwrap();
        let secret = outside.path().join("secret.log");
        std::fs::write(&secret, "Build failed\n\noutside-secret").unwrap();
        let (_folder, linked_log) = draft("fine");
        std::fs::create_dir_all(linked_log.output_dir()).unwrap();
        std::os::unix::fs::symlink(&secret, linked_log.output_dir().join("build.log")).unwrap();
        assert_eq!(read_log(&linked_log, Log::Build), "");
        assert!(super::failed_build(&linked_log).is_none());
        let (_other, linked_folder) = draft("fine");
        std::os::unix::fs::symlink(outside.path(), linked_folder.output_dir()).unwrap();
        assert_eq!(read_log(&linked_folder, Log::Build), "");
        assert!(built(&linked_folder).is_err());
    }

    #[test]
    fn colour_codes_are_stripped() {
        assert_eq!(plain("\u{1b}[38;5;246m╭\u{1b}[0m x"), "╭ x");
    }
}
