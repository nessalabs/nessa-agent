use std::{
    io::{self, BufRead, BufReader, Read, Write},
    os::unix::net::UnixStream,
    path::PathBuf,
};

use crate::domain::{environment::ROOT_VARIABLE, paths::RunnerPaths};

pub const MAX_ANSWER: u64 = 64 * 1024;

pub fn paths() -> RunnerPaths {
    std::env::var_os(ROOT_VARIABLE).map_or_else(RunnerPaths::system, RunnerPaths::under)
}

pub fn socket(fixed: &str) -> PathBuf {
    paths().socket(fixed)
}

pub fn ask(fixed: &str, request: &serde_json::Value) -> io::Result<String> {
    let mut stream = UnixStream::connect(socket(fixed))?;
    let mut line = request.to_string();
    line.push('\n');
    stream.write_all(line.as_bytes())?;
    let mut answer = String::new();
    BufReader::new(stream.take(MAX_ANSWER)).read_line(&mut answer)?;
    Ok(answer.trim_end().to_owned())
}

pub fn git_fields(input: impl BufRead) -> Vec<(String, String)> {
    input
        .lines()
        .map_while(Result::ok)
        .take_while(|line| !line.is_empty())
        .filter_map(|line| {
            line.split_once('=')
                .map(|(key, value)| (key.to_owned(), value.to_owned()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn git_fields_stop_at_blank_line() {
        let fields = git_fields(&b"protocol=https\nhost=github.com\n\nhost=evil\n"[..]);
        assert_eq!(
            fields,
            [
                ("protocol".into(), "https".into()),
                ("host".into(), "github.com".into())
            ]
        );
    }
}
