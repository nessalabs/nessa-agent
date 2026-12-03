#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExitReading {
    NeedsInteractiveAuth,
    ForwardingDisabled,
    Other,
}

pub fn read_exit(stderr: &str) -> ExitReading {
    let lower = stderr.to_ascii_lowercase();
    let interactive = [
        "permission denied",
        "host key verification failed",
        "no more authentication methods",
        "too many authentication failures",
        "remote host identification has changed",
        "authenticity of host",
        "password:",
        "passphrase",
        "verification code",
    ];
    if interactive.iter().any(|said| lower.contains(said)) {
        return ExitReading::NeedsInteractiveAuth;
    }
    if lower.contains("administratively prohibited") {
        return ExitReading::ForwardingDisabled;
    }
    ExitReading::Other
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sign_in_failures_stop_retries_and_the_rest_back_off() {
        for said in [
            "someone@box: Permission denied (publickey,password).",
            "Host key verification failed.",
            "Enter passphrase for key '/home/a/.ssh/id_ed25519':",
            "The authenticity of host 'box (10.0.0.2)' can't be established.",
            "Received disconnect from 10.0.0.2: Too many authentication failures",
        ] {
            assert_eq!(read_exit(said), ExitReading::NeedsInteractiveAuth, "{said}");
        }
        assert_eq!(
            read_exit("channel 2: open failed: administratively prohibited: open failed"),
            ExitReading::ForwardingDisabled
        );
        for said in [
            "ssh: connect to host box port 22: Connection refused",
            "ssh: Could not resolve hostname box: Name or service not known",
            "Connection to box closed by remote host.",
            "",
        ] {
            assert_eq!(read_exit(said), ExitReading::Other, "{said}");
        }
    }
}
