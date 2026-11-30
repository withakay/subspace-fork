//! Where a log read comes from: the work credential it is pinned to, the
//! cache file, then the Copilot API.

use subspace_framework::client_github::Client as GithubClient;
use subspace_framework::client_github::PinnedWork;
use subspace_framework::client_github::copilot_agent_sessions::{self, SessionLog};
use subspace_framework::core::http::{Error, status};

use super::shows;
use crate::load::{ACCOUNT_CHANGED, WorkIdentity};
use crate::logs;

/// A log, whether it came from the API and is worth caching, and the work
/// account it was read as.
pub(crate) type BoundLog = (SessionLog, bool, WorkIdentity);

/// What a log read needs of the work credential it is pinned to.
pub(super) trait LogSource {
    /// The account GitHub verified the credential belongs to.
    fn identity(&self) -> WorkIdentity;
    /// The session's log, read with that credential.
    fn session_log(&self, session_id: &str) -> Result<SessionLog, Error>;
}

impl LogSource for PinnedWork<'_> {
    fn identity(&self) -> WorkIdentity {
        WorkIdentity::of(self)
    }

    fn session_log(&self, session_id: &str) -> Result<SessionLog, Error> {
        self.copilot_agent_session_log(session_id, copilot_agent_sessions::MAX_LOG_BYTES)
    }
}

/// One log read pinned to one work credential ([`GithubClient::pin_work`]):
/// the account is looked up once, or not at all when this credential was
/// verified earlier this run, and the cache lookup, the API read and the
/// account the answer is cached and indexed under are all that
/// credential's.
pub(super) fn fetch_bound(
    client: &GithubClient,
    expected: Option<&WorkIdentity>,
    session_id: &str,
    cache_key: Option<&str>,
) -> Result<BoundLog, Error> {
    let work = client.pin_work()?;
    read_pinned(&work, expected, session_id, cache_key, logs::cached)
}

/// One log read as `work`'s account: refused when that is not the account
/// the Space shows (`expected`), else the cache file when `cache_key` is
/// given and holds this session as read by that account, with no request,
/// else the Copilot API. The flag says the answer came from the API and is
/// worth caching.
pub(super) fn read_pinned(
    work: &impl LogSource,
    expected: Option<&WorkIdentity>,
    session_id: &str,
    cache_key: Option<&str>,
    cached: impl FnOnce(&str) -> Option<SessionLog>,
) -> Result<BoundLog, Error> {
    let identity = work.identity();
    if !shows(expected, &identity) {
        return Err(Error::Status {
            status: status::BAD_GATEWAY,
            message: ACCOUNT_CHANGED.into(),
        });
    }
    let hit = cache_key.and_then(|key| cached(&logs::account_key(&identity.account_id, key)));
    if let Some(log) = hit {
        return Ok((log, false, identity));
    }
    let log = work.session_log(session_id)?;
    Ok((log, cache_key.is_some(), identity))
}
