//! The pages load nothing from outside the app (spec 922, R-30, AC-15): an answer that names an
//! image or a page can send nothing out, whatever a component does with its text.

#[test]
fn csp_is_closed() {
    let conf = concat!(env!("CARGO_MANIFEST_DIR"), "/tauri.conf.json");
    let conf: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(conf).unwrap()).unwrap();
    let csp = conf["app"]["security"]["csp"].as_str().expect("a policy");
    let directives: Vec<Vec<&str>> = csp
        .split(';')
        .map(|directive| directive.split_whitespace().collect())
        .collect();
    // Images, scripts, frames and connections have no rule of their own, so this one holds them.
    assert!(directives.contains(&vec!["default-src", "'self'"]), "{csp}");
    for source in directives.iter().flat_map(|directive| &directive[1..]) {
        assert!(
            ["'self'", "'unsafe-inline'", "hyperme-audio:"].contains(source),
            "{source} lets a page reach outside the app: {csp}"
        );
    }
    let scripts = directives.iter().any(|d| d[0].starts_with("script-src"));
    assert!(!scripts, "a script rule of its own: {csp}");
}
