use super::{CloudAccount, CloudFailure};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use nessa_protocol::nessa_cloud::{
    encode_hex,
    tokens::{decode_phone_callback_bundle, verify_phone_token, PhoneCallbackBundleWire},
};
use url::Url;

/// The answer nessa-cloud sends when the person cancels the sign-in.
pub const ACCESS_DENIED: &str = "access_denied";

/// Where the browser opens a phone sign-in: nessa-cloud's `phone/enroll`
/// page for the phone key `phone_key`, carrying `state` back to
/// `redirect_uri`, optionally straight to one sign-in `provider`.
///
/// # Errors
/// [`CloudFailure::InvalidAnswer`] when `web_url` cannot hold the page.
pub fn enroll_address(
    web_url: &Url,
    phone_key: &str,
    state: &str,
    redirect_uri: &str,
    provider: Option<&str>,
) -> Result<Url, CloudFailure> {
    let mut address = web_url
        .join("phone/enroll")
        .map_err(|_| CloudFailure::InvalidAnswer)?;
    {
        let mut query = address.query_pairs_mut();
        query
            .append_pair("phone_key", phone_key)
            .append_pair("state", state)
            .append_pair("redirect_uri", redirect_uri);
        if let Some(provider) = provider {
            query.append_pair("provider", provider);
        }
    }
    Ok(address)
}

/// The callback bundle in the address the sign-in came back to, once its
/// `state` is this sign-in's.
///
/// # Errors
/// [`CloudFailure::Refused`] when the person cancelled
/// (`error=access_denied`), [`CloudFailure::InvalidAnswer`] for another
/// sign-in's state, another error, or a bundle that is not the exact wire
/// shape.
pub fn callback_bundle(
    redirected_to: &str,
    state: &str,
) -> Result<PhoneCallbackBundleWire, CloudFailure> {
    let address = Url::parse(redirected_to).map_err(|_| CloudFailure::InvalidAnswer)?;
    let value = |name: &str| {
        address
            .query_pairs()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.into_owned())
    };
    if value("state").as_deref() != Some(state) {
        return Err(CloudFailure::InvalidAnswer);
    }
    match value("error").as_deref() {
        Some(ACCESS_DENIED) => return Err(CloudFailure::Refused),
        Some(_) => return Err(CloudFailure::InvalidAnswer),
        None => {}
    }
    let encoded = value("bundle").ok_or(CloudFailure::InvalidAnswer)?;
    let bytes = URL_SAFE_NO_PAD
        .decode(encoded.trim_end_matches('='))
        .map_err(|_| CloudFailure::InvalidAnswer)?;
    decode_phone_callback_bundle(&bytes).map_err(|_| CloudFailure::InvalidAnswer)
}

/// The account a callback bundle signs this phone in to, once its phone
/// token verifies under the pinned `issuer`, names `phone_key`, and agrees
/// with the bundle on the user, plan and expiry.
///
/// # Errors
/// [`CloudFailure::InvalidAnswer`] when any of those fail,
/// [`CloudFailure::Expired`] when the token has expired at `now_s`.
pub fn admit(
    bundle: PhoneCallbackBundleWire,
    phone_key: &[u8; 32],
    issuer: &[u8; 32],
    now_s: u64,
) -> Result<CloudAccount, CloudFailure> {
    let claims =
        verify_phone_token(&bundle.phone_token, issuer).map_err(|_| CloudFailure::InvalidAnswer)?;
    if claims.phone_key != encode_hex(phone_key)
        || claims.user_id != bundle.user_id
        || claims.tier != bundle.tier
        || claims.exp != bundle.expires_at
    {
        return Err(CloudFailure::InvalidAnswer);
    }
    if claims.exp <= now_s {
        return Err(CloudFailure::Expired);
    }
    Ok(CloudAccount {
        user_id: claims.user_id,
        username: bundle.username,
        email: bundle.email,
        tier: claims.tier,
        expires_at_s: claims.exp,
        phone_token: bundle.phone_token,
    })
}
