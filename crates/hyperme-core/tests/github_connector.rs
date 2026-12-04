//! The GitHub connector (#339): the preset as data, the 0.2 preview gate and the scopes the
//! device-flow sign-in asks for. Tests cite the issue's AC-n.

use hyperme_core::config::Connectors;
use hyperme_core::connector_settings as cs;
use hyperme_core::connector_setup::{consent_scopes, features};
use hyperme_core::registry::{Auth, Registry, ToolAccess, Transport};

fn github() -> hyperme_core::registry::Connector {
    Registry::load(None, &[])
        .unwrap()
        .get("github")
        .unwrap()
        .clone()
}

/// AC-1: GitHub ships as a device-flow preset with the public client ID, one issues server and
/// "ask before" on every tool that writes.
#[test]
fn the_github_preset_is_built_in_data() {
    let github = github();
    assert!(github.builtin && github.tools_verified);
    assert_eq!(github.preview, hyperme_core::registry::Preview::V0_2);
    let Auth::Device(device) = &github.auth else {
        panic!("github signs in with the device flow: {:?}", github.auth);
    };
    assert_eq!(device.device_url, "https://github.com/login/device/code");
    assert_eq!(
        device.token_url,
        "https://github.com/login/oauth/access_token"
    );
    assert_eq!(device.client_id, "Ov23liCnJwlgheltlfKs");
    assert_eq!(device.verification_page, "https://github.com/login/device");
    assert!(
        device
            .applications_page
            .starts_with("https://github.com/settings/")
    );
    assert!(
        device
            .token_page
            .starts_with("https://github.com/settings/")
    );
    let ids: Vec<&str> = github.servers.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ids, ["issues"]);
    assert_eq!(
        github.servers[0].transport,
        Transport::Http("https://api.githubcopilot.com/mcp/x/issues".to_owned())
    );
    for tool in ["issue_read", "list_issues", "search_issues"] {
        assert_eq!(github.access(tool), ToolAccess::Read, "{tool}");
    }
    for tool in ["issue_write", "add_issue_comment", "sub_issue_write"] {
        assert_eq!(github.access(tool), ToolAccess::Ask, "{tool}");
    }
}

/// AC-2: GitHub is offered in Settings only with the 0.2 preview on; Google either way.
#[test]
fn github_is_offered_only_with_the_preview_on() {
    let registry = Registry::load(None, &[]).unwrap();
    let ids = |v0_2| {
        cs::add_choices(&registry, &Connectors::default(), v0_2)
            .into_iter()
            .map(|c| c.id)
            .collect::<Vec<_>>()
    };
    assert!(!ids(false).contains(&"github".to_owned()));
    assert!(ids(false).contains(&"google".to_owned()));
    let on = cs::add_choices(&registry, &Connectors::default(), true);
    let choice = on.iter().find(|c| c.id == "github").unwrap();
    assert!(choice.ready);
}

/// AC-3, AC-8: public repositories are the default; private ones are a switch that starts
/// off, says in plain words what it grants, and asks for `repo` alone.
#[test]
fn private_repositories_are_a_switch_that_starts_off() {
    let github = github();
    let offered = features(&github);
    let issues = offered.iter().find(|f| f.id == "issues").unwrap();
    assert!(issues.on_by_default);
    assert!(issues.label.contains("public"));
    let private = offered.iter().find(|f| f.id == "issues.private").unwrap();
    assert!(!private.on_by_default);
    assert!(
        private.label.contains("every private repository"),
        "{}",
        private.label
    );

    assert_eq!(
        consent_scopes(&github, &["issues".to_owned()]).unwrap(),
        ["public_repo"]
    );
    assert_eq!(
        consent_scopes(&github, &["issues".to_owned(), "issues.private".to_owned()]).unwrap(),
        ["repo"]
    );
}
