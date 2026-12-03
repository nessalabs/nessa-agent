use super::SshAlias;
use std::ffi::OsString;
use std::path::Path;

/// Options every invocation carries: never prompt, never use the person's own
/// master, report only errors (so stderr can be read, see [`super::read_exit`]).
fn common(control: &Path) -> Vec<OsString> {
    let mut args: Vec<OsString> = Vec::new();
    args.push("-S".into());
    args.push(control.as_os_str().to_owned());
    for option in [
        "BatchMode=yes",
        "LogLevel=ERROR",
        "ServerAliveInterval=15",
        "ServerAliveCountMax=3",
    ] {
        args.push("-o".into());
        args.push(option.into());
    }
    args
}

fn ending(mut args: Vec<OsString>, alias: &SshAlias) -> Vec<OsString> {
    args.push("--".into());
    args.push(alias.as_str().into());
    args
}

/// The private master: no command, no shell, no persistence past its owner,
/// and a forward that cannot be set up ends it.
pub fn master_args(control: &Path, alias: &SshAlias) -> Vec<OsString> {
    let mut args: Vec<OsString> = vec!["-M".into(), "-N".into(), "-T".into()];
    args.extend(common(control));
    for option in [
        "ControlMaster=yes",
        "ControlPersist=no",
        "ExitOnForwardFailure=yes",
        "StreamLocalBindUnlink=yes",
    ] {
        args.push("-o".into());
        args.push(option.into());
    }
    ending(args, alias)
}

/// One command through the master. `remote` is joined by the remote login
/// shell, so callers pass words that need no quoting (`sh`, `-s`) and send
/// the script on stdin.
pub fn command_args(control: &Path, alias: &SshAlias, remote: &[&str]) -> Vec<OsString> {
    let mut args: Vec<OsString> = vec!["-T".into()];
    args.extend(common(control));
    args.push("-o".into());
    args.push("ControlMaster=no".into());
    let mut args = ending(args, alias);
    args.extend(remote.iter().map(OsString::from));
    args
}

/// Ask the master to forward `local` (a socket we bind) to `remote` (the
/// gateway's socket on the host).
pub fn forward_args(control: &Path, alias: &SshAlias, local: &Path, remote: &str) -> Vec<OsString> {
    let mut args = common(control);
    args.push("-O".into());
    args.push("forward".into());
    let mut spec = OsString::from("-L");
    spec.push(local.as_os_str());
    spec.push(":");
    spec.push(remote);
    args.push(spec);
    ending(args, alias)
}

/// A control request to the master.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    Check,
    Exit,
}

pub fn control_args(control: &Path, alias: &SshAlias, request: Control) -> Vec<OsString> {
    let mut args = common(control);
    args.push("-O".into());
    args.push(
        match request {
            Control::Check => "check",
            Control::Exit => "exit",
        }
        .into(),
    );
    ending(args, alias)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(args: &[OsString]) -> Vec<String> {
        args.iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn the_alias_always_follows_a_double_dash() {
        let alias = SshAlias::parse("box").unwrap();
        let control = Path::new("/s/c1");
        for args in [
            master_args(control, &alias),
            command_args(control, &alias, &["sh", "-s"]),
            forward_args(control, &alias, Path::new("/s/l1"), "/run/g.sock"),
            control_args(control, &alias, Control::Check),
        ] {
            let words = text(&args);
            let at = words.iter().position(|w| w == "--").unwrap();
            assert_eq!(words[at + 1], "box");
            assert!(words.contains(&"BatchMode=yes".to_owned()));
            assert!(words.windows(2).any(|w| w == ["-S", "/s/c1"]));
        }
    }

    #[test]
    fn only_the_master_owns_the_connection_and_its_forwards() {
        let alias = SshAlias::parse("box").unwrap();
        let control = Path::new("/s/c1");
        let master = text(&master_args(control, &alias));
        for option in [
            "ControlMaster=yes",
            "ExitOnForwardFailure=yes",
            "StreamLocalBindUnlink=yes",
            "ControlPersist=no",
        ] {
            assert!(master.contains(&option.to_owned()), "{option}");
        }
        assert!(master.starts_with(&["-M".to_owned(), "-N".to_owned()]));
        let command = text(&command_args(control, &alias, &["sh", "-s"]));
        assert!(command.contains(&"ControlMaster=no".to_owned()));
        assert_eq!(&command[command.len() - 2..], ["sh", "-s"]);
        let forward = text(&forward_args(
            control,
            &alias,
            Path::new("/s/l1"),
            "/run/g.sock",
        ));
        assert!(forward.contains(&"-L/s/l1:/run/g.sock".to_owned()));
        assert!(forward.windows(2).any(|w| w == ["-O", "forward"]));
        let exit = text(&control_args(control, &alias, Control::Exit));
        assert!(exit.windows(2).any(|w| w == ["-O", "exit"]));
    }
}
