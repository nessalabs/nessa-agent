use super::*;

impl Probe {
    pub(crate) async fn observe_local_handshake(
        &self,
        session: &AuthenticatedSession,
        classification: Option<&str>,
        admission: impl Future<Output = Option<AuthenticatedSession>>,
    ) -> bool {
        if !self.matches(session) {
            return false;
        }
        let id = Uuid::new_v4().to_string();
        let mut frame = json!({
            "v": 1, "direction":"reply", "id":id, "op":"open",
            "body":{"capabilities":["read","poll"]}
        });
        if let Some(value) = classification {
            frame["classification"] = json!(value);
        }
        let result = readable(&frame.to_string(), &id, self.replies, false);
        let Some(current) = admission.await else {
            return false;
        };
        self.matches(&current)
            && current.context().credential_id() == session.context().credential_id()
            && matches!(result, Ok(Readable::LocalOnly))
    }
}

#[test]
fn persistent_registration_uses_the_launched_executable() {
    let instance = Uuid::new_v4().to_string();
    let registration = |path: &str| {
        Probe::local(
            path.into(),
            "scope".into(),
            "organization".into(),
            "principal".into(),
            "/audit".into(),
            crate::core::local_programs::tests::supervised(),
        )
        .unwrap()
        .for_project("tracker".into(), "default")
        .unwrap()
        .persistent(&instance)
        .unwrap()
        .binding
        .unwrap()
        .registration
    };
    assert_eq!(registration("/first"), registration("/first"));
    assert_ne!(registration("/first"), registration("/second"));
}

#[test]
fn open_requires_read_and_separates_polling_from_writes() {
    let replies = validator("#/$defs/reply").unwrap();
    let id = Uuid::new_v4().to_string();
    for (caps, read, poll, write) in [
        (json!(["poll"]), false, false, false),
        (json!(["read"]), true, false, false),
        (json!(["read", "poll"]), true, true, false),
        (json!(["read", "writeBack"]), true, false, true),
    ] {
        let mut frame = json!({
            "v": 1, "direction":"reply", "id":id, "op":"open",
            "classification":"shareable", "body":{"capabilities":caps}
        });
        let accepts = |value: &Value, polling| {
            matches!(
                readable(&value.to_string(), &id, replies, polling),
                Ok(Readable::Shareable)
            )
        };
        assert_eq!(accepts(&frame, false), read);
        assert_eq!(accepts(&frame, true), poll);
        assert_eq!(
            capabilities(&frame["body"]).is_ok_and(|c| c.write_back),
            write
        );
        frame["classification"] = json!("localOnly");
        assert!(!accepts(&frame, false));
        frame["classification"] = Value::Null;
        assert!(!accepts(&frame, false));
    }
}
