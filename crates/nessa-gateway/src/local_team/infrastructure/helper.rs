use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;

use nessa_agent_launch::protocol::{HelperAnswer, HelperRequest, HELPER_VERSION};
use nessa_agent_launch::spec::EgressProvider;

use super::run::TOKEN_SOCKET_VARIABLE;

const MAX_ANSWER: u64 = 64 * 1024;

pub fn print_token(provider: &str) -> i32 {
    match ask(provider) {
        Ok(token) => {
            let mut out = std::io::stdout();
            let _ = writeln!(out, "{token}");
            let _ = out.flush();
            0
        }
        Err(why) => {
            let _ = writeln!(std::io::stderr(), "nessa token-helper: {why}");
            1
        }
    }
}

fn ask(provider: &str) -> Result<String, String> {
    let provider: EgressProvider =
        serde_json::from_value(serde_json::Value::String(provider.to_owned()))
            .map_err(|_| format!("{provider:?} is not a model provider"))?;
    let socket = std::env::var_os(TOKEN_SOCKET_VARIABLE)
        .ok_or_else(|| format!("{TOKEN_SOCKET_VARIABLE} is not set"))?;
    let mut stream = UnixStream::connect(&socket).map_err(|error| error.to_string())?;
    let mut line = serde_json::to_string(&HelperRequest {
        v: HELPER_VERSION,
        provider,
    })
    .map_err(|error| error.to_string())?;
    line.push('\n');
    stream
        .write_all(line.as_bytes())
        .map_err(|error| error.to_string())?;
    let mut answer = String::new();
    BufReader::new(stream.take(MAX_ANSWER))
        .read_line(&mut answer)
        .map_err(|error| error.to_string())?;
    match serde_json::from_str::<HelperAnswer>(answer.trim_end()) {
        Ok(HelperAnswer::Token { token, .. }) => Ok(token),
        Ok(HelperAnswer::Refused { refused, .. }) => Err(format!("refused: {refused:?}")),
        Err(_) => Err("the gateway gave no answer".to_owned()),
    }
}
