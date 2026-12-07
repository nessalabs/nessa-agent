use nessa_agent_launch::spec::{launch_spec, LaunchAgent};
use nessa_sandbox_runner::domain::paths::{GIT_CREDENTIAL_HELPER, MCP_STAND_IN, TOKEN_HELPER};

const DOCKERFILE: &str = include_str!("../../../deploy/sandbox-image/Dockerfile");

fn installed_at(name: &str, directory: &str) -> bool {
    DOCKERFILE.lines().any(|line| {
        line.starts_with("COPY ")
            && line.contains(&format!("release/{name} "))
            && line.ends_with(&format!(" {directory}/"))
    })
}

#[test]
fn the_image_puts_each_agent_and_helper_where_the_runner_looks() {
    assert!(DOCKERFILE.contains("WORKDIR /opt/nessa/agents"));
    for agent in [
        LaunchAgent::named("claude").unwrap(),
        LaunchAgent::named("codex").unwrap(),
    ] {
        let executable = launch_spec(agent).executable;
        let relative = executable
            .strip_prefix("/opt/nessa/agents/")
            .expect("agents live under /opt/nessa/agents");
        let (folder, name) = relative.split_once('/').unwrap();
        assert!(
            DOCKERFILE.contains(&format!("{folder}/\n")),
            "{executable}: no {folder}/ copied"
        );
        assert!(
            DOCKERFILE.contains(&format!("ln -s node_modules/.bin/{name} {name}")),
            "{executable}: not linked"
        );
    }
    for helper in [TOKEN_HELPER, GIT_CREDENTIAL_HELPER, MCP_STAND_IN] {
        let (directory, name) = helper.rsplit_once('/').unwrap();
        assert!(
            installed_at(name, directory),
            "{helper} is not copied to {directory}"
        );
    }
}
