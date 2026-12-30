//! Which files a call names, wherever it names them.
use nessa_agent_domain::agent_execution::tools::FileLocation;
use serde_json::{Map, Value};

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

/// Every file a call names: in its arguments, in a patch, in the call a sparse
/// Codex approval repeats, and in the locations the agent reported.
pub(crate) fn files_named(arguments_json: &str, locations: Option<&[FileLocation]>) -> NamedFiles {
    let parsed = serde_json::from_str::<Map<String, Value>>(arguments_json);
    let mut named = NamedFiles {
        files: Vec::new(),
        all: parsed.is_ok(),
    };
    for (key, value) in &parsed.unwrap_or_default() {
        match (key.as_str(), value) {
            ("changes", Value::Object(changes)) => {
                for (file, change) in changes {
                    named.file(file);
                    named.change(change);
                }
            }
            ("toolCall", Value::Object(call)) => named.repeated(call),
            ("metadata", _) => {}
            (key, value) => named.argument(key, value),
        }
    }
    for location in locations.unwrap_or_default() {
        named.file(location.path().as_str());
    }
    named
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

    fn repeated(&mut self, call: &Map<String, Value>) {
        let each = |key: &str| {
            call.get(key)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
        };
        for part in each("locations").chain(each("content")) {
            if let Some(file) = part.get("path").and_then(Value::as_str) {
                self.file(file);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_agent_domain::agent_execution::tools::FilePath;

    #[test]
    fn spec_lasting_002_reported_places_count_too() {
        let reported = ["/x/b.md", "/x/a.md"]
            .map(|file| FileLocation::new(FilePath::new(file).unwrap(), None));
        let named = files_named(r#"{"file_path":"/x/a.md"}"#, Some(&reported));
        assert_eq!(named.files, ["/x/a.md", "/x/b.md"]);
        assert!(named.all);
        assert!(!files_named("not json", Some(&reported)).all);
    }
}
