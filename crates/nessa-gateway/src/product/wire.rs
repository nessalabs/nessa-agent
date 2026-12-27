use nessa_auth::application::session::AuthenticatedSession;

use nessa_product_values::{
    limits::PRODUCT_VERSION,
    shapes::{ConnectionReady, ProductGrant},
};

/// The ready frame for an authenticated session: what the gateway tells a
/// client about who it is, what it may do, and until when.
pub fn ready_frame(
    gateway_id: &str,
    build_version: &str,
    session: &AuthenticatedSession,
    grants: Vec<ProductGrant>,
    methods: Vec<String>,
) -> ConnectionReady {
    let context = session.context();
    ConnectionReady {
        version: PRODUCT_VERSION,
        gateway_id: gateway_id.to_owned(),
        build_version: build_version.to_owned(),
        principal_id: context.principal_id().as_str().to_owned(),
        organization_id: context.organization_id().as_str().to_owned(),
        membership_id: context.membership_id().as_str().to_owned(),
        credential_id: context.credential_id().as_str().to_owned(),
        audience_id: context.audience_id().as_str().to_owned(),
        expires_at_seconds: session.expires_at(),
        grants,
        complete: true,
        methods,
    }
}
