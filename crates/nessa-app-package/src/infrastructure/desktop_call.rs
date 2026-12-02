//! The page's call, as it arrives: JSON in the query of
//! `POST /.nessa/desktop`, read into a [`DesktopCall`] cut to its limits.

use std::collections::BTreeSet;

use serde::Deserialize;

use crate::domain::desktop::{
    checked_tag, clip, CallRefusal, DesktopCall, TrayItem, MAX_BODY_CHARS, MAX_CALL_BYTES,
    MAX_LABEL_CHARS, MAX_TITLE_CHARS, MAX_TOOLTIP_CHARS, MAX_TRAY_ITEMS,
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
            let title = clip(&title, MAX_TITLE_CHARS);
            if title.is_empty() {
                return Err(CallRefusal::Malformed);
            }
            DesktopCall::Notify {
                tag: checked_tag(tag)?,
                title,
                body: clip(&body, MAX_BODY_CHARS),
            }
        }
        Wire::Withdraw { tag } => DesktopCall::Withdraw {
            tag: checked_tag(tag)?,
        },
        Wire::SetTray { tooltip, items } => {
            if items.len() > MAX_TRAY_ITEMS {
                return Err(CallRefusal::BadItems);
            }
            let mut ids = BTreeSet::new();
            let mut checked = Vec::with_capacity(items.len());
            for item in items {
                let id = checked_tag(item.id)?;
                let label = clip(&item.label, MAX_LABEL_CHARS);
                if label.is_empty() || !ids.insert(id.clone()) {
                    return Err(CallRefusal::BadItems);
                }
                checked.push(TrayItem { id, label });
            }
            DesktopCall::SetTray {
                tooltip: clip(&tooltip, MAX_TOOLTIP_CHARS),
                items: checked,
            }
        }
        Wire::ClearTray => DesktopCall::ClearTray,
        Wire::Granted => DesktopCall::Granted,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::desktop::MAX_TAG_BYTES;

    #[test]
    fn a_notice_call_is_cut_to_what_is_shown() {
        let call = format!(
            r#"{{"call":"notify","tag":"t","title":"{}","body":"a\nb"}}"#,
            "é".repeat(500)
        );
        let DesktopCall::Notify { title, body, .. } = parse_call(call.as_bytes()).unwrap() else {
            panic!("not a notice");
        };
        assert_eq!(title.chars().count(), MAX_TITLE_CHARS + 1);
        assert!(title.ends_with('…'));
        assert_eq!(body, "a b");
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
            Ok(DesktopCall::SetTray {
                tooltip: "T".into(),
                items: vec![TrayItem {
                    id: "a".into(),
                    label: "Open".into()
                }]
            })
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
