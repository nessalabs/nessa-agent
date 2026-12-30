use super::SshAlias;
use std::ffi::OsString;
use std::path::Path;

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

pub fn command_args(control: &Path, alias: &SshAlias, remote: &[&str]) -> Vec<OsString> {
    let mut args: Vec<OsString> = vec!["-T".into()];
    args.extend(common(control));
    args.push("-o".into());
    args.push("ControlMaster=no".into());
    let mut args = ending(args, alias);
    args.extend(remote.iter().map(OsString::from));
    args
}

pub fn valid_remote_socket_path(remote: &str) -> bool {
    remote.starts_with('/')
        && !remote
            .chars()
            .any(|c| c == ':' || c.is_whitespace() || c.is_control())
}

pub fn forward_args(
    control: &Path,
    alias: &SshAlias,
    local: &Path,
    remote: &str,
) -> Option<Vec<OsString>> {
    if !valid_remote_socket_path(remote) {
        return None;
    }
    let mut args = common(control);
    args.push("-O".into());
    args.push("forward".into());
    let mut spec = OsString::from("-L");
    spec.push(local.as_os_str());
    spec.push(":");
    spec.push(remote);
    args.push(spec);
    Some(ending(args, alias))
}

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
            forward_args(control, &alias, Path::new("/s/l1"), "/run/g.sock").unwrap(),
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
        let forward = text(
            &forward_args(control, &alias, Path::new("/s/l1"), "/run/g.sock").unwrap(),
        );
        assert!(forward.contains(&"-L/s/l1:/run/g.sock".to_owned()));
        assert!(forward.windows(2).any(|w| w == ["-O", "forward"]));
        let exit = text(&control_args(control, &alias, Control::Exit));
        assert!(exit.windows(2).any(|w| w == ["-O", "exit"]));
    }

    #[test]
    fn forward_args_rejects_colon_whitespace_control_and_relative_paths() {
        let alias = SshAlias::parse("box").unwrap();
        let control = Path::new("/s/c1");
        let local = Path::new("/s/l1");
        for bad in [
            "/x:127.0.0.1:22",
            "/run/has space.sock",
            "/run/has\ttab.sock",
            "/run/has\nnewline.sock",
            "/run/has\x1besc.sock",
            "relative/g.sock",
            "",
        ] {
            assert_eq!(forward_args(control, &alias, local, bad), None, "{bad:?}");
        }
    }
}
