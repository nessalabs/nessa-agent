//! [`HostLink`] over one private ssh master. Every step on the host is a
//! `sh -s` script read from stdin, so nothing the laptop sends is parsed by
//! a login shell's own startup, and every argument is single-quoted.
use crate::host_client::application::{HostLink, HostReading, LinkFailure, LocalBundle, Program};
use crate::host_client::domain::{Cause, Platform};
use nessa_ssh_forward::domain::{ForwardNames, OwnerKind, SshAlias};
use nessa_ssh_forward::infrastructure::{JoinedListener, Master, SshFailure, SshProgram};
use serde_json::Value;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::Path;
use std::time::Duration;

const HOST: &str = "\"$HOME/.nessa/host\"";
const PROOF_WAIT: Duration = Duration::from_secs(5);

/// One host reached through a master this command started and stops.
pub struct SshHostLink {
    master: Master,
    forward: Option<(String, JoinedListener)>,
}

fn ssh(failure: SshFailure) -> LinkFailure {
    let cause = match failure {
        SshFailure::NeedsInteractiveAuth(_) => Cause::NeedsInteractiveAuth,
        SshFailure::ForwardingDisabled(_) => Cause::ForwardingDisabled,
        _ => Cause::SshFailed,
    };
    LinkFailure::Ssh(cause, failure.to_string())
}

/// `text` as one single-quoted shell word.
pub fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

fn nonce() -> String {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).expect("the system has randomness");
    hex::encode(bytes)
}

fn binary(program: &Program) -> String {
    match program {
        Program::Current => format!("{HOST}/current/nessa"),
        Program::Version(name) => format!("{HOST}/versions/{}/nessa", quoted(name)),
        Program::Uploaded(directory) => format!("{}/nessa", quoted(directory)),
    }
}

fn tail(text: &str) -> String {
    text.trim()
        .lines()
        .last()
        .unwrap_or("")
        .chars()
        .take(400)
        .collect()
}

/// The receipt `nonce` framed in `stdout`.
fn receipt(stdout: &[u8], stderr: &str, nonce: &str) -> Result<Value, LinkFailure> {
    let text = String::from_utf8_lossy(stdout);
    let prefix = format!("NESSA-RECEIPT {nonce} ");
    let Some(line) = text.lines().find_map(|line| line.strip_prefix(&prefix)) else {
        return Err(LinkFailure::Protocol(format!(
            "nessa service printed no receipt: {}",
            tail(stderr)
        )));
    };
    let body: Value = serde_json::from_str(line)
        .map_err(|_| LinkFailure::Protocol("the receipt is not JSON".into()))?;
    if body["ok"] == Value::Bool(true) {
        return Ok(body);
    }
    let code = body["refusal"].as_str().unwrap_or("");
    Err(LinkFailure::Refused(
        Cause::from_host(code),
        body["detail"].as_str().unwrap_or(code).to_owned(),
    ))
}

fn probe_line(stdout: &[u8], nonce: &str) -> Option<Platform> {
    let text = String::from_utf8_lossy(stdout);
    let prefix = format!("NESSA-PROBE {nonce} ");
    let line = text.lines().find_map(|line| line.strip_prefix(&prefix))?;
    let mut parts = line.split('|');
    Some(Platform {
        system: parts.next()?.trim().to_owned(),
        machine: parts.next()?.trim().to_owned(),
        libc: parts.next().unwrap_or("").trim().to_owned(),
    })
}

fn answers_health(address: SocketAddr) -> bool {
    let Ok(mut stream) = TcpStream::connect_timeout(&address, PROOF_WAIT) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(PROOF_WAIT));
    let _ = stream.set_write_timeout(Some(PROOF_WAIT));
    if stream
        .write_all(b"GET /health HTTP/1.1\r\nHost: nessa\r\nConnection: close\r\n\r\n")
        .is_err()
    {
        return false;
    }
    let mut head = [0u8; 12];
    stream.read_exact(&mut head).is_ok() && head.starts_with(b"HTTP/1.") && &head[9..12] == b"200"
}

