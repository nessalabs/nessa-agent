use crate::gateway::domain::value_objects::{
    agent_directory_variable, AgentDirectories, SearchPath, ServiceConfiguration, SystemdUnitName,
};
use std::path::{Path, PathBuf};

pub(super) fn unit_name(stage: &str, instance: Option<&str>) -> Result<SystemdUnitName, String> {
    let suffix = instance.map_or_else(String::new, |value| format!("-{value}"));
    SystemdUnitName::parse(format!("nessa-gateway-{stage}{suffix}.service"))
        .map_err(|error| error.to_string())
}

pub(super) struct RenderedUnit {
    pub bytes: Vec<u8>,
    pub arguments: Vec<String>,
    pub working_directory: String,
}

pub(super) struct UnitDefinition<'a> {
    pub unit: &'a SystemdUnitName,
    pub runtime: &'a Path,
    pub configuration: &'a ServiceConfiguration,
    /// The stage- and instance-namespaced data directory. The server derives
    /// the same directory itself from `NESSA_DATA_DIR`, the configured root.
    pub working_directory: &'a Path,
    pub home: &'a Path,
    pub agent_path: &'a SearchPath,
    pub fingerprint: &'a str,
    pub generation: &'a str,
}

pub(super) fn render(input: UnitDefinition<'_>) -> Result<RenderedUnit, String> {
    let UnitDefinition {
        unit,
        runtime,
        configuration,
        working_directory,
        home,
        agent_path,
        fingerprint,
        generation,
    } = input;
    let executable = runtime.join("nessa");
    let mut environment = vec![
        ("HOME", path(home)?),
        ("NESSA_STAGE", configuration.stage().to_owned()),
        ("NESSA_HOST", "127.0.0.1".into()),
        ("NESSA_PORT", configuration.port().to_string()),
        ("NESSA_DATA_DIR", path(configuration.data_root())?),
        ("NESSA_AGENT_PATH", agent_path.as_str().to_owned()),
        ("NESSA_RUNTIME_FINGERPRINT", fingerprint.to_owned()),
        ("NESSA_SERVICE_GENERATION", generation.to_owned()),
    ];
    if let Some(instance) = configuration.instance() {
        environment.push(("NESSA_INSTANCE", instance.to_owned()));
    }
    for (variable, directory) in configuration.agent_directories() {
        environment.push((*variable, path(directory)?));
    }
    let mut arguments = vec!["/usr/bin/env".to_owned(), "-i".to_owned()];
    arguments.extend(
        environment
            .into_iter()
            .map(|(key, value)| format!("{key}={value}")),
    );
    arguments.extend([
        path(&executable)?,
        "server".into(),
        "--desktop-runtime".into(),
        path(runtime)?,
    ]);
    let command = arguments
        .iter()
        .enumerate()
        .map(|(index, value)| {
            let escaped = quote(value)?;
            Ok(if index == 0 {
                format!(":{escaped}")
            } else {
                escaped
            })
        })
        .collect::<Result<Vec<_>, String>>()?
        .join(" ");
    let description = format!("Nessa gateway ({})", unit.as_str());
    let working_directory = path(working_directory)?;
    let rendered_working_directory = path_directive(&working_directory)?;
    let bytes = format!(
        "[Unit]\nDescription={description}\nAfter=network.target\n\n[Service]\nType=simple\nWorkingDirectory={}\nExecStart={command}\nRestart=on-failure\nRestartSec=5s\nTimeoutStopSec=30s\n\n[Install]\nWantedBy=default.target\n",
        rendered_working_directory,
    )
    .into_bytes();
    Ok(RenderedUnit {
        bytes,
        arguments,
        working_directory,
    })
}

/// What a canonical rendered definition says it runs.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct RenderedDeclaration {
    pub agent_path: SearchPath,
    pub fingerprint: String,
    pub generation: String,
    pub agent_directories: AgentDirectories,
}

