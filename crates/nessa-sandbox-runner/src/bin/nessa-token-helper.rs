#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

use nessa_agent_launch::protocol::{HelperAnswer, TOKEN_SOCKET};
use nessa_sandbox_runner::{domain::runner::HELPER_V1, helpers::ask};
use serde_json::json;

fn main() {
    let provider = std::env::args().nth(1).unwrap_or_default();
    let answer = ask(
        TOKEN_SOCKET,
        &json!({ "v": HELPER_V1, "provider": provider }),
    )
    .map_err(|error| error.to_string())
    .and_then(|line| {
        serde_json::from_str::<HelperAnswer>(&line)
            .map_err(|_| format!("an answer that is not one: {:?}", line.len()))
    });
    match answer {
        Ok(HelperAnswer::Token { token, .. }) => println!("{token}"),
        Ok(HelperAnswer::Refused { refused, .. }) => {
            eprintln!("nessa-token-helper: refused: {refused:?}");
            std::process::exit(1);
        }
        Err(why) => {
            eprintln!("nessa-token-helper: the runner did not answer: {why}");
            std::process::exit(1);
        }
    }
}
