use super::*;

#[test]
fn spec_projtools_005_an_agent_hears_only_of_what_it_may_suggest() {
    assert_eq!(definition(&[]), None);
    let told = definition(&[ProjectTool::Keys, ProjectTool::Api]).unwrap();
    let asked = &told["inputSchema"]["properties"]["tools"];
    assert_eq!(asked["items"]["enum"], json!(["keys", "api"]));
    assert_eq!(asked["maxItems"], 2);
    let description = told["description"].as_str().unwrap();
    assert!(description.contains("keys: ") && description.contains("api: "));
    assert!(!description.contains("services: ") && !description.contains("database: "));
}
