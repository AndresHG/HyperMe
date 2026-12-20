//! GitHub's issues server as the stand-in plays it for a rig run (spec 1049 AC-8: a GitHub
//! task's offer "closes the issue only on a later ↵ or a click"). The GitHub preset's pull lists
//! the account's open issues with `search_issues`, reads one with `issue_read` before its task
//! changes, and closes one with `issue_write` after a yes; those three answer from a [`Seed`] of
//! invented issues, in the live answers' shapes (`crates/hyperme-core/tests/github_mirrors.rs`).
//! Every other tool of the preset is listed and answers an error result. The issues a run closed
//! are kept for the test to read ([`crate::StandIn::github_closed`]).

use serde::Deserialize;
use serde_json::{Value, json};

/// Where the issues server answers, as GitHub's `/mcp/x/issues`.
pub const PATH: &str = "/github/mcp/x/issues";

/// The tools listed: the GitHub preset's read and ask lists.
pub(crate) const TOOLS: [&str; 10] = [
    "issue_read",
    "list_issues",
    "search_issues",
    "get_label",
    "list_issue_types",
    "list_issue_fields",
    "issue_write",
    "add_issue_comment",
    "sub_issue_write",
    "update_issue_comment",
];

/// The account's issues as the run starts.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Seed {
    pub issues: Vec<Issue>,
}

/// One invented issue, assigned to the account.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Issue {
    /// `owner/repo`.
    pub repo: String,
    pub number: u64,
    pub title: String,
    pub closed: bool,
}

impl Issue {
    fn link(&self) -> String {
        format!("https://github.com/{}/issues/{}", self.repo, self.number)
    }

    /// `owner/repo#number`, as the record of a close names it.
    pub fn name(&self) -> String {
        format!("{}#{}", self.repo, self.number)
    }

    /// The issue as `search_issues` lists it (the live shape: no `id`, keyed by its link).
    fn listed(&self, login: &str) -> Value {
        json!({
            "number": self.number,
            "title": self.title,
            "state": if self.closed { "closed" } else { "open" },
            "body": "Invented body.",
            "html_url": self.link(),
            "repository_url": format!("https://api.github.com/repos/{}", self.repo),
            "created_at": "2026-12-01T08:00:00Z",
            "updated_at": "2026-12-01T08:00:00Z",
            "user": {"login": "someone"},
            "assignee": {"login": login},
            "assignees": [{"login": login}],
            "comments": 0,
            "locked": false,
        })
    }
}

/// The login every seeded issue is assigned to.
pub const LOGIN: &str = "rig-standin";

/// Opens the closed issue `name` (`owner/repo#number`) again, as someone at GitHub would
/// (issue #1138). False when the seed holds no closed issue of that name.
pub(crate) fn reopen(seed: &mut Seed, name: &str) -> bool {
    let Some(issue) = seed
        .issues
        .iter_mut()
        .find(|i| i.closed && i.name() == name)
    else {
        return false;
    };
    issue.closed = false;
    true
}

