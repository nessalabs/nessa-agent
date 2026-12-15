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
        let result = readable(&frame.to_string(), &id, &self.replies, false);
        let Some(current) = admission.await else {
            return false;
        };
        self.matches(&current)
            && current.context().credential_id() == session.context().credential_id()
            && matches!(result, Ok(Readable::LocalOnly))
    }
}
