use jsonschema::Validator;
use nessa_auth::domain::{Owner, PrincipalId};
use nessa_issues::domain::{IssueId, ProjectId};
use serde_json::{json, Value};
use std::{future::Future, pin::Pin};

pub const MAX_PAGE_BYTES: usize = 1 << 20;

pub type SlotFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotName {
    IssueDetails,
}
impl SlotName {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::IssueDetails => "issue.details",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SlotLink {
    pub registration: String,
    pub grant: String,
    pub scope: String,
    pub handle: String,
    pub version: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SlotPage {
    pub uri: String,
    pub html: String,
    pub prefers_border: Option<bool>,
    pub content: Value,
    pub native: Value,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReactionTarget {
    Issue,
    Comment(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommentOutcome {
    Applied { comment: String },
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReactOutcome {
    Applied,
    Pending,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotError {
    Unavailable,
    Revoked,
    Denied,
    Stale,
    Invalid,
    Closed,
    Store,
}

pub struct SlotWriter<'a> {
    pub principal: PrincipalId,
    pub slot: SlotName,
    pub shown: &'a (dyn Fn() -> bool + Sync),
}

pub trait ProviderSlots: Send + Sync {
    fn link<'a>(
        &'a self,
        owner: &'a Owner,
        project: &'a ProjectId,
        issue: &'a IssueId,
        source_version: u64,
    ) -> SlotFuture<'a, Result<Option<SlotLink>, SlotError>>;
    fn offers<'a>(
        &'a self,
        link: &'a SlotLink,
        slot: SlotName,
    ) -> SlotFuture<'a, Result<bool, SlotError>>;
    fn page<'a>(
        &'a self,
        link: &'a SlotLink,
        slot: SlotName,
    ) -> SlotFuture<'a, Result<Option<SlotPage>, SlotError>>;
    fn comment<'a>(
        &'a self,
        link: &'a SlotLink,
        writer: &'a SlotWriter<'a>,
        body: String,
    ) -> SlotFuture<'a, Result<CommentOutcome, SlotError>>;
    fn react<'a>(
        &'a self,
        link: &'a SlotLink,
        writer: &'a SlotWriter<'a>,
        target: ReactionTarget,
        reaction: String,
        on: bool,
    ) -> SlotFuture<'a, Result<ReactOutcome, SlotError>>;
}

pub fn slot_input(slot: SlotName, link: &SlotLink, page: &SlotPage) -> Option<Value> {
    let input = json!({
        "slot": slot.as_str(),
        "scope": link.scope,
        "handle": link.handle,
        "version": link.version,
        "content": page.content,
        "native": page.native,
    });
    input_validator()?.is_valid(&input).then_some(input)
}

fn input_validator() -> Option<&'static Validator> {
    static VALIDATOR: std::sync::LazyLock<Option<Validator>> = std::sync::LazyLock::new(|| {
        let schema: Value =
            serde_json::from_str(include_str!("../../../../protocol/providers/mcp/v1.json"))
                .ok()?;
        let product = nessa_product_values::schema::area_schema(
            "work",
            nessa_contract_work::schema::SCHEMA_JSON,
        );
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

pub fn fits_page(page: &Value) -> bool {
    static PAGE: std::sync::LazyLock<Option<Validator>> =
        std::sync::LazyLock::new(|| product_shape("IssueSlotPage"));
    PAGE.as_ref().is_some_and(|shape| shape.is_valid(page))
}

pub fn fits_call(params: &Value) -> bool {
    static CALL: std::sync::LazyLock<Option<Validator>> =
        std::sync::LazyLock::new(|| product_shape("IssuesCallSlotParams"));
    CALL.as_ref().is_some_and(|shape| shape.is_valid(params))
}

fn product_shape(name: &str) -> Option<Validator> {
    let product =
        nessa_product_values::schema::area_schema("work", nessa_contract_work::schema::SCHEMA_JSON);
    let selected = json!({"$defs": product["$defs"], "$ref": format!("#/$defs/{name}")});
    nessa_product_codecs::schema::compile(&selected).ok()
}

#[cfg(test)]
#[path = "../../tests/providers/slots.rs"]
mod tests;
