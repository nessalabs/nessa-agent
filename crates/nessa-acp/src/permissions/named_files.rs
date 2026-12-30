//! Which files a call names, wherever it names them.
use nessa_agent_domain::agent_execution::tools::{FileLocation, ToolKind};
use serde_json::{Map, Value};
use std::path::{Component, Path, PathBuf};

/// The files a call names, as it wrote them. A relative one is in the project.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct NamedFiles {
    pub(crate) files: Vec<String>,
    /// Whether every part of the call was understood, so that no other file
    /// can be hiding in it.
    pub(crate) whole: bool,
}

const FILE_KEYS: [&str; 4] = ["file_path", "filePath", "path", "notebook_path"];
const PATCHES: [&str; 5] = ["edit", "patch", "apply_patch", "delete", "move"];
const PATCH_THAT_NAMES_NO_FILE: [&str; 3] = ["type", "unified_diff", "content"];

/// The arguments of `tool` that name no file. A tool that is not here is not
/// understood, whatever its arguments are called.
fn beside_files(tool: &str) -> Option<&'static [&'static str]> {
    const REPLACED: [&str; 3] = ["old_string", "new_string", "replace_all"];
    Some(match tool {
        "read" | "view" | "read_file" | "notebookread" => &["offset", "limit", "pages", "cell_id"],
        "edit" | "multiedit" => &REPLACED,
        "write" | "write_file" => &["content"],
        "notebookedit" => &["cell_id", "cell_type", "edit_mode", "new_source"],
        "patch" | "apply_patch" | "delete" | "move" | "ls" => &[],
        "glob" => &["pattern"],
        "grep" => &[
            "pattern",
            "glob",
            "output_mode",
            "-A",
            "-B",
            "-C",
            "-i",
            "-n",
            "-o",
            "type",
            "context",
            "head_limit",
            "offset",
            "multiline",
        ],
        _ => return None,
    })
}

/// What a request's metadata says that names no file.
const METADATA_THAT_NAMES_NO_FILE: &str = "permission";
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
    pub(crate) kind: Option<ToolKind>,
    pub(crate) arguments_json: &'a str,
    pub(crate) locations: Option<&'a [FileLocation]>,
    pub(crate) metadata: Option<&'a Value>,
    /// The metadata key the agent describes the call itself under.
    pub(crate) own_metadata: Option<&'a str>,
}

/// Every file a request names: in its arguments, in a patch, in the call a
/// sparse Codex approval repeats, in the folder a search pattern starts from,
/// and in the locations the agent reported. A search that names no place is in
/// the project.
pub(crate) fn files_named(asked: &FilesAsked<'_>) -> NamedFiles {
    let parsed = serde_json::from_str::<Map<String, Value>>(asked.arguments_json);
    let tool = asked.tool.to_ascii_lowercase();
    let beside = beside_files(&tool);
    let mut named = NamedFiles {
        files: Vec::new(),
        whole: parsed.is_ok() && beside.is_some(),
    };
    let patches = PATCHES.contains(&tool.as_str());
    let arguments = parsed.unwrap_or_default();
    let from = arguments.get("path").and_then(Value::as_str);
    for (key, value) in &arguments {
        match (key.as_str(), value) {
            ("changes", Value::Object(changes)) if patches => {
                for (file, change) in changes {
                    named.file(file);
                    named.change(change);
                }
            }
            ("toolCall", Value::Object(call)) if patches => named.repeated(call),
            ("metadata", value) if patches => named.metadata(value, None),
            ("edits", Value::Array(edits)) if tool == "multiedit" => {
                for edit in edits {
                    named.edit(edit);
                }
            }
            ("pattern", Value::String(pattern)) if tool == "glob" => named.pattern(from, pattern),
            (key, value) => named.argument(key, value, beside.unwrap_or_default()),
        }
    }
    if let Some(metadata) = asked.metadata {
        named.metadata(metadata, asked.own_metadata);
    }
    for location in asked.locations.unwrap_or_default() {
        named.file(location.path().as_str());
    }
    let searches = ["glob", "grep", "ls", "search"].contains(&tool.as_str());
    if named.files.is_empty() && (searches || asked.kind == Some(ToolKind::Search)) {
        named.file(".");
    }
    named
}

