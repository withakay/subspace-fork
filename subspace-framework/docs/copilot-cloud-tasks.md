# Copilot cloud tasks

The GitHub client starts cloud tasks. Core stores private references from a
local subject to those tasks. The app owns its subject kinds, prompts,
permissions and evidence. Client calls block, so run them off the UI thread.

## App-owned subject kinds

Before loading task references or starting Spaces, call
`core::copilot_agent_tasks::register_subject_kind("example-finding")`.
Registration lasts for the process and applies to every `TaskStore` handle.
It is idempotent. Names are 1-64 ASCII characters, start with a lower-case
letter, and contain only lower-case letters, digits and hyphens. The built-in
`chat` and `other` kinds need no registration. Unregistered kinds are rejected.

`client_github::copilot_agents::{Subject, StartTask, Task}` have a defaulted
kind parameter. Existing callers keep `SubjectKind::{Chat, Other}`. An app
can use `Subject<String>` or a serialisable kind enum that implements
`AsRef<str>`. The enum's serialised string must equal its `AsRef<str>` value.
The Framework defines no service-specific kinds.

```rust
use subspace_framework::client_github::copilot_agents::Subject;
use subspace_framework::core::copilot_agent_tasks::register_subject_kind;

fn subject() -> std::io::Result<Subject<String>> {
    register_subject_kind("example-finding")?;
    Ok(Subject {
        kind: "example-finding".to_owned(),
        id: "issue-7".to_owned(),
    })
}
```

Use `Client::start_copilot_agent_task_for_subject(&input, &scope, &submission)`
with `StartTask<String>` to retain this kind on the returned `Task<String>`.
The client validates the registered kind, subject ID, repository scope and
prompt before dispatch. GitHub receives no subject; it is local metadata.
`Task::with_subject` can attach an app subject to a task fetched through
`get_copilot_agent_task_detail`. Check the returned repository against the
app's allowed repositories before using that task as evidence.

## Stored references and dispatch state

`TaskStore::from_system()` uses `copilot-agent-tasks.json` beside the app's
state file. `TaskStore::new(path)` selects an explicit file. Keys retain the
`kind:id` format, for example `example-finding:issue-7`. The ID is 1-200 safe
ASCII characters. `TaskRef` stores only the repository, task ID, creation time
and monitoring flag, never prompts or credentials.

Version 1 records load with monitoring on. Writes use version 2. Existing
kind strings need no migration when the app registers them. Reads and writes
reject unregistered subjects; `all()` omits them. Writes preserve their saved
records so another handle cannot delete references before registration.

One `Submission` and its clones share the dispatch gate and deadline.
`was_dispatched()` is false before admission and after an unsent expiry. It
remains true after a dispatched attempt expires with `SubmissionTimeout::Unknown`.
It does not prove creation succeeded. Do not blindly retry an unknown outcome.
If GitHub confirms creation but saving the local reference fails, retain the
task and warn the user rather than resubmit it.

## Queued prompts for one task

`core::copilot_task_queue::TaskQueue` holds prompts that a Space queued
instead of starting a task, so that several of them can go to one task.
`TaskQueue::from_system()` uses `copilot-task-queue.json` beside the state
file; the file and its directory are owner-only. The file holds the prompt,
the repository, a source label, a title, the queue time and an optional
subject key (`kind:id`), never credentials. `add` replaces an item with the
same subject in the same repository. The queue holds at most `MAX_QUEUED`
items, and each prompt at most `MAX_PROMPT_UTF16` UTF-16 code units. Reads and
writes block; run them off the UI thread.

`combine(items, limit)` makes one prompt from items in one repository: a
shared goal and done condition, the list of items, then one section per item
with its headings one level deeper. A section of at least 200 UTF-16 code units
that an earlier item holds word for word is replaced by a pointer to that
item. `CombineError` names an empty selection, a selection across
repositories, or a prompt over `limit`; its `Display` text is for the user.

The Copilot Agents Space lists the queue and sends a selection as one task
after the user confirms the combined prompt. On success it removes the sent
items and records the task under each item's subject, so the queuing Space
can show the task for its item.

## GitHub reads for app-owned evidence

`Client::rest_pages(login, path, max_pages)` returns `RestPage` with raw JSON
`items` and `truncated`. It accepts 1-10 pages, REST arrays and search responses
with an `items` array. The path starts with `/` and may include an encoded
query. It is relative to the configured API base, including an enterprise API
prefix. Pagination stays on that origin and under that prefix. Each response
uses the client's body limit, request timeout and credential retry policy.

This method returns raw data. Do not pass it directly to prompts or logs.
The app must choose allowed endpoints, project only needed fields and handle
unavailable evidence and truncation. For secret-scanning reads, request
`hide_secret=true` and discard any secret fields before further processing.
Search matching, issue body tags, child lookups, bot filtering, caches and
prompt assembly belong to the app.

`Client::open_pull_requests(login, repos)` returns minimal `OpenPr` records,
grouped in `OpenPullRequests::by_repo` with lower-case repository keys.
`repo(name)` compares without regard to case. Non-empty repository lists are
validated and split within GitHub's search-query limit. Each search reads up
to 1,000 rows. An empty list reads the account's existing PR sections. Duplicate
PR numbers in one repository occur only once. Check `truncated` before treating
the result as a complete list.
