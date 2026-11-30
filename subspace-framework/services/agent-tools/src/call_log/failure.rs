//! Only fixed vocabulary and tightly bounded numeric codes survive error text.

use subspace_core::log::redact;

const SUPPRESSED: &str = "Diagnostic suppressed because it may contain private data.";
const MAX_CODES: usize = 4;
const MIN_CODE_BYTES: usize = 5;
const MAX_CODE_BYTES: usize = 10;
const HTTP_STATUS_DIGITS: usize = 3;
const HTTP_STATUS_RANGE: std::ops::Range<u16> = 100..600;
const MAX_FAILURE_BYTES: usize = 512;
const FIXED: &[&str] = &[
    "Not approved",
    "Batch requires 1..20 operations.",
    "The proposed operation includes credential-like data and cannot be approved.",
    "The call was cancelled before this operation started.",
];
const FIELDS: &[&str] = &[
    "System.AreaPath",
    "System.IterationPath",
    "System.Title",
    "System.Description",
    "System.WorkItemType",
    "System.State",
    "System.TeamProject",
    "System.AssignedTo",
    "Microsoft.VSTS.Common.AcceptanceCriteria",
];
const OPERATIONS: &[&str] = &[
    "preflight",
    "validate",
    "create",
    "update",
    "read",
    "delete",
];
const RECOVERY: &[(&str, &str)] = &[
    ("required", "Required field validation failed."),
    (
        "unauthorized",
        "Authentication failed. Check service credentials.",
    ),
    ("forbidden", "Access denied. Check service permissions."),
    ("permission", "Access denied. Check service permissions."),
    (
        "conflict",
        "Revision conflict. Read the current target before retrying.",
    ),
    (
        "timeout",
        "Request timed out. Inspect the target before retrying a write.",
    ),
    (
        "timed out",
        "Request timed out. Inspect the target before retrying a write.",
    ),
    (
        "decode",
        "Response decoding failed. Check service response format.",
    ),
    (
        "deserialize",
        "Response decoding failed. Check service response format.",
    ),
    (
        "html",
        "Unexpected HTML response. Check service authentication and endpoint.",
    ),
    (
        "rate limit",
        "Service rate limit reached. Wait before retrying.",
    ),
];

pub(super) fn safe_failure(error: &str) -> String {
    let redacted = redact(error);
    let safe = normalized_failure(&redacted);
    truncate(safe)
}

fn normalized_failure(error: &str) -> String {
    if FIXED.contains(&error) {
        return error.into();
    }
    if error.starts_with("Repository is not configured:") {
        return "Repository is not configured. Check the tool's configured scope.".into();
    }
    normalized_facts(error)
}

fn normalized_facts(error: &str) -> String {
    let tokens: Vec<_> = error
        .split(|character: char| !character.is_ascii_alphanumeric() && character != '.')
        .filter(|token| !token.is_empty())
        .collect();
    let lower = error.to_ascii_lowercase();
    let mut facts = numeric_facts(&tokens);
    facts.extend(
        FIELDS
            .iter()
            .filter(|field| tokens.contains(field))
            .map(|field| (*field).to_owned()),
    );
    if let Some(operation) = OPERATIONS.iter().find(|operation| {
        tokens
            .iter()
            .any(|token| token.eq_ignore_ascii_case(operation))
    }) {
        facts.push(format!("operation={operation}"));
    }
    if let Some((_, recovery)) = RECOVERY.iter().find(|(marker, _)| lower.contains(marker)) {
        facts.push((*recovery).into());
    }
    if facts.is_empty() {
        return SUPPRESSED.into();
    }
    facts.push("Unrecognized diagnostic text suppressed.".into());
    facts.join("; ")
}

fn numeric_facts(tokens: &[&str]) -> Vec<String> {
    let mut facts: Vec<String> = tokens
        .iter()
        .filter(|token| is_service_code(token))
        .take(MAX_CODES)
        .map(|token| (*token).to_owned())
        .collect();
    if let Some(status) = tokens.windows(2).find_map(http_status) {
        facts.insert(0, format!("HTTP {status}"));
    }
    facts
}

fn is_service_code(token: &str) -> bool {
    (token.starts_with("TF") || token.starts_with("VS"))
        && (MIN_CODE_BYTES..=MAX_CODE_BYTES).contains(&token.len())
        && token[2..].bytes().all(|byte| byte.is_ascii_digit())
}

fn http_status(tokens: &[&str]) -> Option<u16> {
    if !["http", "status"]
        .iter()
        .any(|marker| tokens[0].eq_ignore_ascii_case(marker))
    {
        return None;
    }
    let status: u16 = tokens[1].parse().ok()?;
    (tokens[1].len() == HTTP_STATUS_DIGITS && HTTP_STATUS_RANGE.contains(&status)).then_some(status)
}

fn truncate(mut text: String) -> String {
    let mut end = text.len().min(MAX_FAILURE_BYTES);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text.truncate(end);
    text
}

#[cfg(test)]
mod tests {
    use super::safe_failure;

    #[test]
    fn contextual_ado_facts_survive_without_payloads_or_a_service_prefix() {
        let text = safe_failure(
            "Azure DevOps create preflight POST route HTTP 400 TF401320 required System.AreaPath; opaque-remembered-test-secret; Area value team-private; typeKey RuleValidationException",
        );
        assert!(text.contains("HTTP 400") && text.contains("TF401320"));
        assert!(text.contains("System.AreaPath") && text.contains("Required field"));
        assert!(text.contains("operation=preflight"));
        assert!(!text.contains("team-private") && !text.contains("opaque-remembered-test-secret"));
        assert!(!text.contains("RuleValidationException"));
    }

    #[test]
    fn full_redaction_precedes_bounding_and_rejects_unbounded_code_fragments() {
        let error = format!(
            "Authorization: Bearer TF401320 {} HTTP 400 TF123456789012 opaque-test-secret",
            "界".repeat(10_000)
        );
        let text = safe_failure(&error);
        assert!(text.contains("HTTP 400"));
        assert!(!text.contains("TF401320") && !text.contains("TF123456789012"));
        assert!(!text.contains("opaque-test-secret"));
        assert!(text.len() <= 512);
    }
}