pub(super) fn rendered_declaration(bytes: &[u8]) -> Result<RenderedDeclaration, String> {
    let text = std::str::from_utf8(bytes)
        .map_err(|_| "The systemd gateway definition is not UTF-8".to_string())?;
    let mut commands = text
        .lines()
        .filter_map(|line| line.strip_prefix("ExecStart="));
    let command = commands
        .next()
        .ok_or_else(|| "The systemd gateway definition has no ExecStart".to_string())?;
    if commands.next().is_some() {
        return Err("The systemd gateway definition has multiple ExecStart entries".into());
    }
    let arguments = parse_rendered_command(command)?;
    if arguments.first().map(String::as_str) != Some("/usr/bin/env")
        || arguments.get(1).map(String::as_str) != Some("-i")
    {
        return Err("The systemd gateway definition has an unexpected command".into());
    }
    let unique = |key: &str| {
        let prefix = format!("{key}=");
        let values = arguments
            .iter()
            .filter_map(|argument| argument.strip_prefix(&prefix))
            .collect::<Vec<_>>();
        match values.as_slice() {
            [value] => Ok((*value).to_owned()),
            _ => Err(format!(
                "The systemd gateway definition has no unique {key}"
            )),
        }
    };
    let mut agent_directories = AgentDirectories::new();
    for (variable, directory) in arguments.iter().filter_map(|argument| {
        let (name, value) = argument.split_once('=')?;
        Some((agent_directory_variable(name)?, value))
    }) {
        if agent_directories
            .insert(variable, PathBuf::from(directory))
            .is_some()
        {
            return Err(format!(
                "The systemd gateway definition has multiple {variable} entries"
            ));
        }
    }
    Ok(RenderedDeclaration {
        agent_path: SearchPath::parse(&unique("NESSA_AGENT_PATH")?)
            .map_err(|error| error.to_string())?,
        fingerprint: unique("NESSA_RUNTIME_FINGERPRINT")?,
        generation: unique("NESSA_SERVICE_GENERATION")?,
        agent_directories,
    })
}

fn parse_rendered_command(command: &str) -> Result<Vec<String>, String> {
    let bytes = command.as_bytes();
    let mut cursor = 0;
    let mut arguments = Vec::new();
    if bytes.first() == Some(&b':') {
        cursor += 1;
    }
    while cursor < bytes.len() {
        if bytes[cursor] != b'"' {
            return Err("The systemd gateway command is not canonically quoted".into());
        }
        cursor += 1;
        let mut value = Vec::new();
        while cursor < bytes.len() && bytes[cursor] != b'"' {
            match bytes[cursor] {
                b'\\' => {
                    cursor += 1;
                    let escaped = *bytes.get(cursor).ok_or_else(|| {
                        "The systemd gateway command has an incomplete escape".to_string()
                    })?;
                    value.push(match escaped {
                        b'n' => b'\n',
                        b'r' => b'\r',
                        b't' => b'\t',
                        b'\\' | b'"' => escaped,
                        _ => return Err("The systemd gateway command has an unknown escape".into()),
                    });
                }
                b'%' if bytes.get(cursor + 1) == Some(&b'%') => {
                    value.push(b'%');
                    cursor += 1;
                }
                byte => value.push(byte),
            }
            cursor += 1;
        }
        if bytes.get(cursor) != Some(&b'"') {
            return Err("The systemd gateway command has an unterminated value".into());
        }
        cursor += 1;
        arguments.push(
            String::from_utf8(value)
                .map_err(|_| "The systemd gateway command value is not UTF-8".to_string())?,
        );
        if cursor == bytes.len() {
            break;
        }
        if bytes[cursor] != b' ' {
            return Err("The systemd gateway command has unexpected separators".into());
        }
        cursor += 1;
    }
    Ok(arguments)
}

fn path(value: &Path) -> Result<String, String> {
    value
        .to_str()
        .map(str::to_owned)
        .ok_or_else(|| "A systemd gateway path is not UTF-8".into())
}

