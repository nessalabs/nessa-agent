//! The page's call, as it arrives: JSON in the query of
//! `POST /.nessa/desktop`, read into a [`DesktopCall`] cut to its limits.

use serde::Deserialize;

use crate::domain::desktop::{
    CallRefusal, DesktopCall, NoticeRequest, Tag, TrayMenu, MAX_CALL_BYTES,
};

#[derive(Deserialize)]
#[serde(tag = "call", rename_all = "camelCase", deny_unknown_fields)]
enum Wire {
    Notify {
        tag: String,
        title: String,
        #[serde(default)]
        body: String,
    },
    Withdraw {
        tag: String,
    },
    SetTray {
        #[serde(default)]
        tooltip: String,
        items: Vec<WireItem>,
    },
    ClearTray,
    Granted,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireItem {
    id: String,
    label: String,
}

/// The call `bytes` holds, its text cut to what is shown.
///
/// # Errors
/// Refuses a call that is too large, malformed, or names a bad tag or items.
pub fn parse_call(bytes: &[u8]) -> Result<DesktopCall, CallRefusal> {
    if bytes.len() > MAX_CALL_BYTES {
        return Err(CallRefusal::TooLarge);
    }
    let wire: Wire = serde_json::from_slice(bytes).map_err(|_| CallRefusal::Malformed)?;
    Ok(match wire {
        Wire::Notify { tag, title, body } => {
            DesktopCall::Notify(NoticeRequest::new(Tag::new(tag)?, &title, &body)?)
        }
        Wire::Withdraw { tag } => DesktopCall::Withdraw(Tag::new(tag)?),
        Wire::SetTray { tooltip, items } => DesktopCall::SetTray(TrayMenu::new(
            &tooltip,
            items.into_iter().map(|item| (item.id, item.label)),
        )?),
        Wire::ClearTray => DesktopCall::ClearTray,
        Wire::Granted => DesktopCall::Granted,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::desktop::{MAX_TAG_BYTES, MAX_TITLE_CHARS, MAX_TRAY_ITEMS};

    #[test]
    fn a_notice_call_is_cut_to_what_is_shown() {
        let call = format!(
            r#"{{"call":"notify","tag":"t","title":"{}","body":"a\nb"}}"#,
            "é".repeat(500)
        );
        let DesktopCall::Notify(notice) = parse_call(call.as_bytes()).unwrap() else {
            panic!("not a notice");
        };
        assert_eq!(notice.title().chars().count(), MAX_TITLE_CHARS + 1);
        assert!(notice.title().ends_with('…'));
        assert_eq!(notice.body(), "a b");
    }

    #[test]
    fn bad_calls_are_refused() {
        let refused = |text: &str| parse_call(text.as_bytes()).unwrap_err();
        assert_eq!(refused("{"), CallRefusal::Malformed);
        assert_eq!(refused(r#"{"call":"launch"}"#), CallRefusal::Malformed);
        assert_eq!(
            refused(r#"{"call":"notify","tag":"t","title":"x","extra":1}"#),
            CallRefusal::Malformed
        );
        assert_eq!(
            refused(r#"{"call":"notify","tag":"t","title":"  "}"#),
            CallRefusal::Malformed
        );
        assert_eq!(
            refused(r#"{"call":"notify","tag":"","title":"x"}"#),
            CallRefusal::BadTag
        );
        let long = "x".repeat(MAX_TAG_BYTES + 1);
        assert_eq!(
            refused(&format!(r#"{{"call":"withdraw","tag":"{long}"}}"#)),
            CallRefusal::BadTag
        );
        assert_eq!(
            refused(
                r#"{"call":"setTray","items":[{"id":"a","label":"A"},{"id":"a","label":"B"}]}"#
            ),
            CallRefusal::BadItems
        );
        let many: Vec<String> = (0..=MAX_TRAY_ITEMS)
            .map(|n| format!(r#"{{"id":"i{n}","label":"L"}}"#))
            .collect();
        assert_eq!(
            refused(&format!(
                r#"{{"call":"setTray","items":[{}]}}"#,
                many.join(",")
            )),
            CallRefusal::BadItems
        );
        assert_eq!(
            refused(&" ".repeat(MAX_CALL_BYTES + 1)),
            CallRefusal::TooLarge
        );
    }

    #[test]
    fn tray_and_plain_calls_parse() {
        assert_eq!(
            parse_call(br#"{"call":"setTray","tooltip":"T","items":[{"id":"a","label":"Open"}]}"#),
            Ok(DesktopCall::SetTray(
                TrayMenu::new("T", [("a".to_owned(), "Open".to_owned())]).unwrap()
            ))
        );
        assert_eq!(
            parse_call(br#"{"call":"clearTray"}"#),
            Ok(DesktopCall::ClearTray)
        );
        assert_eq!(
            parse_call(br#"{"call":"granted"}"#),
            Ok(DesktopCall::Granted)
        );
    }
}
