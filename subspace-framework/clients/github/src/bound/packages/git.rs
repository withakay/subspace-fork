//! Disposable Git metadata and checkout. Credentials exist only in child env.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use subspace_core::{
    credentials::Credential,
    http::Error,
    path::{ToolError, find_tool},
};

use super::super::BoundRead;
use crate::validate;

mod environment;
mod paths;
mod process;
#[cfg(test)]
mod tests;
mod tree;

const CHECKOUT_TIMEOUT: Duration = Duration::from_secs(180);

struct Checkout<'a> {
    credential: &'a Credential,
    destination: &'a Path,
    commit: &'a str,
    folder: &'a str,
    remote: String,
    #[cfg(test)]
    local_test: bool,
}

impl BoundRead {
    /// Fetch one pinned folder into a fresh, disposable repository worktree.
    ///
    /// `true` leaves the selected files at `destination.join(folder)`. Copy only
    /// that subtree, never `.git`, and remove the entire scratch directory.
    /// `false` means Git is absent; the destination has not been created.
    // qual:api - the web Space installs a folder from a large repository with it.
    pub fn checkout_repository_folder(
        &self,
        repository: &str,
        commit: &str,
        folder: &str,
        destination: &Path,
    ) -> Result<bool, Error> {
        self.package_repository(repository)?;
        validate::check_sha(commit)?;
        paths::folder(folder)?;
        let request = Checkout {
            credential: &self.credential,
            destination,
            commit,
            folder,
            remote: remote(repository)?,
            #[cfg(test)]
            local_test: false,
        };
        checkout_with_tool(request, resolved_tool()?)
    }
}

fn remote(repository: &str) -> Result<String, Error> {
    validate::check_repo(repository)?;
    Ok(format!("https://github.com/{repository}.git"))
}

fn resolved_tool() -> Result<Option<PathBuf>, Error> {
    match find_tool("git") {
        Ok(path) => Ok(Some(path)),
        Err(ToolError::NotFound(_)) => Ok(None),
        Err(_) => Err(failed()),
    }
}

fn checkout_with_tool(request: Checkout<'_>, tool: Option<PathBuf>) -> Result<bool, Error> {
    validate::check_sha(request.commit)?;
    paths::folder(request.folder)?;
    let Some(tool) = tool else { return Ok(false) };
    let deadline = Instant::now() + CHECKOUT_TIMEOUT;
    // create_dir, not create_dir_all: never reuse another operation's metadata.
    std::fs::create_dir(request.destination).map_err(|_| failed())?;
    let git = process::Git::new(&tool, &request, deadline);
    initialize(&git, &request)?;
    tree::validate(&git, &request)?;
    sparse_checkout(&git, &request)?;
    Ok(true)
}

fn initialize(git: &process::Git<'_>, request: &Checkout<'_>) -> Result<(), Error> {
    git.run(&["init", "--template=", "."])?;
    git.run(&["remote", "add", "origin", &request.remote])?;
    git.run(&[
        "fetch",
        "--depth=1",
        "--filter=blob:none",
        "--no-tags",
        "--no-recurse-submodules",
        "origin",
        request.commit,
    ])?;
    Ok(())
}

fn sparse_checkout(git: &process::Git<'_>, request: &Checkout<'_>) -> Result<(), Error> {
    let info = request.destination.join(".git/info");
    std::fs::create_dir_all(&info).map_err(|_| failed())?;
    // Repository attributes cannot install filters or change package bytes.
    std::fs::write(
        info.join("attributes"),
        "* -filter -ident -text -eol -working-tree-encoding\n",
    )
    .map_err(|_| failed())?;
    std::fs::write(info.join("sparse-checkout"), paths::pattern(request.folder))
        .map_err(|_| failed())?;
    git.run(&["config", "core.sparseCheckout", "true"])?;
    git.run(&["config", "core.sparseCheckoutCone", "false"])?;
    git.run(&[
        "checkout",
        "--detach",
        "--no-recurse-submodules",
        request.commit,
        "--",
    ])?;
    let head = git.run(&["rev-parse", "--verify", "HEAD"])?;
    if !head
        .trim_ascii()
        .eq_ignore_ascii_case(request.commit.as_bytes())
    {
        return Err(failed());
    }
    Ok(())
}

fn failed() -> Error {
    Error::Network("Could not acquire the selected Git folder. Check the selected account, repository access, network and proxy settings. Git must support filtered partial fetches; install a current Git version or select a release ZIP. No archive fallback was attempted. github.packageDownloadLimitMiB applies to archives, not Git transfers.".into())
}
