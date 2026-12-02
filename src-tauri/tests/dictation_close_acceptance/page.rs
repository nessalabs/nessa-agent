use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::thread;
use std::time::Duration;

use nessa_timer::clock;

pub(crate) const PATH: &str = "/desktop.html";
const HTML: &str = include_str!("desktop.html");

pub(crate) fn serve() -> std::io::Result<u16> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    listener.set_nonblocking(true)?;
    let port = listener.local_addr()?.port();
    thread::Builder::new()
        .name("dictation-close-fixture-http".into())
        .spawn(move || {
            let deadline = clock::os::now() + Duration::from_secs(15);
            while clock::os::now() < deadline {
                match listener.accept() {
                    Ok((stream, _)) => {
                        let _ = reply(stream);
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        clock::os::sleep(Duration::from_millis(5));
                    }
                    Err(_) => break,
                }
            }
        })?;
    Ok(port)
}

fn reply(mut stream: TcpStream) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_millis(250)))?;
    stream.set_write_timeout(Some(Duration::from_millis(250)))?;
    let mut request = BufReader::new((&stream).take(4096));
    let mut line = String::new();
    request.read_line(&mut line)?;
    let route = line.split_ascii_whitespace().nth(1);
    let (status, body) = if route == Some(PATH) {
        ("200 OK", HTML)
    } else {
        ("404 Not Found", "")
    };
    loop {
        line.clear();
        if request.read_line(&mut line)? == 0 || line == "\r\n" {
            break;
        }
    }
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}
