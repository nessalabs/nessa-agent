//! Which files a call names, wherever it names them.
use nessa_agent_domain::agent_execution::tools::FileLocation;
use serde_json::{Map, Value};
use std::path::{Component, Path, PathBuf};

/// The files a call names, as it wrote them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct NamedFiles {
    pub(crate) files: Vec<String>,
    /// Whether every part of the call was understood, so that no other file
    /// can be hiding in it.
    pub(crate) all: bool,
}

const FILE_KEYS: [&str; 4] = ["file_path", "filePath", "path", "notebook_path"];
/// Arguments of the file tools of Claude and Codex that name no file.
const KEYS_THAT_NAME_NO_FILE: [&str; 14] = [
    "offset",
    "limit",
    "pages",
    "old_string",
    "new_string",
    "replace_all",
    "edits",
    "content",
    "cell_id",
    "cell_type",
    "edit_mode",
    "new_source",
    "type",
    "unified_diff",
];

/// What a request's metadata says that names no file.
const METADATA_THAT_NAMES_NO_FILE: [&str; 2] = ["permission", "claudeCode"];
const PARAMS_THAT_NAME_NO_FILE: [&str; 6] = [
    "reason",
    "itemId",
    "threadId",
    "turnId",
    "approvalId",
    "startedAtMs",
];
/// What a repeated call, its places and its content say beside a path.
const REPEATED_THAT_NAMES_NO_FILE: [&str; 9] = [
    "toolCallId",
    "title",
    "kind",
    "status",
    "line",
    "type",
    "oldText",
    "newText",
    "content",
];

/// Everywhere a request can name a file.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct FilesAsked<'a> {
    pub(crate) tool: &'a str,
    pub(crate) arguments_json: &'a str,
    pub(crate) locations: Option<&'a [FileLocation]>,
    pub(crate) metadata: Option<&'a Value>,
}

/// Every file a request names: in its arguments, in a patch, in the call a
/// sparse Codex approval repeats, in the folder a search pattern starts from,
/// and in the locations the agent reported.
pub(crate) fn files_named(asked: &FilesAsked<'_>) -> NamedFiles {
    let parsed = serde_json::from_str::<Map<String, Value>>(asked.arguments_json);
    let mut named = NamedFiles {
        files: Vec::new(),
        all: parsed.is_ok(),
    };
    let arguments = parsed.unwrap_or_default();
    for (key, value) in &arguments {
        match (key.as_str(), value) {
            ("changes", Value::Object(changes)) => {
                for (file, change) in changes {
                    named.file(file);
                    named.change(change);
                }
            }
            ("toolCall", Value::Object(call)) => named.repeated(call),
            ("metadata", value) => named.metadata(value),
            (key, value) => named.argument(key, value),
        }
    }
    if asked.tool.eq_ignore_ascii_case("glob") {
        let pattern = arguments.get("pattern").and_then(Value::as_str);
        if let Some(folder) = pattern.and_then(folder_of_pattern) {
            named.file(&folder);
        }
    }
    if let Some(metadata) = asked.metadata {
        named.metadata(metadata);
    }
    for location in asked.locations.unwrap_or_default() {
        named.file(location.path().as_str());
    }
    named
}

/// The folder a pattern starts from, when it leaves the folder it is run in.
fn folder_of_pattern(pattern: &str) -> Option<String> {
    let path = Path::new(pattern);
    let leaves = path.has_root()
        || path
            .components()
            .any(|part| matches!(part, Component::ParentDir));
    let folder: PathBuf = path
        .components()
        .take_while(|part| {
            let part = part.as_os_str().to_string_lossy();
            !part.contains(['*', '?', '[', '{'])
        })
        .collect();
    leaves
        .then(|| folder.to_str().map(str::to_owned))?
        .filter(|folder| !folder.is_empty())
}

impl NamedFiles {
    fn file(&mut self, file: &str) {
        if !self.files.iter().any(|known| known == file) {
            self.files.push(file.to_owned());
        }
    }

    fn argument(&mut self, key: &str, value: &Value) {
        if FILE_KEYS.contains(&key) {
            self.path(value);
        } else {
            self.all &= KEYS_THAT_NAME_NO_FILE.contains(&key);
        }
    }

    fn path(&mut self, value: &Value) {
        match value.as_str() {
            Some(file) => self.file(file),
            None => self.all = false,
        }
    }

    fn change(&mut self, change: &Value) {
        let Value::Object(change) = change else {
            self.all = false;
            return;
        };
        for (key, value) in change {
            match (key.as_str(), value) {
                ("move_path", Value::Null) => {}
                ("move_path", value) => self.path(value),
                (key, value) => self.argument(key, value),
            }
        }
    }

    fn metadata(&mut self, metadata: &Value) {
        let Value::Object(metadata) = metadata else {
            self.all &= metadata.is_null();
            return;
        };
        for (key, value) in metadata {
            match (key.as_str(), value) {
                ("params", Value::Object(params)) => {
                    self.all &= params.iter().all(|(key, value)| {
                        value.is_null() || PARAMS_THAT_NAME_NO_FILE.contains(&key.as_str())
                    });
                }
                (key, value) => {
                    self.all &= value.is_null() || METADATA_THAT_NAMES_NO_FILE.contains(&key);
                }
            }
        }
    }

    fn repeated(&mut self, call: &Map<String, Value>) {
        for (key, value) in call {
            match (key.as_str(), value) {
                ("locations" | "content", Value::Array(parts)) => {
                    for part in parts {
                        self.part(part);
                    }
                }
                ("_meta", value) => self.metadata(value),
                (key, value) => self.beside_a_path(key, value),
            }
        }
    }

    fn part(&mut self, part: &Value) {
        let Value::Object(part) = part else {
            self.all = false;
            return;
        };
        self.all &= part.contains_key("path") || part.get("type") == Some(&"content".into());
        for (key, value) in part {
            match key.as_str() {
                "path" => self.path(value),
                key => self.beside_a_path(key, value),
            }
        }
    }

    fn beside_a_path(&mut self, key: &str, value: &Value) {
        self.all &= value.is_null() || REPEATED_THAT_NAMES_NO_FILE.contains(&key);
    }
}

#[cfg(test)]
#[path = "../../tests/acp/permissions/named_files.rs"]
mod tests;
