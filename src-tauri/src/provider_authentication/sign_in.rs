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

fn posix_absolute(path: &str) -> bool {
    path.starts_with('/')
}

pub fn checked(provider: Provider, command: &SignInCommand) -> Result<CheckedSignIn, LoginFailure> {
    let descriptor =
        nessa_types::agents::vendors::compiled(provider.0).ok_or(LoginFailure::InvalidCommand)?;
    let mut words = descriptor.terminal_sign_in.split_whitespace();
    let catalog_program = words.next().ok_or(LoginFailure::InvalidCommand)?;
    let expected: Vec<&str> = words.collect();
    let fits = posix_absolute(&command.program)
        && command
            .args
            .iter()
            .map(String::as_str)
            .eq(expected.iter().copied())
        && command.environment.iter().all(|variable| {
            descriptor.launch.account_home == Some(variable.name.as_str())
                && posix_absolute(&variable.value)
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
    // Resolve the executable strictly from the compiled vendor catalog (ADR 501)
    // rather than launching an arbitrary `/`-prefixed path supplied over IPC.
    line.push(posix_quoted(catalog_program));
    line.extend(expected.iter().map(|arg| posix_quoted(arg)));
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
