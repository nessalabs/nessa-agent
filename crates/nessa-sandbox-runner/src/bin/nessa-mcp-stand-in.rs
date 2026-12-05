#![cfg_attr(not(test), warn(clippy::disallowed_methods, clippy::disallowed_types))]

use std::{
    io::{Read, Write},
    os::unix::net::UnixStream,
};

use nessa_sandbox_runner::{domain::paths::MCP_SOCKET, helpers::socket};
use serde_json::json;

fn main() {
    let Some(server) = std::env::args().nth(1) else {
        eprintln!("nessa-mcp-stand-in: name the server");
        std::process::exit(2);
    };
    let mut stream = match UnixStream::connect(socket(MCP_SOCKET)) {
        Ok(stream) => stream,
        Err(error) => {
            eprintln!("nessa-mcp-stand-in: {error}");
            std::process::exit(1);
        }
    };
    let mut hello = json!({ "server": server }).to_string();
    hello.push('\n');
    if stream.write_all(hello.as_bytes()).is_err() {
        std::process::exit(1);
    }
    let Ok(mut from_runner) = stream.try_clone() else {
        std::process::exit(1);
    };
    let reader = std::thread::spawn(move || {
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
    });
    let _ = std::io::copy(&mut std::io::stdin().lock(), &mut stream);
    let _ = stream.shutdown(std::net::Shutdown::Write);
    let _ = reader.join();
}
