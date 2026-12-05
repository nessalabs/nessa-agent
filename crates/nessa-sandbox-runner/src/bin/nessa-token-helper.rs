#![cfg_attr(not(test), warn(clippy::disallowed_methods, clippy::disallowed_types))]

use nessa_agent_launch::protocol::{HelperAnswer, TOKEN_SOCKET};
use nessa_sandbox_runner::{domain::runner::HELPER_V1, helpers::ask};
use serde_json::json;

fn main() {
    let provider = std::env::args().nth(1).unwrap_or_default();
    let answer = ask(
        TOKEN_SOCKET,
        &json!({ "v": HELPER_V1, "provider": provider }),
    )
    .ok()
    .and_then(|line| serde_json::from_str::<HelperAnswer>(&line).ok());
    match answer {
        Some(HelperAnswer::Token { token, .. }) => println!("{token}"),
        Some(HelperAnswer::Refused { refused, .. }) => {
            eprintln!("nessa-token-helper: refused: {refused:?}");
            std::process::exit(1);
        }
        None => {
            eprintln!("nessa-token-helper: the runner did not answer");
            std::process::exit(1);
        }
    }
}
