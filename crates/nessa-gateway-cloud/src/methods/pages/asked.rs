use nessa_agent_ports::agent_execution::sessions::ArtifactId;
use nessa_builders::application::Place;
use nessa_cloud_contract::{AnyoneMay, PageOptions as Options, PageReach};
use nessa_contract_cloud::limits::MAX_CLOUD_REQUEST_ID_BYTES;
use nessa_contract_cloud::shapes::{PageAnyoneRole, PageFirst, PageOptions, PagePublishParams};
use nessa_product_values::shapes::{ArtifactPlace, PageAccess};
use nessa_product_values::MAX_WIRE_INTEGER;
use nessa_publish::{
    application::{ChangeAsk, Publish, PublishFirst, Want},
    domain::{is_name, is_note, Access},
};

use crate::methods::asked::{is_a_cursor, is_a_token};
use crate::methods::refusal::Refusal;

const MOST_VERSIONS: u64 = ArtifactId::MAX_VERSIONS as u64;
const ID_DIGITS: usize = 32;

fn valid<Value>(is_valid: bool, value: Value) -> Result<Value, Refusal> {
    if is_valid {
        Ok(value)
    } else {
        Err(Refusal::INVALID)
    }
}

fn is_id(text: &str, prefix: &str) -> bool {
    text.strip_prefix(prefix).is_some_and(|digits| {
        digits.len() == ID_DIGITS
            && digits
                .bytes()
                .all(|digit| matches!(digit, b'0'..=b'9' | b'a'..=b'f'))
    })
}

pub(super) fn page_id(page: &str) -> Result<&str, Refusal> {
    valid(is_id(page, "page_"), page)
}

pub(super) fn release_id(release: &str) -> Result<&str, Refusal> {
    valid(is_id(release, "release_"), release)
}

pub(super) fn artifact(artifact: &str) -> Result<&str, Refusal> {
    valid(ArtifactId::read(artifact).is_some(), artifact)
}

pub(super) fn cursor(cursor: &Option<String>) -> Result<Option<&str>, Refusal> {
    let cursor = cursor.as_deref();
    valid(is_a_cursor(cursor), cursor)
}

pub(super) fn request(request: String) -> Result<String, Refusal> {
    valid(
        (1..=MAX_CLOUD_REQUEST_ID_BYTES).contains(&request.len()),
        request,
    )
}

pub(super) fn change(change: u64) -> Result<u64, Refusal> {
    valid((1..=MAX_WIRE_INTEGER).contains(&change), change)
}

pub(super) fn ask(request_id: String, page: String, expected: u64) -> Result<ChangeAsk, Refusal> {
    page_id(&page)?;
    Ok(ChangeAsk {
        request: request(request_id)?,
        page,
        change: change(expected)?,
    })
}

pub(super) fn access(wanted: PageAccess, name: Option<String>) -> Result<Access, Refusal> {
    match (wanted, name) {
        (PageAccess::Private, None) => Ok(Access::Private),
        (PageAccess::Link, None) => Ok(Access::Link),
        (PageAccess::Public, Some(name)) => valid(is_name(&name), Access::Public { name }),
        _ => Err(Refusal::INVALID),
    }
}

fn first(first: PageFirst) -> Result<PublishFirst, Refusal> {
    Ok(PublishFirst {
        access: access(first.access, first.name)?,
        options: options(&first.options),
        together: first.together,
        anyone: first.anyone.map(anyone),
    })
}

pub(super) fn publish(params: PagePublishParams) -> Result<Publish, Refusal> {
    let want = match (params.first, params.page_id, params.expected_change) {
        (Some(wanted), None, None) => Want::First(first(wanted)?),
        (None, Some(page), Some(expected)) => {
            page_id(&page)?;
            Want::Again {
                page,
                change: change(expected)?,
            }
        }
        _ => return Err(Refusal::INVALID),
    };
    artifact(&params.artifact_id)?;
    let version = valid(
        (1..=MOST_VERSIONS).contains(&params.version),
        params.version,
    )?;
    Ok(Publish {
        request: request(params.request_id)?,
        artifact: params.artifact_id,
        version: u32::try_from(version).map_err(|_| Refusal::INVALID)?,
        note: valid(params.note.as_deref().is_none_or(is_note), params.note)?,
        want,
        shown: None,
    })
}

pub(super) fn options(options: &PageOptions) -> Options {
    Options {
        copies: options.copies,
        searchable: options.searchable,
    }
}

pub(super) fn anyone(anyone: PageAnyoneRole) -> AnyoneMay {
    match anyone {
        PageAnyoneRole::Edit => AnyoneMay::Edit,
        PageAnyoneRole::Comment => AnyoneMay::Comment,
        PageAnyoneRole::View => AnyoneMay::View,
    }
}

pub(super) fn known(fits: bool) -> Result<(), Refusal> {
    fits.then_some(()).ok_or(Refusal::INVALID)
}

pub(super) fn ids_fit(ids: &[&str]) -> Result<(), Refusal> {
    known(ids.iter().all(|id| is_a_token(id, 64)))
}

pub(super) fn version(number: u64) -> Result<u32, Refusal> {
    u32::try_from(number)
        .ok()
        .filter(|number| *number > 0)
        .ok_or(Refusal::INVALID)
}

pub(super) fn place(place: ArtifactPlace) -> Result<Place, Refusal> {
    known(place.folder_id.is_none() || place.channel_id.is_none())?;
    for id in [&place.folder_id, &place.channel_id].into_iter().flatten() {
        ids_fit(&[id])?;
    }
    Ok(Place {
        folder: place.folder_id,
        project: place.channel_id,
    })
}

pub(super) fn reach(access: PageAccess) -> PageReach {
    match access {
        PageAccess::Public => PageReach::Public,
        PageAccess::Link => PageReach::Link,
        PageAccess::Private => PageReach::Private,
    }
}

pub(super) fn email_fits(email: &str) -> bool {
    let plain = |part: &str, most: usize| {
        (1..=most).contains(&part.chars().count())
            && !part
                .chars()
                .any(|one| one.is_whitespace() || one.is_control() || one == '@')
    };
    email.len() <= 320
        && email
            .split_once('@')
            .is_some_and(|(name, host)| plain(name, 64) && plain(host, 255))
}
