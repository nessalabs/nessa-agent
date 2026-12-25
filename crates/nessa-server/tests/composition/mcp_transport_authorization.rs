use super::TransportAuthorization;
use nessa_mcp_authorization::application::{
    AuthorizationOwner, AuthorizationRecords, OAuthResponse, TokenMaterial,
};
use nessa_mcp_authorization::domain::{Phase, RefreshActivity, ServerAuth, TokenAvailability};
use nessa_mcp_authorization::infrastructure::{MemoryAuthorization, ScriptedCallback};
use nessa_sdk::mcp_servers::RemoteAuthorization;
use std::sync::Arc;
use uuid::Uuid;

const RESOURCE: &str = "https://mcp.example/mcp";
const TOKENS: &str = "https://as.example/token";

async fn signed_in(server: Uuid) -> (Arc<MemoryAuthorization>, TransportAuthorization) {
    let memory = Arc::new(MemoryAuthorization::new());
    let mut ready = ServerAuth::consent_needed(server, "docs", RESOURCE);
    ready.phase = Phase::Ready {
        availability: TokenAvailability::Usable,
        refresh: RefreshActivity::Idle,
        scope_required: false,
    };
    ready.generation = 1;
    ready.secret_present = true;
    ready.expires_at_ms = Some(100_000);
    ready.token_endpoint = Some(TOKENS.into());
    ready.client_id = Some("client".into());
    memory.store(&ready).await.unwrap();
    let secret = TokenMaterial {
        access_token: "access-1".into(),
        refresh_token: Some("refresh".into()),
        generation: 1,
    };
    memory.store_secret(server, &secret).await.unwrap();
    memory.set_resource(server, RESOURCE).await;
    for access in ["access-2", "access-3"] {
        let body =
            format!(r#"{{"access_token":"{access}","refresh_token":"refresh","expires_in":60}}"#);
        let answer = OAuthResponse {
            status: 200,
            body,
            www_authenticate: None,
        };
        memory.push_route(TOKENS, Ok(answer)).await;
    }
    let owner = AuthorizationOwner::new(
        memory.clone(),
        memory.clone(),
        memory.clone(),
        Arc::new(ScriptedCallback::pending()),
        memory.clone(),
        memory.clone(),
        memory.clone(),
        memory.clone(),
        true,
    );
    (memory, TransportAuthorization::new(Arc::new(owner)))
}

#[tokio::test]
async fn spec_mcpport_005_late_refusal() {
    let server = Uuid::from_u128(7);
    let (memory, transport) = signed_in(server).await;
    let first = transport.bearer(server).await.unwrap().unwrap();
    assert_eq!(first.generation(), 1);
    let refused = |sent| transport.rejected_sent(server, Some(sent), "Bearer");

    let second = refused(&first).await.unwrap().unwrap();
    assert_eq!(second.generation(), 2);
    let held = transport.bearer(server).await.unwrap().unwrap();
    assert_eq!(held.generation(), 2);

    let late = refused(&first).await.unwrap().unwrap();
    assert_eq!((late.generation(), late.token()), (2, "access-2"));
    assert_eq!(memory.posts().await.len(), 1);

    let third = refused(&second).await.unwrap().unwrap();
    assert_eq!(third.generation(), 3);
    assert_eq!(memory.posts().await.len(), 2);
}
