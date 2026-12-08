#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

use nessa_agent_launch::protocol::GIT_CREDENTIAL_SOCKET;
use nessa_sandbox_runner::{
    helpers::{ask, git_fields},
    infrastructure::sockets::GitReply,
};
use serde_json::json;

fn main() {
    if std::env::args().nth(1).as_deref() != Some("get") {
        return;
    }
    let fields = git_fields(std::io::stdin().lock());
    let field = |name: &str| {
        fields
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.clone())
    };
    if field("protocol").as_deref() != Some("https") {
        return;
    }
    let Some(host) = field("host") else { return };
    let reply = ask(GIT_CREDENTIAL_SOCKET, &json!({ "host": host }))
        .ok()
        .and_then(|line| serde_json::from_str::<GitReply>(&line).ok());
    if let Some(GitReply::Issued { username, password }) = reply {
        println!("username={username}\npassword={password}");
    }
}