fn path_directive(value: &str) -> Result<String, String> {
    if !value.starts_with('/') {
        return Err("A systemd gateway path is not absolute".into());
    }
    if value.ends_with(char::is_whitespace) {
        return Err("A systemd gateway path has trailing whitespace".into());
    }
    let mut escaped = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            '%' => escaped.push_str("%%"),
            '\\' => return Err("A systemd gateway path contains backslash".into()),
            character if character.is_control() => {
                return Err(
                    "A systemd gateway path contains an unsupported control character".into(),
                )
            }
            character => escaped.push(character),
        }
    }
    Ok(escaped)
}

fn quote(value: &str) -> Result<String, String> {
    if value.contains('\0') {
        return Err("A systemd unit value contains NUL".into());
    }
    let mut escaped = String::with_capacity(value.len() + 2);
    escaped.push('"');
    for character in value.chars() {
        match character {
            '\\' => escaped.push_str("\\\\"),
            '"' => escaped.push_str("\\\""),
            '\n' => escaped.push_str("\\n"),
            '\r' => escaped.push_str("\\r"),
            '\t' => escaped.push_str("\\t"),
            '%' => escaped.push_str("%%"),
            character if character.is_control() => {
                return Err("A systemd unit value contains an unsupported control character".into())
            }
            character => escaped.push(character),
        }
    }
    escaped.push('"');
    Ok(escaped)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn installed_directories(bytes: &[u8]) -> Result<AgentDirectories, String> {
        rendered_declaration(bytes).map(|declaration| declaration.agent_directories)
    }

    fn configuration() -> ServiceConfiguration {
        ServiceConfiguration::new(
            "prod".into(),
            PathBuf::from("/data"),
            None,
            7420,
            AgentDirectories::new(),
        )
        .unwrap()
    }

    #[test]
    fn renders_no_shell_clean_environment_and_percent_escaping() {
        let unit = unit_name("prod", None).unwrap();
        let rendered = render(UnitDefinition {
            unit: &unit,
            runtime: Path::new("/runtime%one"),
            configuration: &configuration(),
            working_directory: Path::new("/data"),
            home: Path::new("/home/me"),
            agent_path: &SearchPath::parse("/usr/bin:/opt/tools").unwrap(),
            fingerprint: &"a".repeat(64),
            generation: &"b".repeat(64),
        })
        .unwrap();
        let text = String::from_utf8(rendered.bytes).unwrap();
        assert!(text.contains("ExecStart=:\"/usr/bin/env\" \"-i\""));
        assert!(text.contains("/runtime%%one/nessa"));
        assert!(text.contains("Description=Nessa gateway (nessa-gateway-prod.service)"));
        assert!(text.contains("WorkingDirectory=/data"));
        assert!(!text.contains("sh -c"));
        assert!(text.contains("WantedBy=default.target"));
        assert_eq!(rendered.arguments[0], "/usr/bin/env");
        assert_eq!(rendered.arguments[1], "-i");
        let executable = rendered
            .arguments
            .iter()
            .position(|argument| argument.ends_with("/nessa"))
            .unwrap();
        let keys: Vec<_> = rendered.arguments[2..executable]
            .iter()
            .map(|argument| argument.split_once('=').unwrap().0)
            .collect();
        assert_eq!(
            keys,
            [
                "HOME",
                "NESSA_STAGE",
                "NESSA_HOST",
                "NESSA_PORT",
                "NESSA_DATA_DIR",
                "NESSA_AGENT_PATH",
                "NESSA_RUNTIME_FINGERPRINT",
                "NESSA_SERVICE_GENERATION",
            ]
        );
    }

    #[test]
    fn agent_directories_round_trip_and_shell_variables_do_not() {
        let unit = unit_name("prod", None).unwrap();
        let directories = AgentDirectories::from([
            ("CLAUDE_CONFIG_DIR", PathBuf::from("/work/claude%dir")),
            ("CODEX_HOME", PathBuf::from("/work/codex home")),
        ]);
        let with_directory = ServiceConfiguration::new(
            "prod".into(),
            PathBuf::from("/data"),
            None,
            7420,
            directories.clone(),
        )
        .unwrap();
        let rendered = render(UnitDefinition {
            unit: &unit,
            runtime: Path::new("/runtime"),
            configuration: &with_directory,
            working_directory: Path::new("/data"),
            home: Path::new("/home/me"),
            agent_path: &SearchPath::parse("/usr/bin").unwrap(),
            fingerprint: &"a".repeat(64),
            generation: &"b".repeat(64),
        })
        .unwrap();
        assert_eq!(installed_directories(&rendered.bytes), Ok(directories));
        assert!(!String::from_utf8(rendered.bytes.clone())
            .unwrap()
            .contains("ANTHROPIC_API_KEY"));
        let without = render(UnitDefinition {
            unit: &unit,
            runtime: Path::new("/runtime"),
            configuration: &configuration(),
            working_directory: Path::new("/data"),
            home: Path::new("/home/me"),
            agent_path: &SearchPath::parse("/usr/bin").unwrap(),
            fingerprint: &"a".repeat(64),
            generation: &"b".repeat(64),
        })
        .unwrap();
        assert_eq!(
            installed_directories(&without.bytes),
            Ok(AgentDirectories::new())
        );
        assert!(installed_directories(b"not a unit").is_err());
    }

    #[cfg(feature = "fixture-agent")]
    #[test]
    fn spec_agent_002_fixture_service_variables() {
        let descriptor = nessa_types::agents::AgentId::FIXTURE.descriptor();
        let [variable] = descriptor.launch.inherited_environment else {
            panic!("the fixture agent inherits one directory variable");
        };
        assert_eq!(agent_directory_variable(variable), Some(*variable));
        let directories = AgentDirectories::from([(*variable, PathBuf::from("/work/fixture"))]);
        let rendered = render(UnitDefinition {
            unit: &unit_name("prod", None).unwrap(),
            runtime: Path::new("/runtime"),
            configuration: &ServiceConfiguration::new(
                "prod".into(),
                PathBuf::from("/data"),
                None,
                7420,
                directories.clone(),
            )
            .unwrap(),
            working_directory: Path::new("/data"),
            home: Path::new("/home/me"),
            agent_path: &SearchPath::parse("/usr/bin").unwrap(),
            fingerprint: &"a".repeat(64),
            generation: &"b".repeat(64),
        })
        .unwrap();
        assert!(rendered
            .arguments
            .contains(&format!("{variable}=/work/fixture")));
        assert_eq!(installed_directories(&rendered.bytes), Ok(directories));
    }

    #[test]
    fn installed_agent_directories_come_from_unique_environment_arguments() {
        let unit = unit_name("prod", None).unwrap();
        let configuration = configuration()
            .with_agent_directories(AgentDirectories::from([(
                "CLAUDE_CONFIG_DIR",
                PathBuf::from("/work/actual"),
            )]))
            .unwrap();
        let rendered = render(UnitDefinition {
            unit: &unit,
            runtime: Path::new("/runtime"),
            configuration: &configuration,
            working_directory: Path::new("/data"),
            home: Path::new("/home/me"),
            agent_path: &SearchPath::parse("/usr/bin:/opt/\"CLAUDE_CONFIG_DIR=fake").unwrap(),
            fingerprint: &"a".repeat(64),
            generation: &"b".repeat(64),
        })
        .unwrap();
        assert_eq!(
            installed_directories(&rendered.bytes),
            Ok(AgentDirectories::from([(
                "CLAUDE_CONFIG_DIR",
                PathBuf::from("/work/actual")
            )]))
        );
        let duplicate = String::from_utf8(rendered.bytes).unwrap().replace(
            "\"CLAUDE_CONFIG_DIR=/work/actual\"",
            "\"CLAUDE_CONFIG_DIR=/work/actual\" \"CLAUDE_CONFIG_DIR=/other\"",
        );
        assert!(installed_directories(duplicate.as_bytes()).is_err());
    }

    #[test]
    fn rejects_control_characters_before_publication() {
        assert!(quote("line\u{7}").is_err());
        assert_eq!(quote("100%"), Ok("\"100%%\"".into()));
        assert!(path_directive("relative").is_err());
        assert!(path_directive("/trailing ").is_err());
        assert!(path_directive("/back\\slash").is_err());
        assert_eq!(
            path_directive("/data with \"quotes\" and 100%").unwrap(),
            "/data with \"quotes\" and 100%%"
        );
    }

    #[test]
    fn recovers_the_declaration_only_from_the_canonical_rendered_command() {
        let unit = unit_name("prod", None).unwrap();
        let expected = SearchPath::parse("/usr/bin:/opt/with space:/percent%bin").unwrap();
        let rendered = render(UnitDefinition {
            unit: &unit,
            runtime: Path::new("/runtime"),
            configuration: &configuration(),
            working_directory: Path::new("/data"),
            home: Path::new("/home/me"),
            agent_path: &expected,
            fingerprint: &"a".repeat(64),
            generation: &"b".repeat(64),
        })
        .unwrap();
        assert_eq!(
            rendered_declaration(&rendered.bytes).unwrap(),
            RenderedDeclaration {
                agent_path: expected,
                fingerprint: "a".repeat(64),
                generation: "b".repeat(64),
                agent_directories: AgentDirectories::new(),
            }
        );

        let mut contradictory = rendered.bytes;
        contradictory.extend_from_slice(b"ExecStart=:\"/usr/bin/env\"\n");
        assert!(rendered_declaration(&contradictory).is_err());
    }

    #[test]
    fn server_data_root_is_the_configured_root_and_the_working_directory_is_namespaced() {
        let configuration = ServiceConfiguration::new(
            "dev".into(),
            PathBuf::from("/data"),
            Some("second".into()),
            7420,
            AgentDirectories::new(),
        )
        .unwrap();
        let unit = unit_name("dev", Some("second")).unwrap();
        let rendered = render(UnitDefinition {
            unit: &unit,
            runtime: Path::new("/runtime"),
            configuration: &configuration,
            working_directory: Path::new("/data/dev/instances/second"),
            home: Path::new("/home/me"),
            agent_path: &SearchPath::parse("/usr/bin").unwrap(),
            fingerprint: &"a".repeat(64),
            generation: &"b".repeat(64),
        })
        .unwrap();
        assert!(rendered
            .arguments
            .contains(&"NESSA_DATA_DIR=/data".to_owned()));
        assert_eq!(rendered.working_directory, "/data/dev/instances/second");
    }

    #[cfg(target_os = "linux")]
    fn verify_with_runtime_directory(
        mut verifier: std::process::Command,
        supplied: Option<&Path>,
        temporary_parent: &Path,
    ) -> std::io::Result<std::process::Output> {
        use std::{
            fs,
            os::unix::fs::{MetadataExt, PermissionsExt},
        };

        if let Some(path) = supplied.filter(|path| {
            path.is_absolute()
                && fs::metadata(path).is_ok_and(|metadata| {
                    metadata.is_dir()
                        && metadata.uid() == unsafe { libc::geteuid() }
                        && metadata.mode() & 0o7777 == 0o700
                })
        }) {
            return verifier.env("XDG_RUNTIME_DIR", path).output();
        }

        let runtime = tempfile::Builder::new()
            .prefix("systemd-runtime-")
            .permissions(fs::Permissions::from_mode(0o700))
            .tempdir_in(temporary_parent)?;
        fs::set_permissions(runtime.path(), fs::Permissions::from_mode(0o700))?;
        verifier.env("XDG_RUNTIME_DIR", runtime.path()).output()
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn verifier_preserves_a_usable_runtime_directory() {
        use std::{fs, os::unix::fs::PermissionsExt, process::Command};

        let supplied = tempfile::tempdir().unwrap();
        fs::set_permissions(supplied.path(), fs::Permissions::from_mode(0o700)).unwrap();
        let mut verifier = Command::new("/bin/sh");
        verifier
            .args(["-c", r#"test "$XDG_RUNTIME_DIR" = "$1""#, "sh"])
            .arg(supplied.path());
        let output =
            verify_with_runtime_directory(verifier, Some(supplied.path()), supplied.path())
                .unwrap();

        assert!(output.status.success());
        assert!(fs::read_dir(supplied.path()).unwrap().next().is_none());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn verifier_uses_and_cleans_a_private_runtime_directory() {
        use std::{fs, os::unix::fs::PermissionsExt, process::Command};

        let temporary = tempfile::tempdir().unwrap();
        let parent = temporary.path().canonicalize().unwrap();
        let unusable = tempfile::tempdir().unwrap();
        fs::set_permissions(unusable.path(), fs::Permissions::from_mode(0o755)).unwrap();
        let missing = parent.join("missing-runtime");
        let file = tempfile::NamedTempFile::new().unwrap();
        for supplied in [
            None,
            Some(unusable.path()),
            Some(&missing),
            Some(file.path()),
        ] {
            for exit in [0, 42] {
                let mut verifier = Command::new("/bin/sh");
                verifier
                    .args([
                        "-ec",
                        r#"test "$(stat -c '%a:%u' "$XDG_RUNTIME_DIR")" = "700:$(id -u)"
                           test "${XDG_RUNTIME_DIR%/*}" = "$1"
                           touch "$XDG_RUNTIME_DIR/probe"
                           exit "$2""#,
                        "sh",
                    ])
                    .arg(&parent)
                    .arg(exit.to_string());
                let output = verify_with_runtime_directory(verifier, supplied, &parent).unwrap();
                assert_eq!(output.status.code(), Some(exit));
                assert!(fs::read_dir(&parent).unwrap().next().is_none());
            }
        }

        let error = verify_with_runtime_directory(
            Command::new(parent.join("missing-verifier")),
            None,
            &parent,
        )
        .unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
        assert!(fs::read_dir(&parent).unwrap().next().is_none());
        assert_eq!(
            fs::metadata(unusable.path()).unwrap().permissions().mode() & 0o7777,
            0o755
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn systemd_analyze_accepts_the_rendered_user_unit() {
        use std::{env, fs, os::unix::fs::PermissionsExt, process::Command};

        let temporary = tempfile::tempdir().unwrap();
        let root = temporary.path().canonicalize().unwrap();
        let runtime = root.join("runtime with \"quotes\" and 100%");
        let data = root.join("data with \"quotes\" and 100%");
        fs::create_dir(&runtime).unwrap();
        fs::create_dir(&data).unwrap();
        let executable = runtime.join("nessa");
        fs::write(&executable, b"#!/bin/sh\nexit 0\n").unwrap();
        fs::set_permissions(&executable, fs::Permissions::from_mode(0o700)).unwrap();
        let unit = unit_name("prod", None).unwrap();
        let rendered = render(UnitDefinition {
            unit: &unit,
            runtime: &runtime,
            configuration: &ServiceConfiguration::new(
                "prod".into(),
                data.clone(),
                None,
                7420,
                AgentDirectories::new(),
            )
            .unwrap(),
            working_directory: &data,
            home: &root,
            agent_path: &SearchPath::parse("/usr/bin").unwrap(),
            fingerprint: &"a".repeat(64),
            generation: &"b".repeat(64),
        })
        .unwrap();
        let path = root.join(unit.as_str());
        fs::write(&path, rendered.bytes).unwrap();
        let supplied = env::var_os("XDG_RUNTIME_DIR");
        let mut verifier = Command::new("systemd-analyze");
        verifier.args(["--user", "verify"]).arg(&path);
        let output =
            verify_with_runtime_directory(verifier, supplied.as_deref().map(Path::new), &root)
                .expect("could not prepare and run systemd-analyze for the rendered user unit");
        assert!(
            output.status.success(),
            "systemd-analyze rejected the rendered unit: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}
