//! Provider slot pages (#2283, P3): the `ui://` page a provider lists for a
//! named slot of an opened issue, and the only calls such a page may make.
//!
//! ```text
//! issue.slot ──▶ ProviderSlots::link ──▶ ::offers ──▶ ::page ──▶ slotInput, checked here
//! issue.slotCall ──▶ ::link ──▶ ::offers ──▶ ::comment | ::react (the gateway names the target)
//! ```
//!
//! The provider MCP client and the saved mirrors (P1) own every fact behind
//! [`ProviderSlots`]: which issue is whose mirror, its scope, handle, version
//! and `native`, which pages the provider lists, and how a write is sent once.
//! This module owns only what a slot may be given and may ask for: the one
//! input, built from the link and checked against the gateway's own copy of
//! the provider contract, and the two writes, aimed at the slot's own issue
//! whatever the page said. The window's side is
//! docs/state/services/desktop/workspace/provider-slot-view.md; admission is
//! docs/state/services/desktop/workspace/provider-slot.md.
use jsonschema::Validator;
use nessa_auth::domain::{Owner, PrincipalId};
use nessa_issues::domain::{IssueId, ProjectId};
use serde_json::{json, Value};
use std::{future::Future, pin::Pin};

/// The most bytes of HTML a slot page may be.
pub const MAX_PAGE_BYTES: usize = 1 << 20;

pub type SlotFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// A named place a provider fills with its own page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotName {
    /// The extras under an opened issue.
    IssueDetails,
}
impl SlotName {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::IssueDetails => "issue.details",
        }
    }
}

/// An issue that is a provider's mirror, as the saved mirror holds it now.
#[derive(Clone, Debug, PartialEq)]
pub struct SlotLink {
    pub registration: String,
    /// The grant the link is read under: the registration and the epoch of
    /// the owner's provider session. A page opened under one takes no call
    /// under another, so a grant that ended and came back does not revive it.
    pub grant: String,
    pub scope: String,
    pub handle: String,
    /// The provider's version of the item: the one a write says it acted on.
    pub version: String,
    /// The contract's `issue` value: shared fields, with comments from the
    /// live read (PROVIDER-023).
    pub content: Value,
    /// The provider's own extras, saved as sent.
    pub native: Value,
}

/// A slot page as its provider served it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlotPage {
    pub uri: String,
    pub html: String,
    pub prefers_border: Option<bool>,
}

/// What a reaction is on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReactionTarget {
    Issue,
    Comment(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommentOutcome {
    Applied {
        comment: String,
    },
    /// The reply was lost: the comment is never sent again.
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReactOutcome {
    Applied,
    /// Waits behind another write to the same target.
    Pending,
}

/// Why a slot step did not happen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotError {
    /// The provider, or its session, did not answer.
    Unavailable,
    /// The item is gone or not reachable for this person.
    Revoked,
    /// The provider refused the write.
    Denied,
    /// The saved mirrors could not be read.
    Store,
}

/// Who makes a write, for its audit: the person, through a slot page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlotWriter {
    pub principal: PrincipalId,
    pub slot: SlotName,
}

/// The saved mirrors and the provider MCP client, as slots use them (P1
/// implements this).
pub trait ProviderSlots: Send + Sync {
    /// The issue's provider link, when it is a provider's mirror.
    fn link<'a>(
        &'a self,
        owner: &'a Owner,
        project: &'a ProjectId,
        issue: &'a IssueId,
    ) -> SlotFuture<'a, Result<Option<SlotLink>, SlotError>>;
    /// Whether the link's provider lists a page for `slot` in its current
    /// session (`provider_describe`).
    fn offers<'a>(
        &'a self,
        link: &'a SlotLink,
        slot: SlotName,
    ) -> SlotFuture<'a, Result<bool, SlotError>>;
    /// The page the provider lists for `slot`, read with `resources/read`:
    /// `None` when it lists none. Its declared CSP is not kept: a slot page
    /// has no network.
    fn page<'a>(
        &'a self,
        link: &'a SlotLink,
        slot: SlotName,
    ) -> SlotFuture<'a, Result<Option<SlotPage>, SlotError>>;
    /// `provider_comment` for the link, through the writes dispatch: its
    /// intent minted once, its receipt kept before it is sent.
    fn comment<'a>(
        &'a self,
        link: &'a SlotLink,
        writer: &'a SlotWriter,
        body: String,
    ) -> SlotFuture<'a, Result<CommentOutcome, SlotError>>;
    /// `provider_react` for the link, as wanted state.
    fn react<'a>(
        &'a self,
        link: &'a SlotLink,
        writer: &'a SlotWriter,
        target: ReactionTarget,
        reaction: String,
        on: bool,
    ) -> SlotFuture<'a, Result<ReactOutcome, SlotError>>;
}

/// The page's one input: the contract's `slotInput`, checked against the
/// gateway's own copy of it. `None` when the link does not make a valid one,
/// which is the provider's fault and shows as no page.
pub fn slot_input(slot: SlotName, link: &SlotLink) -> Option<Value> {
    let input = json!({
        "slot": slot.as_str(),
        "scope": link.scope,
        "handle": link.handle,
        "version": link.version,
        "content": link.content,
        "native": link.native,
    });
    input_validator()?.is_valid(&input).then_some(input)
}

fn input_validator() -> Option<&'static Validator> {
    static VALIDATOR: std::sync::LazyLock<Option<Validator>> = std::sync::LazyLock::new(|| {
        let schema: Value =
            serde_json::from_str(include_str!("../../../../protocol/providers/mcp/v1.json"))
                .ok()?;
        let product: Value =
            serde_json::from_str(include_str!("../../../../protocol/product/v1.json")).ok()?;
        let id = product["$id"].as_str()?.to_owned();
        let registry = jsonschema::Registry::new()
            .add(&id, jsonschema::Resource::from_contents(product))
            .ok()?
            .prepare()
            .ok()?;
        let selected = json!({"$defs": schema["$defs"], "$ref": "#/$defs/slotInput"});
        jsonschema::options()
            .offline()
            .with_registry(&registry)
            .build(&selected)
            .ok()
    });
    VALIDATOR.as_ref()
}

#[cfg(test)]
#[path = "../../tests/providers/slots.rs"]
mod tests;
