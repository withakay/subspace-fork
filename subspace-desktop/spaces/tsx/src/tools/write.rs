//! `tsx_write`: create a draft, write or delete its files, run its tests and
//! build it. A build that passes reloads the draft where the app runs it.
//! Every operation stays inside the drafts folder; none touches a signed
//! package, a grant, a trusted root or a setting.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use subspace_framework::agent_tools::schema::{action, batch, text};
use subspace_framework::agent_tools::{Access, ApprovalPolicy, ToolSpec, WriteService};

use super::TsxTools;
use super::read::verified_package;
use crate::drafts::{FILE_MAX, Name, Origin, RelPath, Template};
use crate::toolchain;

const DESCRIPTION: &str = "Change TSX Spaces drafts. Writing, deleting, testing and building need a person's approval of each batch in the app's own Copilot chat; MCP clients and the subspace tsx commands can only create drafts. Create a draft from a template or a signed package, write or delete its files, run its headless tests, and build it. A build that passes reloads the draft where the app runs it. Read the host API with tsx_read first. Drafts are unsigned and stay in the app's drafts folder. This tool cannot grant capabilities, trust roots, change settings or touch signed packages; the person using the app does that in Settings. Only available while developer mode is on.";

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Operation {
    CreateDraft {
        #[serde(default)]
        name: Option<String>,
        #[serde(default)]
        template: Option<Template>,
        #[serde(default)]
        from_package: Option<String>,
    },
    WriteFile {
        draft: String,
        path: String,
        content: String,
    },
    DeleteFile {
        draft: String,
        path: String,
    },
    Test {
        draft: String,
    },
    Build {
        draft: String,
    },
}

impl WriteService for TsxTools {
    type Operation = Operation;
    type Prepared = ();

    /// Writing, testing and building run nsh on what an agent wrote, so a
    /// person approves each batch in the app. Creating a draft from a
    /// template or a signed package does not.
    fn requires_app_approval(&self, operations: &[Operation]) -> bool {
        operations
            .iter()
            .any(|operation| !matches!(operation, Operation::CreateDraft { .. }))
    }

    fn validate(&self, operations: &[Operation]) -> Result<(), String> {
        operations.iter().try_for_each(validate)
    }

    fn preflight(&self, _operations: &[Operation]) -> Result<(), String> {
        self.session().map(|_| ())
    }

    fn describe(&self, operations: &[Operation], _prepared: &()) -> String {
        let lines: Vec<String> = operations.iter().map(line).collect();
        format!(
            "\n\nIn the app's drafts folder, unsigned:\n{}",
            lines.join("\n")
        )
    }

    fn write(&self, _index: usize, operation: &Operation, _prepared: &()) -> Result<Value, String> {
        match operation {
            Operation::CreateDraft {
                name,
                template,
                from_package,
            } => self.create(name.as_deref(), *template, from_package.as_deref()),
            Operation::WriteFile {
                draft,
                path,
                content,
            } => {
                self.draft(draft)?
                    .1
                    .write(&RelPath::parse(path)?, content)?;
                Ok(json!({ "draft": draft, "written": path, "bytes": content.len() }))
            }
            Operation::DeleteFile { draft, path } => {
                self.draft(draft)?.1.delete_file(&RelPath::parse(path)?)?;
                Ok(json!({ "draft": draft, "deleted": path }))
            }
            Operation::Test { draft } => {
                Ok(outcome(draft, &toolchain::test(&self.draft(draft)?.1)))
            }
            Operation::Build { draft } => {
                Ok(outcome(draft, &toolchain::build(&self.draft(draft)?.1)))
            }
        }
    }
}

