use serde::Deserialize;

use super::{LoginFailure, Provider};

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct SignInVariable {
    pub name: String,
    pub value: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct SignInCommand {
    pub program: String,
    pub args: Vec<String>,
    pub environment: Vec<SignInVariable>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckedSignIn {
    line: String,
}

impl CheckedSignIn {
    #[cfg(any(target_os = "macos", test))]
    pub fn shell_line(&self) -> &str {
        &self.line
    }
}

const SHELL_SPECIFIC: [char; 2] = ['\\', '!'];

pub fn checked(provider: Provider, command: &SignInCommand) -> Result<CheckedSignIn, LoginFailure> {
    let descriptor = provider.0.descriptor();
    let mut words = descriptor.terminal_sign_in.split_whitespace();
    let name = words.next().ok_or(LoginFailure::InvalidCommand)?;
    let expected: Vec<&str> = words.collect();
    let program = std::path::Path::new(&command.program);
    let fits = program.is_absolute()
        && program.file_name().and_then(|file| file.to_str()) == Some(name)
        && command.args.iter().map(String::as_str).eq(expected)
        && command.environment.iter().all(|variable| {
            descriptor.launch.account_home == Some(variable.name.as_str())
                && std::path::Path::new(&variable.value).is_absolute()
        })
        && command.environment.len() <= 1;
    let printable = std::iter::once(&command.program)
        .chain(&command.args)
        .chain(command.environment.iter().map(|variable| &variable.value))
        .all(|word| {
            !word
                .chars()
                .any(|character| character.is_control() || SHELL_SPECIFIC.contains(&character))
        });
    if !(fits && printable) {
        return Err(LoginFailure::InvalidCommand);
    }
    let mut line = Vec::new();
    if !command.environment.is_empty() {
        line.push("env".to_owned());
        line.extend(
            command
                .environment
                .iter()
                .map(|variable| format!("{}={}", variable.name, posix_quoted(&variable.value))),
        );
    }
    line.push(posix_quoted(&command.program));
    line.extend(command.args.iter().map(|arg| posix_quoted(arg)));
    Ok(CheckedSignIn {
        line: line.join(" "),
    })
}

pub fn posix_quoted(word: &str) -> String {
    format!("'{}'", word.replace('\'', r"'\''"))
}

#[cfg(test)]
#[path = "../../tests/provider_authentication/sign_in.rs"]
mod tests;