impl NamedFiles {
    fn file(&mut self, file: &str) {
        if !self.files.iter().any(|known| known == file) {
            self.files.push(file.to_owned());
        }
    }

    fn argument(&mut self, key: &str, value: &Value, beside: &[&str]) {
        if FILE_KEYS.contains(&key) {
            self.path(value);
        } else {
            self.whole &= beside.contains(&key) && !value.is_object() && !value.is_array();
        }
    }

    fn edit(&mut self, edit: &Value) {
        let beside = beside_files("multiedit").unwrap_or_default();
        match edit {
            Value::Object(edit) => {
                for (key, value) in edit {
                    self.argument(key, value, beside);
                }
            }
            _ => self.whole = false,
        }
    }

    /// The folder a pattern starts in, `from` the call's own path. One that
    /// climbs out, or could match a folder by a wildcard, is not understood: that
    /// folder may be a link. `**` is taken to follow none.
    fn pattern(&mut self, from: Option<&str>, pattern: &str) {
        let odd = ["..", "~", "{/", ",/"];
        let wild = ["*", "?", "[", "{", "@(", "+(", "!(", "\\"];
        self.whole &= !odd.iter().any(|odd| pattern.contains(odd));
        let mut parts = Path::new(pattern).components().peekable();
        let mut literal = PathBuf::new();
        while let Some(part) = parts.next_if(|part| {
            let text = part.as_os_str().to_string_lossy();
            *part != Component::ParentDir && !wild.iter().any(|wild| text.contains(wild))
        }) {
            literal.push(part);
        }
        self.whole &= parts.skip_while(|part| part.as_os_str() == "**").count() <= 1;
        if literal.as_os_str().is_empty() {
            return;
        }
        if let Some(folder) = Path::new(from.unwrap_or(".")).join(literal).to_str() {
            self.file(folder);
        }
    }

    fn path(&mut self, value: &Value) {
        match value.as_str() {
            Some(file) => self.file(file),
            None => self.whole = false,
        }
    }

    fn change(&mut self, change: &Value) {
        let Value::Object(change) = change else {
            self.whole = false;
            return;
        };
        for (key, value) in change {
            match (key.as_str(), value) {
                ("move_path", Value::Null) => {}
                ("move_path", value) => self.path(value),
                (key, value) => self.argument(key, value, &PATCH_THAT_NAMES_NO_FILE),
            }
        }
    }

    fn metadata(&mut self, metadata: &Value, own: Option<&str>) {
        let Value::Object(metadata) = metadata else {
            self.whole &= metadata.is_null();
            return;
        };
        for (key, value) in metadata {
            match (key.as_str(), value) {
                ("params", Value::Object(params)) => {
                    self.whole &= params.iter().all(|(key, value)| {
                        value.is_null() || PARAMS_THAT_NAME_NO_FILE.contains(&key.as_str())
                    });
                }
                (key, value) => {
                    self.whole &=
                        value.is_null() || key == METADATA_THAT_NAMES_NO_FILE || own == Some(key);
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
                ("content", value) => self.whole &= value.is_null(),
                ("_meta", value) => self.metadata(value, None),
                (key, value) => self.beside_a_path(key, value),
            }
        }
    }

    fn part(&mut self, part: &Value) {
        let Value::Object(part) = part else {
            self.whole = false;
            return;
        };
        self.whole &= part.contains_key("path") || part.get("type") == Some(&"content".into());
        for (key, value) in part {
            match key.as_str() {
                "path" => self.path(value),
                key => self.beside_a_path(key, value),
            }
        }
    }

    fn beside_a_path(&mut self, key: &str, value: &Value) {
        let plain = key == "content" || !value.is_object() && !value.is_array();
        self.whole &= value.is_null() || plain && REPEATED_THAT_NAMES_NO_FILE.contains(&key);
    }
}

#[cfg(test)]
#[path = "../../tests/acp/permissions/named_files.rs"]
mod tests;