impl SshHostLink {
    /// Start a master to `alias`, its sockets named in `directory` (0700,
    /// made by the caller), and wait for it within `within`.
    pub fn open(
        program: &SshProgram,
        alias: &SshAlias,
        directory: &Path,
        within: Duration,
    ) -> Result<Self, LinkFailure> {
        let names = ForwardNames::new(
            directory,
            OwnerKind::Cli,
            std::process::id(),
            alias.as_str(),
            0,
        )
        .map_err(|error| LinkFailure::Ssh(Cause::SshFailed, error.to_string()))?;
        let master = Master::start(program, alias, names, within).map_err(ssh)?;
        Ok(Self {
            master,
            forward: None,
        })
    }

    fn script(&self, script: String) -> Result<(Vec<u8>, String), LinkFailure> {
        let output = self
            .master
            .run(&["sh", "-s"], script.into_bytes())
            .map_err(ssh)?;
        Ok((output.stdout, output.stderr))
    }

    fn send(&self, file: &Path, into: &str) -> Result<(), LinkFailure> {
        let bytes = std::fs::read(file).map_err(|error| {
            LinkFailure::Protocol(format!("{} could not be read: {error}", file.display()))
        })?;
        let length = bytes.len();
        let target = quoted(into);
        let output = self
            .master
            .run(
                &[&format!(
                    "umask 077 && cat > {target} && chmod 700 {target} && wc -c < {target}"
                )],
                bytes,
            )
            .map_err(ssh)?;
        let written = String::from_utf8_lossy(&output.stdout)
            .trim()
            .parse::<usize>();
        if output.code != Some(0) || written != Ok(length) {
            return Err(LinkFailure::Protocol(format!(
                "the upload of {} stopped short: {}",
                file.display(),
                tail(&output.stderr)
            )));
        }
        Ok(())
    }

    /// Stop the master and every forward through it.
    pub fn close(mut self) {
        if let Some((_, listener)) = self.forward.take() {
            listener.close();
        }
        self.master.stop();
    }
}

impl HostLink for SshHostLink {
    fn probe(&mut self) -> Result<HostReading, LinkFailure> {
        let (probe, status) = (nonce(), nonce());
        let script = format!(
            "h={HOST}\n\
             printf 'NESSA-PROBE {probe} %s|%s|%s\\n' \"$(uname -s)\" \"$(uname -m)\" \"$(getconf GNU_LIBC_VERSION 2>/dev/null)\"\n\
             b=\n\
             if [ -x \"$h/current/nessa\" ]; then b=\"$h/current/nessa\"; else\n\
             for c in \"$h\"/versions/*/nessa; do if [ -x \"$c\" ]; then b=\"$c\"; fi; done; fi\n\
             if [ -z \"$b\" ]; then exit 0; fi\n\
             exec \"$b\" service status --nonce {status}\n"
        );
        let (stdout, stderr) = self.script(script)?;
        let platform = probe_line(&stdout, &probe).ok_or_else(|| {
            LinkFailure::Protocol(format!(
                "the host did not answer the probe: {}",
                tail(&stderr)
            ))
        })?;
        let printed =
            String::from_utf8_lossy(&stdout).contains(&format!("NESSA-RECEIPT {status} "));
        let status = if printed {
            Some(receipt(&stdout, &stderr, &status)?)
        } else if !stderr.trim().is_empty() {
            return Err(LinkFailure::Protocol(format!(
                "the installed nessa did not answer status: {}",
                tail(&stderr)
            )));
        } else {
            None
        };
        Ok(HostReading { platform, status })
    }

    fn upload(&mut self, bundle: &LocalBundle) -> Result<String, LinkFailure> {
        let marker = nonce();
        let (stdout, stderr) = self.script(format!(
            "umask 077\n\
             mkdir -p {HOST}/uploads || exit 1\n\
             d=$(mktemp -d {HOST}/uploads/u.XXXXXXXX) || exit 1\n\
             printf 'NESSA-UPLOAD {marker} %s\\n' \"$d\"\n"
        ))?;
        let text = String::from_utf8_lossy(&stdout);
        let prefix = format!("NESSA-UPLOAD {marker} ");
        let directory = text
            .lines()
            .find_map(|line| line.strip_prefix(&prefix))
            .filter(|directory| directory.starts_with('/') && !directory.contains('\''))
            .map(str::to_owned)
            .ok_or_else(|| {
                LinkFailure::Protocol(format!(
                    "the host made no upload directory: {}",
                    tail(&stderr)
                ))
            })?;
        self.send(&bundle.program, &format!("{directory}/nessa"))?;
        self.send(&bundle.archive, &format!("{directory}/bundle.tar.zst"))?;
        Ok(directory)
    }

