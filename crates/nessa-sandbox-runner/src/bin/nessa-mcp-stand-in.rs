#![cfg_attr(not(test), warn(clippy::disallowed_methods, clippy::disallowed_types))]

use std::{
    io::{Read, Write},
    os::unix::net::UnixStream,
};

use nessa_protocol::mcp_stand_in::{Answer, Hello, MAX_HELLO_BYTES, SESSION_VARIABLE};
use nessa_sandbox_runner::{domain::paths::MCP_SOCKET, helpers::socket};
use serde_json::json;

fn line(value: &impl serde::Serialize) -> Option<Vec<u8>> {
    let mut line = serde_json::to_vec(value).ok()?;
    line.push(b'\n');
    Some(line)
}

fn answer(stream: &mut UnixStream) -> Option<Answer> {
    let mut line = Vec::new();
    let mut byte = [0u8; 1];
    while line.len() < MAX_HELLO_BYTES {
        if stream.read(&mut byte).ok()? == 0 {
            return None;
        }
        if byte[0] == b'\n' {
            return serde_json::from_slice(&line).ok();
        }
        line.push(byte[0]);
    }
    None
}

fn main() {
    let mut arguments = std::env::args().skip(1);
    let (Some(server), Some(configuration)) = (arguments.next(), arguments.next()) else {
        eprintln!("nessa-mcp-stand-in: name the server and its configuration");
        std::process::exit(2);
    };
    let mut stream = match UnixStream::connect(socket(MCP_SOCKET)) {
        Ok(stream) => stream,
        Err(error) => {
            eprintln!("nessa-mcp-stand-in: {error}");
            std::process::exit(1);
        }
    };
    let hello = Hello {
        server: server.clone(),
        configuration,
        session: std::env::var(SESSION_VARIABLE).unwrap_or_default(),
    };
    let said = line(&json!({ "server": server }))
        .zip(line(&hello))
        .is_some_and(|(runner, gateway)| {
            stream.write_all(&runner).is_ok() && stream.write_all(&gateway).is_ok()
        });
    if !said {
        std::process::exit(1);
    }
    match answer(&mut stream) {
        Some(Answer::Accepted) => {}
        Some(Answer::Refused { reason, message }) => {
            eprintln!("nessa-mcp-stand-in: the gateway refused {server} ({reason:?}): {message}");
            std::process::exit(1);
        }
        None => {
            eprintln!("nessa-mcp-stand-in: the gateway did not answer for {server}");
            std::process::exit(1);
        }
    }
    let Ok(mut from_runner) = stream.try_clone() else {
        std::process::exit(1);
    };
    std::thread::spawn(move || {
        let mut stdout = std::io::stdout().lock();
        let mut buffer = [0u8; 32 * 1024];
        while let Ok(read) = from_runner.read(&mut buffer) {
            if read == 0
                || stdout
                    .write_all(&buffer[..read])
                    .and_then(|()| stdout.flush())
                    .is_err()
            {
                break;
            }
        }
        std::process::exit(0);
    });
    let _ = std::io::copy(&mut std::io::stdin().lock(), &mut stream);
    let _ = stream.shutdown(std::net::Shutdown::Write);
    loop {
        std::thread::park();
    }
}
