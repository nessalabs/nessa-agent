use super::CloudFailure;
use std::collections::HashMap;
use url::{form_urlencoded, Url};

const PAGE: &str = "device";
const ACCESS_DENIED: &str = "access_denied";

pub(crate) struct PageAnswer {
    pub(crate) state: String,
    pub(crate) answer: String,
}

/// The website's page where a person signs a device in.
///
/// # Errors
/// [`CloudFailure::InvalidAnswer`] when `web_url` cannot hold the page.
pub fn sign_in_page(web_url: &Url) -> Result<Url, CloudFailure> {
    web_url.join(PAGE).map_err(|_| CloudFailure::InvalidAnswer)
}

pub(crate) fn page_answer(
    came_back_to: &str,
    return_to: &Url,
    state: &str,
) -> Result<PageAnswer, CloudFailure> {
    let mut address = Url::parse(came_back_to).map_err(|_| CloudFailure::InvalidAnswer)?;
    let mut said: HashMap<String, String> = address
        .fragment()
        .map(|said| {
            form_urlencoded::parse(said.as_bytes())
                .into_owned()
                .collect()
        })
        .unwrap_or_default();
    address.set_fragment(None);
    if address != *return_to || said.get("state").map(String::as_str) != Some(state) {
        return Err(CloudFailure::InvalidAnswer);
    }
    match (said.remove("answer"), said.remove("error")) {
        (Some(answer), None) => Ok(PageAnswer {
            state: state.to_owned(),
            answer,
        }),
        (None, Some(error)) if error == ACCESS_DENIED => Err(CloudFailure::Refused),
        _ => Err(CloudFailure::InvalidAnswer),
    }
}