/// One call of `name` with `args` on `seed`: the answer, or an error result's words. A close
/// pushes the issue's name onto `closed`.
pub(crate) fn call(
    seed: &mut Seed,
    closed: &mut Vec<String>,
    name: &str,
    args: &Value,
) -> Result<Value, String> {
    let find = |seed: &mut Seed| -> Result<usize, String> {
        let repo = format!(
            "{}/{}",
            args["owner"].as_str().unwrap_or_default(),
            args["repo"].as_str().unwrap_or_default()
        );
        let number = args["issue_number"].as_u64();
        seed.issues
            .iter()
            .position(|i| i.repo == repo && Some(i.number) == number)
            .ok_or_else(|| format!("Not Found: {repo}#{}", number.unwrap_or_default()))
    };
    match name {
        "search_issues" => {
            let page = args["page"].as_u64().unwrap_or(1);
            let open: Vec<Value> = seed
                .issues
                .iter()
                .filter(|i| !i.closed)
                .map(|i| i.listed(LOGIN))
                .collect();
            let total = open.len();
            let items = if page == 1 { open } else { Vec::new() };
            Ok(json!({"total_count": total, "incomplete_results": false, "items": items}))
        }
        "issue_read" if args["method"] == "get" => {
            let at = find(seed)?;
            let issue = &seed.issues[at];
            Ok(json!({
                "number": issue.number,
                "title": issue.title,
                "html_url": issue.link(),
                "state": if issue.closed { "closed" } else { "open" },
                "assignees": [LOGIN],
            }))
        }
        "issue_write" if args["method"] == "update" && args["state"] == "closed" => {
            let at = find(seed)?;
            let issue = &mut seed.issues[at];
            issue.closed = true;
            closed.push(issue.name());
            Ok(issue.listed(LOGIN))
        }
        other => Err(format!(
            "{other}: the stand-in plays only listing, reading and closing issues"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seed() -> Seed {
        serde_json::from_value(json!({"issues": [
            {"repo": "octo/demo", "number": 7, "title": "Fix the login page"},
            {"repo": "octo/demo", "number": 8, "title": "Done long ago", "closed": true},
        ]}))
        .unwrap()
    }

    /// Spec 1049 AC-8: the search lists the open issues on its first page only; a close of a
    /// seeded issue closes it, is kept by name, and the issue leaves the search; a close of an
    /// issue the seed does not hold, or any other write, closes nothing.
    #[test]
    fn a_close_is_kept_and_the_issue_leaves_the_list() {
        let mut seed = seed();
        let mut closed = Vec::new();
        let listed = call(&mut seed, &mut closed, "search_issues", &json!({})).unwrap();
        assert_eq!(listed["total_count"], 1);
        assert_eq!(
            listed["items"][0]["html_url"],
            "https://github.com/octo/demo/issues/7"
        );
        let second = call(&mut seed, &mut closed, "search_issues", &json!({"page": 2})).unwrap();
        assert_eq!(second["items"], json!([]));
        let read = json!({"method": "get", "owner": "octo", "repo": "demo", "issue_number": 7});
        assert_eq!(
            call(&mut seed, &mut closed, "issue_read", &read).unwrap()["state"],
            "open"
        );
        assert!(
            call(
                &mut seed,
                &mut closed,
                "issue_write",
                &json!({"method": "create", "title": "x"})
            )
            .is_err()
        );
        let missing = json!({"method": "update", "state": "closed", "owner": "octo", "repo": "demo", "issue_number": 9});
        assert!(call(&mut seed, &mut closed, "issue_write", &missing).is_err());
        assert!(closed.is_empty());
        let close = json!({"method": "update", "state": "closed", "state_reason": "completed",
                           "owner": "octo", "repo": "demo", "issue_number": 7});
        call(&mut seed, &mut closed, "issue_write", &close).unwrap();
        assert_eq!(closed, ["octo/demo#7"]);
        let after = call(&mut seed, &mut closed, "search_issues", &json!({})).unwrap();
        assert_eq!(after["total_count"], 0);
        assert_eq!(
            call(&mut seed, &mut closed, "issue_read", &read).unwrap()["state"],
            "closed"
        );
    }

    /// Issue #1138: a closed issue reopened is listed and read as open again; a name the seed
    /// does not hold, or an issue already open, reopens nothing.
    #[test]
    fn a_reopened_issue_is_open_again() {
        let mut seed = seed();
        let mut closed = Vec::new();
        assert!(!reopen(&mut seed, "octo/demo#7"));
        assert!(!reopen(&mut seed, "octo/demo#9"));
        assert!(reopen(&mut seed, "octo/demo#8"));
        let listed = call(&mut seed, &mut closed, "search_issues", &json!({})).unwrap();
        assert_eq!(listed["total_count"], 2);
        let read = json!({"method": "get", "owner": "octo", "repo": "demo", "issue_number": 8});
        assert_eq!(
            call(&mut seed, &mut closed, "issue_read", &read).unwrap()["state"],
            "open"
        );
    }
}