    fn discard(&mut self, upload: &str) {
        if upload.contains("/.nessa/host/uploads/u.") && !upload.contains("..") {
            let _ = self.script(format!("rm -rf -- {}\n", quoted(upload)));
        }
    }

    fn service(&mut self, program: &Program, args: &[&str]) -> Result<Value, LinkFailure> {
        let nonce = nonce();
        let words: Vec<String> = args.iter().map(|arg| quoted(arg)).collect();
        let script = format!(
            "exec {} service {} --nonce {nonce}\n",
            binary(program),
            words.join(" ")
        );
        let (stdout, stderr) = self.script(script)?;
        receipt(&stdout, &stderr, &nonce)
    }

    fn unforward(&mut self) {
        if let Some((_, listener)) = self.forward.take() {
            listener.close();
        }
    }

    fn forward(&mut self, socket: &str) -> Result<SocketAddr, LinkFailure> {
        if let Some((forwarded, listener)) = &self.forward {
            if forwarded == socket {
                return Ok(listener.address());
            }
        }
        let local = self.master.forward(socket).map_err(ssh)?.to_path_buf();
        let listener = JoinedListener::bind(None, local)
            .map_err(|error| LinkFailure::Ssh(Cause::SshFailed, error.to_string()))?;
        let address = listener.address();
        if !answers_health(address) {
            listener.close();
            let mut said = self.master.said();
            for _ in 0..10 {
                if !said.is_empty() {
                    break;
                }
                nessa_timer::clock::os::sleep(Duration::from_millis(50));
                said = self.master.said();
            }
            return Err(match nessa_ssh_forward::domain::read_exit(&said) {
                nessa_ssh_forward::domain::ExitReading::ForwardingDisabled => {
                    LinkFailure::Ssh(Cause::ForwardingDisabled, tail(&said))
                }
                _ => LinkFailure::Ssh(
                    Cause::SshFailed,
                    format!("the forward to {socket} did not answer: {}", tail(&said)),
                ),
            });
        }
        if let Some((_, previous)) = self.forward.replace((socket.to_owned(), listener)) {
            previous.close();
        }
        Ok(address)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_single_quoted_whatever_they_hold() {
        assert_eq!(quoted("plain"), "'plain'");
        assert_eq!(quoted("it's $HOME"), "'it'\\''s $HOME'");
    }

    #[test]
    fn a_receipt_is_read_only_under_its_own_nonce() {
        let out = b"noise\nNESSA-RECEIPT other {\"ok\":true}\nNESSA-RECEIPT mine {\"ok\":false,\"refusal\":\"locked\",\"detail\":\"held\"}\n";
        assert_eq!(
            receipt(out, "", "mine"),
            Err(LinkFailure::Refused(Cause::Locked, "held".into()))
        );
        assert!(matches!(
            receipt(b"", "boom", "mine"),
            Err(LinkFailure::Protocol(_))
        ));
        let ok = receipt(
            b"NESSA-RECEIPT n1 {\"ok\":true,\"current\":null}\n",
            "",
            "n1",
        )
        .unwrap();
        assert_eq!(ok["current"], Value::Null);
    }

    #[test]
    fn the_probe_line_names_system_machine_and_libc() {
        let platform = probe_line(b"NESSA-PROBE n Linux|x86_64|glibc 2.35\n", "n").unwrap();
        assert_eq!(
            (
                platform.system.as_str(),
                platform.machine.as_str(),
                platform.libc.as_str()
            ),
            ("Linux", "x86_64", "glibc 2.35")
        );
        assert_eq!(
            probe_line(b"NESSA-PROBE n Linux|aarch64|\n", "n")
                .unwrap()
                .libc,
            ""
        );
        assert!(probe_line(b"NESSA-PROBE x Linux|x|\n", "n").is_none());
    }
}
