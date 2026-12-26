use super::FolderCall;
use crate::domain::AwayError;
use nessa_contract_machines::shapes::{self, FolderCallAction as Action};
use nessa_conversation::application::FolderRequest;

pub(crate) fn sent(call: FolderCall) -> shapes::FolderCall {
    let empty = shapes::FolderCall {
        call_id: call.id,
        session_id: call.chat,
        action: Action::List,
        path: call.request.path().to_owned(),
        why: None,
        after: None,
        offset: None,
        version: None,
        content: None,
        old_text: None,
        new_text: None,
    };
    match call.request {
        FolderRequest::Ask { why, .. } => shapes::FolderCall {
            action: Action::Ask,
            why: Some(why),
            ..empty
        },
        FolderRequest::List { after, .. } => shapes::FolderCall { after, ..empty },
        FolderRequest::Read { offset, .. } => shapes::FolderCall {
            action: Action::Read,
            offset: Some(offset as u64),
            ..empty
        },
        FolderRequest::Write {
            content, version, ..
        } => shapes::FolderCall {
            action: Action::Write,
            content: Some(content),
            version,
            ..empty
        },
        FolderRequest::Edit {
            old, new, version, ..
        } => shapes::FolderCall {
            action: Action::Edit,
            old_text: Some(old),
            new_text: Some(new),
            version: Some(version),
            ..empty
        },
    }
}

pub(crate) fn heard(call: shapes::FolderCall) -> Result<FolderCall, AwayError> {
    let odd = || AwayError::Unreadable("a folder request that says too little".into());
    let path = call.path;
    let request = match call.action {
        Action::Ask => FolderRequest::Ask {
            path,
            why: call.why.ok_or_else(odd)?,
        },
        Action::List => FolderRequest::List {
            path,
            after: call.after,
        },
        Action::Read => FolderRequest::Read {
            path,
            offset: usize::try_from(call.offset.unwrap_or_default()).map_err(|_| odd())?,
        },
        Action::Write => FolderRequest::Write {
            path,
            content: call.content.ok_or_else(odd)?,
            version: call.version,
        },
        Action::Edit => FolderRequest::Edit {
            path,
            old: call.old_text.ok_or_else(odd)?,
            new: call.new_text.ok_or_else(odd)?,
            version: call.version.ok_or_else(odd)?,
        },
    };
    Ok(FolderCall {
        id: call.call_id,
        chat: call.session_id,
        request,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_conversation::application::MAX_FOLDER_WHY_CHARS;

    #[test]
    fn every_request_arrives_as_it_was_sent() {
        let path = || "~/notes".to_owned();
        let requests = [
            FolderRequest::Ask {
                path: path(),
                why: "to read".into(),
            },
            FolderRequest::List {
                path: path(),
                after: Some("a".into()),
            },
            FolderRequest::Read {
                path: path(),
                offset: 7,
            },
            FolderRequest::Write {
                path: path(),
                content: String::new(),
                version: None,
            },
            FolderRequest::Edit {
                path: path(),
                old: "a".into(),
                new: String::new(),
                version: "v".into(),
            },
        ];
        for request in requests {
            let call = FolderCall {
                id: "one".into(),
                chat: "chat".into(),
                request,
            };
            assert_eq!(heard(sent(call.clone())).unwrap(), call);
        }
        let mut short = sent(FolderCall {
            id: "one".into(),
            chat: "chat".into(),
            request: FolderRequest::Read {
                path: path(),
                offset: 0,
            },
        });
        short.action = Action::Edit;
        assert!(heard(short).is_err());
    }

    #[test]
    fn a_reason_in_any_language_fits_the_wire() {
        let product: serde_json::Value =
            serde_json::from_str(include_str!("../../../../../protocol/product/v1.json")).unwrap();
        for shape in ["FolderCall", "SessionFolderAsk"] {
            let why = &product["$defs"][shape]["properties"]["why"];
            let longest = MAX_FOLDER_WHY_CHARS as u64;
            assert_eq!(why["maxLength"].as_u64(), Some(longest));
            assert_eq!(why["x-utf8MaxBytes"].as_u64(), Some(longest * 4));
        }
    }
}
