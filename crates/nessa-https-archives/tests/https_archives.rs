use super::*;
use std::fs::File;
use std::io::{self, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;

use rustls::crypto::CryptoProvider;

#[test]
fn building_a_client_names_the_tls_backend_this_process_uses() {
    HttpsArchives::new().expect("an https client");

    let installed = CryptoProvider::get_default()
        .expect("this process has a tls backend")
        .clone();

    assert_eq!(
        installed.cipher_suites,
        rustls::crypto::ring::default_provider().cipher_suites,
        "the tls backend is not the one this module installs"
    );
}

fn staged(directory: &std::path::Path) -> StagedArchive {
    let path = directory.join("download");
    let file = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(true)
        .open(&path)
        .expect("a temporary staged file");
    StagedArchive::new(file, path)
}

struct Interrupted {
    before: Vec<u8>,
}

impl Read for Interrupted {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if self.before.is_empty() {
            return Err(io::Error::new(io::ErrorKind::ConnectionReset, "reset"));
        }
        let taken = self.before.len().min(buffer.len());
        buffer[..taken].copy_from_slice(&self.before[..taken]);
        self.before.drain(..taken);
        Ok(taken)
    }
}

#[test]
fn a_status_that_says_no_carries_the_status() {
    assert_eq!(refusal(404), Some(SourceFailure::Refused(404)));
    assert_eq!(refusal(503), Some(SourceFailure::Refused(503)));
    assert_eq!(refusal(302), Some(SourceFailure::Refused(302)));
}

#[test]
fn a_success_is_not_a_refusal() {
    assert_eq!(refusal(200), None);
    assert_eq!(refusal(206), None);
}

#[test]
fn a_body_that_arrives_is_stored_whole() {
    let root = tempfile::tempdir().expect("a temporary directory");
    let mut staged = staged(root.path());
    let body = b"archive bytes".repeat(10_000);

    store(&mut body.as_slice(), &mut staged, 1_000_000).expect("the body is stored");

    let written = std::fs::read(staged.path()).expect("the staged file reads");
    assert_eq!(written, body);
}

#[test]
fn a_transfer_that_comes_apart_is_the_networks_doing() {
    let root = tempfile::tempdir().expect("a temporary directory");
    let mut staged = staged(root.path());
    let mut body = Interrupted {
        before: b"half an archive".to_vec(),
    };

    let failure = store(&mut body, &mut staged, 1_000_000).expect_err("an interrupted transfer");

    assert!(
        matches!(failure, SourceFailure::Unreachable(_)),
        "an interrupted transfer is not a refusal or a full disk: {failure:?}"
    );
}

#[test]
fn a_body_that_cannot_be_written_is_this_machines_doing() {
    let root = tempfile::tempdir().expect("a temporary directory");
    let path = root.path().join("download");
    std::fs::write(&path, b"").expect("an empty staged file");
    let readable = File::open(&path).expect("a handle that cannot be written");
    let mut staged = StagedArchive::new(readable, path);

    let failure =
        store(&mut b"archive bytes".as_slice(), &mut staged, 1_000_000).expect_err("no write");

    assert!(
        matches!(failure, SourceFailure::NotStored(_)),
        "a write that could not complete is not a network failure: {failure:?}"
    );
}

#[test]
fn a_body_that_does_not_stop_is_refused_rather_than_kept() {
    let root = tempfile::tempdir().expect("a temporary directory");
    let mut staged = staged(root.path());
    let mut endless = io::repeat(b'x');

    let failure = store(&mut endless, &mut staged, 4096).expect_err("an endless body");

    assert_eq!(failure, SourceFailure::TooLarge(4096));
    let kept = std::fs::metadata(staged.path())
        .expect("the staged file exists")
        .len();
    assert!(
        kept <= 4096 + TRANSFER_CHUNK as u64,
        "an endless body kept writing past the bound: {kept} bytes"
    );
}

#[test]
fn a_body_exactly_at_the_bound_is_kept() {
    let root = tempfile::tempdir().expect("a temporary directory");
    let mut staged = staged(root.path());
    let body = vec![b'x'; 4096];

    store(&mut body.as_slice(), &mut staged, 4096).expect("a body at the bound is not over it");
}

fn one_plain_http_reply(body: &'static [u8]) -> (u16, thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback port");
    let port = listener.local_addr().expect("the bound address").port();
    let served = thread::spawn(move || {
        let Ok((mut connection, _)) = listener.accept() else {
            return;
        };
        let mut request = Vec::new();
        let mut byte = [0u8; 1];
        while !request.ends_with(b"\r\n\r\n") {
            match connection.read(&mut byte) {
                Ok(0) | Err(_) => return,
                Ok(_) => request.push(byte[0]),
            }
        }
        let header = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nContent-Type: application/gzip\r\n\r\n",
            body.len()
        );
        let _ = connection
            .write_all(header.as_bytes())
            .and_then(|()| connection.write_all(body))
            .and_then(|()| connection.flush());
    });
    (port, served)
}

#[test]
fn a_plain_http_url_is_never_fetched() {
    let archive = b"archive bytes that would be stored if http were fetched";
    let (port, served) = one_plain_http_reply(archive);

    let root = tempfile::tempdir().expect("a temporary directory");
    let mut staged = staged(root.path());
    let source = HttpsArchives::new().expect("an https client");

    let failure = source
        .download(
            &format!("http://127.0.0.1:{port}/runtime.tgz"),
            archive.len() as u64,
            &mut staged,
        )
        .expect_err("plain http is not fetched");

    assert!(
        matches!(failure, SourceFailure::Unreachable(_)),
        "{failure:?}"
    );
    assert_eq!(
        std::fs::metadata(staged.path())
            .expect("the staged file exists")
            .len(),
        0,
        "nothing may be written for a url that was never fetched"
    );

    assert!(
        TcpStream::connect(("127.0.0.1", port)).is_ok(),
        "the server was listening the whole time"
    );
    served.join().expect("the one-shot server finishes");
}

#[test]
fn a_watched_download_tells_what_arrived_and_stops_when_told_to() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let seen = Arc::new(Mutex::new(Vec::new()));
    let told = seen.clone();
    let mut staged = staged(directory.path()).watched(Box::new(move |bytes| {
        told.lock().unwrap().push(bytes);
        bytes <= TRANSFER_CHUNK as u64
    }));
    let mut body = io::repeat(7).take(4 * TRANSFER_CHUNK as u64);

    let failure = store(&mut body, &mut staged, u64::MAX).expect_err("it was stopped");

    assert_eq!(failure, SourceFailure::Stopped);
    let chunk = TRANSFER_CHUNK as u64;
    assert_eq!(*seen.lock().unwrap(), [chunk, 2 * chunk]);
}