impl TsxTools {
    fn create(
        &self,
        name: Option<&str>,
        template: Option<Template>,
        from_package: Option<&str>,
    ) -> Result<Value, String> {
        let session = self.session()?;
        let origin = match from_package {
            Some(app_id) => {
                let verified = verified_package(&session, app_id)?;
                Origin::Package {
                    name: verified.name.clone(),
                    source_map: verified
                        .bundle
                        .source_map
                        .as_deref()
                        .ok_or("The package carries no source to fork.")?
                        .to_owned(),
                    host: crate::grant::Identity::all_host_names()
                        .into_iter()
                        .filter(|name| {
                            verified
                                .identity
                                .declared
                                .iter()
                                .any(|tier| tier.host_name() == name)
                        })
                        .collect(),
                }
            }
            None => Origin::Template(template.unwrap_or(Template::Minimal)),
        };
        let name = match name {
            Some(name) => Name::parse(name)?,
            None => session.drafts.free_name(from_package.unwrap_or("panel"))?,
        };
        let draft = session.drafts.create(&name, origin)?;
        Ok(json!({
            "draft": draft.name.as_str(),
            "app_id": draft.identity.app_id,
            "files": draft.files()?.iter().map(|entry| entry.path.to_string()).collect::<Vec<_>>(),
        }))
    }
}

fn outcome(draft: &str, outcome: &toolchain::Outcome) -> Value {
    json!({ "draft": draft, "passed": outcome.passed, "output": outcome.output })
}

fn validate(operation: &Operation) -> Result<(), String> {
    match operation {
        Operation::CreateDraft {
            name,
            template,
            from_package,
        } => {
            if template.is_some() && from_package.is_some() {
                return Err("Give a template or from_package, not both.".into());
            }
            name.as_deref().map(Name::parse).transpose().map(|_| ())
        }
        Operation::WriteFile {
            draft,
            path,
            content,
        } => {
            Name::parse(draft)?;
            RelPath::parse(path)?;
            if content.len() > FILE_MAX {
                return Err(format!(
                    "{path} would be larger than {} KiB.",
                    FILE_MAX / 1024
                ));
            }
            Ok(())
        }
        Operation::DeleteFile { draft, path } => {
            Name::parse(draft)?;
            RelPath::parse(path).map(|_| ())
        }
        Operation::Test { draft } | Operation::Build { draft } => Name::parse(draft).map(|_| ()),
    }
}

fn line(operation: &Operation) -> String {
    match operation {
        Operation::CreateDraft {
            name,
            template,
            from_package,
        } => format!(
            "Create the draft {} from {}",
            name.as_deref().unwrap_or("(a free name)"),
            from_package.as_deref().map_or_else(
                || format!("the {:?} template", template.unwrap_or(Template::Minimal)),
                |app_id| format!("the signed package {app_id}"),
            )
        ),
        Operation::WriteFile {
            draft,
            path,
            content,
        } => format!("Write {path} in {draft} ({} bytes)", content.len()),
        Operation::DeleteFile { draft, path } => format!("Delete {path} from {draft}"),
        Operation::Test { draft } => format!("Run the tests of {draft}"),
        Operation::Build { draft } => format!("Build {draft}, and reload it where it runs"),
    }
}

pub(super) fn spec() -> ToolSpec {
    let draft = || ("draft", text(), true);
    ToolSpec {
        name: "tsx_write",
        title: "Change TSX Spaces drafts",
        description: DESCRIPTION,
        access: Access::Write,
        arguments: batch(&[
            action(
                "create_draft",
                "Create a draft from a template (minimal, system_monitor or shader) or from an installed signed package's source.",
                vec![
                    (
                        "name",
                        json!({"type":"string","pattern":"^[a-z][a-z0-9-]{0,39}$"}),
                        false,
                    ),
                    (
                        "template",
                        json!({"type":"string","enum":["minimal","system_monitor","shader"]}),
                        false,
                    ),
                    ("from_package", text(), false),
                ],
            ),
            action(
                "write_file",
                "Write one file of a draft, such as App.tsx or src/panel.tsx.",
                vec![
                    draft(),
                    ("path", text(), true),
                    (
                        "content",
                        json!({"type":"string","maxLength":FILE_MAX}),
                        true,
                    ),
                ],
            ),
            action(
                "delete_file",
                "Delete one file of a draft.",
                vec![draft(), ("path", text(), true)],
            ),
            action(
                "test",
                "Run the draft's headless tests with nsh test.",
                vec![draft()],
            ),
            action(
                "build",
                "Build the draft with nsh build; if it passes, the app reloads it where it runs.",
                vec![draft()],
            ),
        ]),
        approval: ApprovalPolicy::PerCall,
    }
}
