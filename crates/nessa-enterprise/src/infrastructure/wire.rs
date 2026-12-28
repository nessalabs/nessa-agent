use crate::application::{
    AdminChange, AdminPeoplePage, AdminPerson, AdminPersonOrg, Answer, Call, CheckedFrame,
    ErrorCode, FrameProof, SignedView, MAX_ADMIN_PEOPLE_PAGE, MAX_ADMIN_PEOPLE_QUERY_BYTES,
};
use crate::domain::{
    Acceptance, AdminSet, AuthorityAddress, AuthorityTlsRoots, Binding, ClientId, Digest,
    Directory, EnterpriseId, EnterpriseName, EnterpriseView, HeldMark, IdentitySource, InviteId,
    InviteRef, InviteToken, Issuer, JoiningPeople, JoiningPerson, Membership, MembershipSource,
    Milliseconds, OrgEntry, OrgKeys, OrgName, OrgPolicy, OrgPublication, OrgState, PersonId,
    ProviderRole, PublicationParts, Recovery, Revision, ShareSubject, Sharing, Standing, Subject,
    TeamEntry, TeamMembers, VerifiedEmail, ViewInvite, ViewOffer, ViewParts, ViewPerson,
    DIGEST_BYTES, MAX_AUTHORITY_TLS_ROOTS, MAX_ENTERPRISE_ADMINS, MAX_KEPT_ROTATIONS, MAX_NEEDS,
    MAX_PUBLISHED_PEOPLE, MAX_PUBLISHED_TEAMS, NONCE_BYTES, SIGNATURE_BYTES,
};
use crate::domain::{AuthorityRotation, SignedRotation};
use crate::infrastructure::caller_proof::request_digest;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use nessa_auth::domain::org_statement::MAX_STATEMENT_BYTES;
use nessa_auth::{domain::GroupId, domain::GroupName, domain::OrganizationId, domain::PersonName};
use nessa_auth_pairing::domain::pairing::DeviceKey;
use nessa_types::http_origin::HttpOrigin;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

const SCHEMA_JSON: &str = include_str!("../../../../protocol/enterprise/v1.json");

struct Shapes {
    request: jsonschema::Validator,
    response: jsonschema::Validator,
    invite_token: jsonschema::Validator,
}

fn shape(schema: &Value, def: &str) -> jsonschema::Validator {
    let root = serde_json::json!({
        "$ref": format!("#/$defs/{def}"),
        "$defs": schema["$defs"].clone(),
    });
    jsonschema::options()
        .offline()
        .build(&root)
        .expect("the enterprise schema compiles")
}

static SHAPES: LazyLock<Shapes> = LazyLock::new(|| {
    let schema: Value = serde_json::from_str(SCHEMA_JSON).expect("the enterprise schema is JSON");
    Shapes {
        request: shape(&schema, "Request"),
        response: shape(&schema, "Response"),
        invite_token: shape(&schema, "InviteTokenBody"),
    }
});

pub const MAX_REQUEST_ID_BYTES: usize = 64;
pub const MAX_SESSION_BYTES: usize = 8 * 1024;
pub const MAX_ORIGIN_BYTES: usize = 2048;
pub const MAX_PERSON_BINDINGS: usize = 16;
pub const MAX_MESSAGE_CHARS: usize = 1024;
pub const MAX_INVITE_TOKEN_BYTES: usize = 4 * 1024;
pub const INVITE_TOKEN_PREFIX: &str = "NESSA-INVITE-1.";

fn nullable<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(
    deserializer: D,
) -> Result<Option<T>, D::Error> {
    Option::<T>::deserialize(deserializer)
}

fn omittable<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(
    deserializer: D,
) -> Result<Option<T>, D::Error> {
    T::deserialize(deserializer).map(Some)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WireError(pub String);

fn malformed(what: impl std::fmt::Display) -> WireError {
    WireError(what.to_string())
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Request {
    pub id: String,
    pub frame: CheckedFrame,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Response {
    pub id: String,
    pub answer: Answer,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct WireBinding {
    issuer: String,
    client: String,
    subject: String,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum WireDirectory {
    Listed,
    Hidden,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum WireSharing {
    On,
    Off,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct WirePolicy {
    directory: WireDirectory,
    sharing_out: WireSharing,
    sharing_in: WireSharing,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
enum WireMembershipSource {
    TokenClaim,
    Roster,
    Feed,
    Listing,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct WireIdentity {
    issuer: String,
    client: String,
    membership: WireMembershipSource,
}

#[derive(Clone, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub(crate) enum WireSubject {
    Person { person: String },
    Team { organization: String, group: String },
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct WireTeam {
    group: String,
    name: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct WireTeamMembers {
    group: String,
    members: Vec<String>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct WirePublication {
    organization: String,
    revision: u64,
    #[serde(deserialize_with = "nullable")]
    policy: Option<WirePolicy>,
    members: Vec<String>,
    admins: Vec<String>,
    teams: Vec<WireTeam>,
    team_members: Vec<WireTeamMembers>,
    needs: Vec<WireSubject>,
    keys: Vec<String>,
    #[serde(deserialize_with = "nullable")]
    origin: Option<String>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct WireJoiningPerson {
    person: String,
    binding: WireBinding,
    standing: String,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct WireAcceptance {
    invite: String,
    enterprise: String,
    organization: String,
    current_enterprise: String,
    keys: Vec<String>,
    #[serde(deserialize_with = "nullable")]
    origin: Option<String>,
    people: Vec<WireJoiningPerson>,
    accepted_by: String,
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
enum WireAdminChange {
    #[serde(rename_all = "camelCase")]
    Invite {
        organization_name: String,
        expires_at_ms: u64,
    },
    WithdrawInvite {
        invite: String,
    },
    RemoveOrg {
        organization: String,
    },
    SetPolicy {
        policy: WirePolicy,
    },
    SetIdentity {
        identity: WireIdentity,
    },
    SetAdmins {
        admins: Vec<String>,
    },
    #[serde(rename_all = "camelCase")]
    Rename {
        person: String,
        display_name: String,
    },
    Suspend {
        person: String,
    },
    Restore {
        person: String,
    },
    Remove {
        person: String,
    },
    RecoverAdmin {
        organization: String,
        person: String,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ViewParams {
    organization: String,
    #[serde(default, deserialize_with = "omittable")]
    after: Option<WireHeldMark>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct WireHeldMark {
    enterprise: String,
    revision: u64,
    issued_at_ms: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PublishParams {
    publication: WirePublication,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct JoinParams {
    acceptance: WireAcceptance,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LeaveParams {
    organization: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct BindParams {
    binding: WireBinding,
    #[serde(default, deserialize_with = "omittable")]
    email: Option<String>,
    display_name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct OfferParams {
    subject: WireSubject,
    offer_revision: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct AdminParams {
    session: String,
    expected_revision: u64,
    change: WireAdminChange,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct AdminPeopleParams {
    person: String,
    query: Option<String>,
    after: Option<String>,
    standing: Option<String>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct WireAdminPersonOrg {
    organization: String,
    name: String,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct WireAdminPerson {
    person: String,
    name: String,
    #[serde(deserialize_with = "nullable")]
    email: Option<String>,
    standing: String,
    organizations: Vec<WireAdminPersonOrg>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct WirePerson {
    id: String,
    bindings: Vec<WireBinding>,
    #[serde(deserialize_with = "nullable")]
    email: Option<String>,
    display_name: String,
    standing: String,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "omittable"
    )]
    awaits_listing: Option<bool>,
    #[serde(deserialize_with = "nullable")]
    provider_role: Option<String>,
    changed_at: u64,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct WireOrgEntry {
    organization: String,
    name: String,
    keys: Vec<String>,
    #[serde(deserialize_with = "nullable")]
    origin: Option<String>,
    state: String,
    effective_policy: WirePolicy,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct WireMembership {
    person: String,
    organization: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct WireViewTeam {
    organization: String,
    group: String,
    name: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct WireViewTeamMembers {
    organization: String,
    group: String,
    members: Vec<String>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct WireViewOffer {
    resource_org: String,
    subject: WireSubject,
    offer_revision: u64,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct WireRecovery {
    organization: String,
    person: String,
    at_revision: u64,
    requested_by: String,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct WireViewInvite {
    invite: String,
    organization_name: String,
    issued_by: Option<String>,
    expires_at_ms: u64,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct WireInviteAuthority {
    origin: String,
    tls_root_sha256: String,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct WireInviteTokenBody {
    v: u64,
    enterprise: String,
    enterprise_name: String,
    invite: String,
    organization_name: String,
    expires_at_ms: u64,
    issued_at_ms: u64,
    authority: WireInviteAuthority,
    view_key: String,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct WireView {
    enterprise: String,
    name: String,
    of_one: bool,
    organization: String,
    revision: u64,
    issued_at_ms: u64,
    max_age_ms: u64,
    identity: WireIdentity,
    directory_caught_up: bool,
    policy: WirePolicy,
    orgs: Vec<WireOrgEntry>,
    people: Vec<WirePerson>,
    memberships: Vec<WireMembership>,
    carried: Vec<String>,
    admins: Vec<String>,
    teams: Vec<WireViewTeam>,
    team_members: Vec<WireViewTeamMembers>,
    offers: Vec<WireViewOffer>,
    #[serde(deserialize_with = "nullable")]
    recovery: Option<WireRecovery>,
    authority_tls_roots: Vec<String>,
    invites: Vec<WireViewInvite>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct WireRotation {
    from: String,
    to: String,
    signature: String,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
enum WireResult {
    View {
        view: Box<WireView>,
        signature: String,
        rotations: Vec<WireRotation>,
    },
    NotModified {},
    Committed {
        revision: u64,
    },
    Invited {
        revision: u64,
        invite: String,
        token: String,
    },
    Unchanged {},
    Bound {
        person: String,
        revision: u64,
    },
    People {
        people: Vec<WireAdminPerson>,
        #[serde(deserialize_with = "nullable")]
        after: Option<String>,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireErrorBody {
    code: String,
    message: String,
}

fn value<T: DeserializeOwned>(value: Value) -> Result<T, WireError> {
    serde_json::from_value(value).map_err(malformed)
}

pub(crate) fn domain<T, E: std::fmt::Debug>(result: Result<T, E>) -> Result<T, WireError> {
    result.map_err(|error| malformed(format!("{error:?}")))
}

pub(crate) fn binding(wire: WireBinding) -> Result<Binding, WireError> {
    Ok(Binding {
        issuer: domain(Issuer::new(wire.issuer))?,
        client: domain(ClientId::new(wire.client))?,
        subject: domain(Subject::new(wire.subject))?,
    })
}

pub(crate) fn wire_binding(binding: &Binding) -> WireBinding {
    WireBinding {
        issuer: binding.issuer.as_str().to_owned(),
        client: binding.client.as_str().to_owned(),
        subject: binding.subject.as_str().to_owned(),
    }
}

pub(crate) fn policy(wire: &WirePolicy) -> OrgPolicy {
    let sharing = |value: WireSharing| match value {
        WireSharing::On => Sharing::On,
        WireSharing::Off => Sharing::Off,
    };
    OrgPolicy {
        directory: match wire.directory {
            WireDirectory::Listed => Directory::Listed,
            WireDirectory::Hidden => Directory::Hidden,
        },
        sharing_out: sharing(wire.sharing_out),
        sharing_in: sharing(wire.sharing_in),
    }
}

pub(crate) fn wire_policy(policy: OrgPolicy) -> WirePolicy {
    let sharing = |value: Sharing| match value {
        Sharing::On => WireSharing::On,
        Sharing::Off => WireSharing::Off,
    };
    WirePolicy {
        directory: match policy.directory {
            Directory::Listed => WireDirectory::Listed,
            Directory::Hidden => WireDirectory::Hidden,
        },
        sharing_out: sharing(policy.sharing_out),
        sharing_in: sharing(policy.sharing_in),
    }
}

pub(crate) fn identity(wire: WireIdentity) -> Result<IdentitySource, WireError> {
    Ok(IdentitySource {
        issuer: domain(Issuer::new(wire.issuer))?,
        client: domain(ClientId::new(wire.client))?,
        membership: match wire.membership {
            WireMembershipSource::TokenClaim => MembershipSource::TokenClaim,
            WireMembershipSource::Roster => MembershipSource::Roster,
            WireMembershipSource::Feed => MembershipSource::Feed,
            WireMembershipSource::Listing => MembershipSource::Listing,
        },
    })
}

pub(crate) fn wire_identity(identity: &IdentitySource) -> WireIdentity {
    WireIdentity {
        issuer: identity.issuer.as_str().to_owned(),
        client: identity.client.as_str().to_owned(),
        membership: match identity.membership {
            MembershipSource::TokenClaim => WireMembershipSource::TokenClaim,
            MembershipSource::Roster => WireMembershipSource::Roster,
            MembershipSource::Feed => WireMembershipSource::Feed,
            MembershipSource::Listing => WireMembershipSource::Listing,
        },
    }
}

pub(crate) fn person_id(text: String) -> Result<PersonId, WireError> {
    domain(PersonId::new(text))
}

pub(crate) fn organization(text: String) -> Result<OrganizationId, WireError> {
    domain(OrganizationId::new(text))
}

pub(crate) fn subject(wire: WireSubject) -> Result<ShareSubject, WireError> {
    Ok(match wire {
        WireSubject::Person { person } => ShareSubject::Person(person_id(person)?),
        WireSubject::Team {
            organization: team_org,
            group,
        } => ShareSubject::Team {
            organization: organization(team_org)?,
            group: domain(GroupId::new(group))?,
        },
    })
}

pub(crate) fn wire_subject(subject: &ShareSubject) -> WireSubject {
    match subject {
        ShareSubject::Person(person) => WireSubject::Person {
            person: person.as_str().to_owned(),
        },
        ShareSubject::Team {
            organization,
            group,
        } => WireSubject::Team {
            organization: organization.as_str().to_owned(),
            group: group.as_str().to_owned(),
        },
    }
}

fn decode_bytes<const N: usize>(text: &str, what: &str) -> Result<[u8; N], WireError> {
    let bytes = URL_SAFE_NO_PAD
        .decode(text)
        .map_err(|error| malformed(format!("{what}: {error}")))?;
    bytes
        .try_into()
        .map_err(|_| malformed(format!("{what}: must be {N} bytes")))
}

pub(crate) fn encode_bytes(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

pub(crate) fn org_keys(keys: Vec<String>) -> Result<OrgKeys, WireError> {
    let keys = keys
        .iter()
        .map(|text| decode_bytes::<{ DeviceKey::LENGTH }>(text, "key").map(DeviceKey::new))
        .collect::<Result<Vec<_>, _>>()?;
    domain(OrgKeys::new(keys))
}

fn wire_rotation(signed: &SignedRotation) -> WireRotation {
    WireRotation {
        from: encode_bytes(signed.rotation.from.bytes()),
        to: encode_bytes(signed.rotation.to.bytes()),
        signature: encode_bytes(&signed.signature),
    }
}

pub(crate) fn device_key(text: &str, what: &str) -> Result<DeviceKey, WireError> {
    decode_bytes::<{ DeviceKey::LENGTH }>(text, what).map(DeviceKey::new)
}

fn signed_rotations(rotations: Vec<WireRotation>) -> Result<Vec<SignedRotation>, WireError> {
    if rotations.len() > MAX_KEPT_ROTATIONS {
        return Err(malformed(format!(
            "rotations: at most {MAX_KEPT_ROTATIONS}"
        )));
    }
    rotations
        .into_iter()
        .map(|wire| {
            Ok(SignedRotation {
                rotation: AuthorityRotation {
                    from: device_key(&wire.from, "from")?,
                    to: device_key(&wire.to, "to")?,
                },
                signature: decode_bytes::<SIGNATURE_BYTES>(&wire.signature, "signature")?,
            })
        })
        .collect()
}

pub fn canonical(value: &Value) -> Vec<u8> {
    let mut bytes = Vec::new();
    write_canonical(value, &mut bytes);
    bytes
}

fn write_canonical(value: &Value, bytes: &mut Vec<u8>) {
    match value {
        Value::Object(object) => {
            let mut keys: Vec<&String> = object.keys().collect();
            keys.sort();
            bytes.push(b'{');
            for (index, key) in keys.into_iter().enumerate() {
                if index > 0 {
                    bytes.push(b',');
                }
                write_canonical(&Value::String(key.clone()), bytes);
                bytes.push(b':');
                write_canonical(&object[key], bytes);
            }
            bytes.push(b'}');
        }
        Value::Array(items) => {
            bytes.push(b'[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    bytes.push(b',');
                }
                write_canonical(item, bytes);
            }
            bytes.push(b']');
        }
        scalar => bytes.extend(
            serde_json::to_vec(scalar)
                .unwrap_or_else(|error| unreachable!("a JSON scalar encodes: {error}")),
        ),
    }
}

pub fn view_bytes(view: &EnterpriseView) -> Vec<u8> {
    canonical(
        &serde_json::to_value(wire_view(view))
            .unwrap_or_else(|error| unreachable!("a view always encodes: {error}")),
    )
}

pub fn rotation_bytes(from: &DeviceKey, to: &DeviceKey) -> Vec<u8> {
    canonical(&serde_json::json!({
        "from": encode_bytes(from.bytes()),
        "to": encode_bytes(to.bytes()),
    }))
}

pub(crate) fn wire_keys(keys: &OrgKeys) -> Vec<String> {
    keys.keys()
        .iter()
        .map(|key| encode_bytes(key.bytes()))
        .collect()
}

pub(crate) fn origin(text: Option<String>) -> Result<Option<HttpOrigin>, WireError> {
    text.map(|text| {
        if text.len() > MAX_ORIGIN_BYTES {
            return Err(malformed("origin"));
        }
        HttpOrigin::parse(&text).ok_or_else(|| malformed("origin"))
    })
    .transpose()
}

pub(crate) fn instant(value: u64) -> Result<Milliseconds, WireError> {
    Milliseconds::new(value).map_err(|_| malformed("milliseconds"))
}

pub(crate) fn milliseconds(value: u64) -> Result<u64, WireError> {
    instant(value).map(Milliseconds::get)
}

fn unique<T: Ord>(
    items: impl ExactSizeIterator<Item = Result<T, WireError>>,
    max: usize,
    field: &str,
) -> Result<BTreeSet<T>, WireError> {
    if items.len() > max {
        return Err(malformed(format!("{field}: too many")));
    }
    let mut seen = BTreeSet::new();
    for item in items {
        if !seen.insert(item?) {
            return Err(malformed(format!("{field}: duplicate")));
        }
    }
    Ok(seen)
}

fn distinct<T, K: Ord>(items: &[T], key: impl Fn(&T) -> K, field: &str) -> Result<(), WireError> {
    let mut seen = BTreeSet::new();
    if items.iter().all(|item| seen.insert(key(item))) {
        Ok(())
    } else {
        Err(malformed(format!("{field}: duplicate")))
    }
}

fn held_mark(wire: WireHeldMark) -> Result<HeldMark, WireError> {
    Ok(HeldMark {
        enterprise: domain(EnterpriseId::new(wire.enterprise))?,
        revision: revision(wire.revision)?,
        issued_at_ms: milliseconds(wire.issued_at_ms)?,
    })
}

pub(crate) fn revision(value: u64) -> Result<Revision, WireError> {
    domain(Revision::new(value))
}

pub(crate) fn counter(value: u64) -> Result<u64, WireError> {
    revision(value).map(Revision::get)
}

pub(crate) fn people(
    texts: Vec<String>,
    max: usize,
    field: &str,
) -> Result<BTreeSet<PersonId>, WireError> {
    unique(texts.into_iter().map(person_id), max, field)
}

pub(crate) fn publication(wire: WirePublication) -> Result<OrgPublication, WireError> {
    if wire.teams.len() > MAX_PUBLISHED_TEAMS || wire.team_members.len() > MAX_PUBLISHED_TEAMS {
        return Err(malformed("teams: too many"));
    }
    let mut teams = BTreeMap::new();
    for team in wire.teams {
        let group = domain(GroupId::new(team.group))?;
        if teams
            .insert(group, domain(GroupName::new(team.name))?)
            .is_some()
        {
            return Err(malformed("teams: duplicate"));
        }
    }
    let mut team_members = BTreeMap::new();
    for team in wire.team_members {
        let group = domain(GroupId::new(team.group))?;
        let members = people(team.members, MAX_PUBLISHED_PEOPLE, "teamMembers")?;
        if team_members.insert(group, members).is_some() {
            return Err(malformed("teamMembers: duplicate"));
        }
    }
    domain(OrgPublication::new(PublicationParts {
        organization: organization(wire.organization)?,
        revision: counter(wire.revision)?,
        policy: wire.policy.as_ref().map(policy),
        members: people(wire.members, MAX_PUBLISHED_PEOPLE, "members")?,
        admins: people(wire.admins, MAX_PUBLISHED_PEOPLE, "admins")?,
        teams,
        team_members,
        needs: unique(wire.needs.into_iter().map(subject), MAX_NEEDS, "needs")?,
        keys: org_keys(wire.keys)?,
        origin: origin(wire.origin)?,
    }))
}

pub(crate) fn wire_publication(publication: &OrgPublication) -> WirePublication {
    let people = |set: &BTreeSet<PersonId>| {
        set.iter()
            .map(|person| person.as_str().to_owned())
            .collect()
    };
    WirePublication {
        organization: publication.organization().as_str().to_owned(),
        revision: publication.revision(),
        policy: publication.policy().map(wire_policy),
        members: people(publication.members()),
        admins: people(publication.admins()),
        teams: publication
            .teams()
            .iter()
            .map(|(group, name)| WireTeam {
                group: group.as_str().to_owned(),
                name: name.as_str().to_owned(),
            })
            .collect(),
        team_members: publication
            .team_members()
            .iter()
            .map(|(group, members)| WireTeamMembers {
                group: group.as_str().to_owned(),
                members: people(members),
            })
            .collect(),
        needs: publication.needs().iter().map(wire_subject).collect(),
        keys: wire_keys(publication.keys()),
        origin: publication
            .origin()
            .map(|origin| origin.as_str().to_owned()),
    }
}

pub(crate) struct AcceptanceParts {
    pub(crate) invite: String,
    pub(crate) enterprise: String,
    pub(crate) organization: String,
    pub(crate) current_enterprise: String,
    pub(crate) keys: Vec<String>,
    pub(crate) origin: Option<String>,
    pub(crate) people: Vec<WireJoiningPerson>,
    pub(crate) accepted_by: String,
}

pub(crate) fn acceptance_of(parts: AcceptanceParts) -> Result<Acceptance, WireError> {
    let people = domain(JoiningPeople::new(
        parts
            .people
            .into_iter()
            .map(|joining| {
                Ok(JoiningPerson {
                    person: person_id(joining.person)?,
                    binding: binding(joining.binding)?,
                    standing: parse_enum(&Standing::ALL, &joining.standing, Standing::as_str)?,
                })
            })
            .collect::<Result<_, WireError>>()?,
    ))?;
    Ok(Acceptance {
        invite: domain(InviteId::new(parts.invite))?,
        enterprise: domain(EnterpriseId::new(parts.enterprise))?,
        organization: organization(parts.organization)?,
        current_enterprise: domain(EnterpriseId::new(parts.current_enterprise))?,
        keys: org_keys(parts.keys)?,
        origin: origin(parts.origin)?,
        people,
        accepted_by: person_id(parts.accepted_by)?,
    })
}

pub(crate) fn wire_joining(acceptance: &Acceptance) -> Vec<WireJoiningPerson> {
    acceptance
        .people
        .iter()
        .map(|joining| WireJoiningPerson {
            person: joining.person.as_str().to_owned(),
            binding: wire_binding(&joining.binding),
            standing: joining.standing.as_str().to_owned(),
        })
        .collect()
}

fn acceptance(wire: WireAcceptance) -> Result<Acceptance, WireError> {
    acceptance_of(AcceptanceParts {
        invite: wire.invite,
        enterprise: wire.enterprise,
        organization: wire.organization,
        current_enterprise: wire.current_enterprise,
        keys: wire.keys,
        origin: wire.origin,
        people: wire.people,
        accepted_by: wire.accepted_by,
    })
}

fn wire_admin_change(change: &AdminChange) -> WireAdminChange {
    match change {
        AdminChange::Invite {
            organization_name,
            expires_at_ms,
        } => WireAdminChange::Invite {
            organization_name: organization_name.as_str().to_owned(),
            expires_at_ms: expires_at_ms.get(),
        },
        AdminChange::WithdrawInvite { invite } => WireAdminChange::WithdrawInvite {
            invite: invite.as_str().to_owned(),
        },
        AdminChange::RemoveOrg { organization } => WireAdminChange::RemoveOrg {
            organization: organization.as_str().to_owned(),
        },
        AdminChange::SetPolicy { policy } => WireAdminChange::SetPolicy {
            policy: wire_policy(*policy),
        },
        AdminChange::SetIdentity { identity } => WireAdminChange::SetIdentity {
            identity: wire_identity(identity),
        },
        AdminChange::SetAdmins { admins } => WireAdminChange::SetAdmins {
            admins: admins
                .people()
                .iter()
                .map(|person| person.as_str().to_owned())
                .collect(),
        },
        AdminChange::Rename {
            person,
            display_name,
        } => WireAdminChange::Rename {
            person: person.as_str().to_owned(),
            display_name: display_name.as_str().to_owned(),
        },
        AdminChange::Suspend { person } => WireAdminChange::Suspend {
            person: person.as_str().to_owned(),
        },
        AdminChange::Restore { person } => WireAdminChange::Restore {
            person: person.as_str().to_owned(),
        },
        AdminChange::Remove { person } => WireAdminChange::Remove {
            person: person.as_str().to_owned(),
        },
        AdminChange::RecoverAdmin {
            organization,
            person,
        } => WireAdminChange::RecoverAdmin {
            organization: organization.as_str().to_owned(),
            person: person.as_str().to_owned(),
        },
    }
}

pub fn admin_change_value(change: &AdminChange) -> Value {
    serde_json::to_value(wire_admin_change(change))
        .unwrap_or_else(|error| unreachable!("an admin change always encodes: {error}"))
}

fn admin_change(wire: WireAdminChange) -> Result<AdminChange, WireError> {
    Ok(match wire {
        WireAdminChange::Invite {
            organization_name,
            expires_at_ms,
        } => AdminChange::Invite {
            organization_name: domain(OrgName::new(organization_name))?,
            expires_at_ms: instant(expires_at_ms)?,
        },
        WireAdminChange::WithdrawInvite { invite } => AdminChange::WithdrawInvite {
            invite: domain(InviteRef::parse(invite))?,
        },
        WireAdminChange::RemoveOrg { organization: org } => AdminChange::RemoveOrg {
            organization: organization(org)?,
        },
        WireAdminChange::SetPolicy { policy: wire } => AdminChange::SetPolicy {
            policy: policy(&wire),
        },
        WireAdminChange::SetIdentity { identity: wire } => AdminChange::SetIdentity {
            identity: identity(wire)?,
        },
        WireAdminChange::SetAdmins { admins } => AdminChange::SetAdmins {
            admins: domain(AdminSet::new(people(
                admins,
                MAX_ENTERPRISE_ADMINS,
                "admins",
            )?))?,
        },
        WireAdminChange::Rename {
            person,
            display_name,
        } => AdminChange::Rename {
            person: person_id(person)?,
            display_name: domain(PersonName::new(display_name))?,
        },
        WireAdminChange::Suspend { person } => AdminChange::Suspend {
            person: person_id(person)?,
        },
        WireAdminChange::Restore { person } => AdminChange::Restore {
            person: person_id(person)?,
        },
        WireAdminChange::Remove { person } => AdminChange::Remove {
            person: person_id(person)?,
        },
        WireAdminChange::RecoverAdmin {
            organization: org,
            person,
        } => AdminChange::RecoverAdmin {
            organization: organization(org)?,
            person: person_id(person)?,
        },
    })
}

fn envelope(
    text: &str,
    fields: &[&str],
    shape: &jsonschema::Validator,
) -> Result<(String, Map<String, Value>), WireError> {
    let frame = super::strict_json::parse(text).map_err(malformed)?;
    if let Some(error) = shape.iter_errors(&frame).next() {
        return Err(malformed(format!("{} at {}", error, error.instance_path())));
    }
    let Value::Object(mut object) = frame else {
        return Err(malformed("a frame is an object"));
    };
    let Some(Value::String(id)) = object.remove("id") else {
        return Err(malformed("id"));
    };
    if id.is_empty() || id.len() > MAX_REQUEST_ID_BYTES {
        return Err(malformed("id must be 1 to 64 bytes"));
    }
    if object.keys().any(|key| !fields.contains(&key.as_str())) {
        return Err(malformed("unknown field"));
    }
    Ok((id, object))
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct WireFrameProof {
    statement: String,
    nonce: String,
}

fn wire_acceptance(acceptance: &Acceptance) -> WireAcceptance {
    WireAcceptance {
        invite: acceptance.invite.as_str().to_owned(),
        enterprise: acceptance.enterprise.as_str().to_owned(),
        organization: acceptance.organization.as_str().to_owned(),
        current_enterprise: acceptance.current_enterprise.as_str().to_owned(),
        keys: wire_keys(&acceptance.keys),
        origin: acceptance.origin.as_ref().map(|o| o.as_str().to_owned()),
        people: wire_joining(acceptance),
        accepted_by: acceptance.accepted_by.as_str().to_owned(),
    }
}

pub fn unproven_request(id: &str, call: &Call) -> Value {
    let (method, params) = match call {
        Call::View {
            organization,
            after,
        } => {
            let mut map = Map::new();
            map.insert(
                "organization".to_owned(),
                Value::String(organization.as_str().to_owned()),
            );
            if let Some(mark) = after {
                map.insert(
                    "after".to_owned(),
                    serde_json::to_value(WireHeldMark {
                        enterprise: mark.enterprise.as_str().to_owned(),
                        revision: mark.revision.get(),
                        issued_at_ms: mark.issued_at_ms,
                    })
                    .expect("WireHeldMark serializes"),
                );
            }
            ("enterprise.view", Value::Object(map))
        }
        Call::Publish { publication } => (
            "enterprise.publish",
            serde_json::json!({ "publication": wire_publication(publication) }),
        ),
        Call::Join { acceptance } => (
            "enterprise.join",
            serde_json::json!({ "acceptance": wire_acceptance(acceptance) }),
        ),
        Call::Leave { organization } => (
            "enterprise.leave",
            serde_json::json!({ "organization": organization.as_str() }),
        ),
        Call::Bind {
            binding,
            email,
            display_name,
        } => {
            let mut map = Map::new();
            map.insert(
                "binding".to_owned(),
                serde_json::to_value(wire_binding(binding)).expect("WireBinding serializes"),
            );
            if let Some(email) = email {
                map.insert("email".to_owned(), Value::String(email.as_str().to_owned()));
            }
            map.insert(
                "displayName".to_owned(),
                Value::String(display_name.as_str().to_owned()),
            );
            ("enterprise.person.bind", Value::Object(map))
        }
        Call::Offer {
            subject,
            offer_revision,
        } => (
            "enterprise.offer",
            serde_json::json!({
                "subject": wire_subject(subject),
                "offerRevision": offer_revision.get(),
            }),
        ),
        Call::WithdrawOffer {
            subject,
            offer_revision,
        } => (
            "enterprise.withdrawOffer",
            serde_json::json!({
                "subject": wire_subject(subject),
                "offerRevision": offer_revision.get(),
            }),
        ),
        Call::Admin {
            session,
            expected,
            change,
        } => (
            "enterprise.admin",
            serde_json::json!({
                "session": session,
                "expectedRevision": expected.get(),
                "change": wire_admin_change(change),
            }),
        ),
        Call::AdminPeople {
            person,
            query,
            after,
            standing,
        } => {
            let mut params = Map::new();
            params.insert(
                "person".to_owned(),
                Value::String(person.as_str().to_owned()),
            );
            if let Some(query) = query {
                params.insert("query".to_owned(), Value::String(query.clone()));
            }
            if let Some(after) = after {
                params.insert("after".to_owned(), Value::String(after.as_str().to_owned()));
            }
            if let Some(standing) = standing {
                params.insert(
                    "standing".to_owned(),
                    Value::String(standing.as_str().to_owned()),
                );
            }
            ("enterprise.admin.people", Value::Object(params))
        }
    };
    serde_json::json!({
        "id": id,
        "method": method,
        "params": params,
    })
}

pub fn encode_request(id: &str, call: &Call, proof: &FrameProof) -> Result<Value, WireError> {
    let mut frame = unproven_request(id, call);
    let Some(object) = frame.as_object_mut() else {
        return Err(malformed("request frame"));
    };
    object.insert(
        "proof".to_owned(),
        serde_json::to_value(WireFrameProof {
            statement: proof.statement.clone(),
            nonce: encode_bytes(&proof.nonce),
        })
        .map_err(|_| malformed("proof"))?,
    );
    decode_request(&frame.to_string())?;
    Ok(frame)
}

pub fn decode_request(text: &str) -> Result<Request, WireError> {
    let (id, mut object) = envelope(text, &["method", "params", "proof"], &SHAPES.request)?;
    let wire_proof: WireFrameProof =
        value(object.remove("proof").ok_or_else(|| malformed("proof"))?)?;
    if wire_proof.statement.is_empty() || wire_proof.statement.len() > MAX_STATEMENT_BYTES {
        return Err(malformed("proof statement"));
    }
    let proof = FrameProof {
        statement: wire_proof.statement,
        nonce: decode_bytes::<NONCE_BYTES>(&wire_proof.nonce, "proof nonce")?,
    };
    let mut unproven = object.clone();
    unproven.insert("id".to_owned(), Value::String(id.clone()));
    let request = request_digest(&Value::Object(unproven));
    let Some(Value::String(method)) = object.remove("method") else {
        return Err(malformed("method"));
    };
    let params = object.remove("params").ok_or_else(|| malformed("params"))?;
    let call = match method.as_str() {
        "enterprise.view" => {
            let params: ViewParams = value(params)?;
            Call::View {
                organization: organization(params.organization)?,
                after: params.after.map(held_mark).transpose()?,
            }
        }
        "enterprise.publish" => Call::Publish {
            publication: publication(value::<PublishParams>(params)?.publication)?,
        },
        "enterprise.join" => Call::Join {
            acceptance: acceptance(value::<JoinParams>(params)?.acceptance)?,
        },
        "enterprise.leave" => Call::Leave {
            organization: organization(value::<LeaveParams>(params)?.organization)?,
        },
        "enterprise.person.bind" => {
            let params: BindParams = value(params)?;
            Call::Bind {
                binding: binding(params.binding)?,
                email: params
                    .email
                    .map(|email| domain(VerifiedEmail::parse(&email)))
                    .transpose()?,
                display_name: domain(PersonName::new(params.display_name))?,
            }
        }
        "enterprise.offer" | "enterprise.withdrawOffer" => {
            let params: OfferParams = value(params)?;
            let subject = subject(params.subject)?;
            let offer_revision = revision(params.offer_revision)?;
            if method == "enterprise.offer" {
                Call::Offer {
                    subject,
                    offer_revision,
                }
            } else {
                Call::WithdrawOffer {
                    subject,
                    offer_revision,
                }
            }
        }
        "enterprise.admin" => {
            let params: AdminParams = value(params)?;
            if params.session.is_empty() || params.session.len() > MAX_SESSION_BYTES {
                return Err(malformed("session"));
            }
            Call::Admin {
                session: params.session,
                expected: revision(params.expected_revision)?,
                change: admin_change(params.change)?,
            }
        }
        "enterprise.admin.people" => {
            let params: AdminPeopleParams = value(params)?;
            if let Some(query) = &params.query {
                if query.len() > MAX_ADMIN_PEOPLE_QUERY_BYTES {
                    return Err(malformed("query"));
                }
            }
            Call::AdminPeople {
                person: person_id(params.person)?,
                query: params.query,
                after: params.after.map(person_id).transpose()?,
                standing: params
                    .standing
                    .map(|raw| parse_enum(&Standing::ALL, &raw, Standing::as_str))
                    .transpose()?,
            }
        }
        other => return Err(malformed(format!("unknown method {other}"))),
    };
    Ok(Request {
        id,
        frame: CheckedFrame {
            proof,
            request,
            call,
        },
    })
}

fn wire_view(view: &EnterpriseView) -> WireView {
    WireView {
        enterprise: view.enterprise().as_str().to_owned(),
        name: view.name().as_str().to_owned(),
        of_one: view.of_one(),
        organization: view.organization().as_str().to_owned(),
        revision: view.revision().get(),
        issued_at_ms: view.issued_at_ms(),
        max_age_ms: view.max_age_ms(),
        identity: wire_identity(view.identity()),
        directory_caught_up: view.directory_caught_up(),
        policy: wire_policy(view.policy()),
        orgs: view
            .orgs()
            .iter()
            .map(|entry| WireOrgEntry {
                organization: entry.organization.as_str().to_owned(),
                name: entry.name.as_str().to_owned(),
                keys: wire_keys(&entry.keys),
                origin: entry
                    .origin
                    .as_ref()
                    .map(|origin| origin.as_str().to_owned()),
                state: entry.state.as_str().to_owned(),
                effective_policy: wire_policy(entry.effective_policy),
            })
            .collect(),
        people: view
            .people()
            .iter()
            .map(|person| WirePerson {
                id: person.id().as_str().to_owned(),
                bindings: person.bindings().map(wire_binding).collect(),
                email: person.email().map(|email| email.as_str().to_owned()),
                display_name: person.display_name().as_str().to_owned(),
                standing: person.standing().as_str().to_owned(),
                awaits_listing: person.awaits_listing().then_some(true),
                provider_role: person.provider_role().map(|role| role.as_str().to_owned()),
                changed_at: person.changed_at().get(),
            })
            .collect(),
        memberships: view
            .memberships()
            .iter()
            .map(|membership| WireMembership {
                person: membership.person.as_str().to_owned(),
                organization: membership.organization.as_str().to_owned(),
            })
            .collect(),
        carried: view
            .carried()
            .iter()
            .map(|person| person.as_str().to_owned())
            .collect(),
        admins: view
            .admins()
            .iter()
            .map(|person| person.as_str().to_owned())
            .collect(),
        teams: view
            .teams()
            .iter()
            .map(|team| WireViewTeam {
                organization: team.organization.as_str().to_owned(),
                group: team.group.as_str().to_owned(),
                name: team.name.as_str().to_owned(),
            })
            .collect(),
        team_members: view
            .team_members()
            .iter()
            .map(|team| WireViewTeamMembers {
                organization: team.organization.as_str().to_owned(),
                group: team.group.as_str().to_owned(),
                members: team
                    .members
                    .iter()
                    .map(|person| person.as_str().to_owned())
                    .collect(),
            })
            .collect(),
        offers: view
            .offers()
            .iter()
            .map(|offer| WireViewOffer {
                resource_org: offer.resource_org.as_str().to_owned(),
                subject: wire_subject(&offer.subject),
                offer_revision: offer.offer_revision,
            })
            .collect(),
        recovery: view.recovery().as_ref().map(|recovery| WireRecovery {
            organization: recovery.organization().as_str().to_owned(),
            person: recovery.person().as_str().to_owned(),
            at_revision: recovery.at_revision().get(),
            requested_by: recovery.requested_by().as_str().to_owned(),
        }),
        authority_tls_roots: view
            .authority_tls_roots()
            .as_slice()
            .iter()
            .map(|root| encode_bytes(root))
            .collect(),
        invites: {
            let mut list: Vec<&ViewInvite> = view.invites().iter().collect();
            list.sort_by(|left, right| left.invite.cmp(&right.invite));
            list.into_iter()
                .map(|invite| WireViewInvite {
                    invite: invite.invite.as_str().to_owned(),
                    organization_name: invite.organization_name.as_str().to_owned(),
                    issued_by: invite.issued_by.as_ref().map(|id| id.as_str().to_owned()),
                    expires_at_ms: invite.expires_at_ms.get(),
                })
                .collect()
        },
    }
}

pub(crate) fn parse_enum<T: Copy>(
    all: &[T],
    text: &str,
    name: fn(T) -> &'static str,
) -> Result<T, WireError> {
    all.iter()
        .copied()
        .find(|item| name(*item) == text)
        .ok_or_else(|| malformed(format!("unknown value {text}")))
}

fn view(wire: WireView) -> Result<EnterpriseView, WireError> {
    distinct(&wire.orgs, |entry| entry.organization.clone(), "orgs")?;
    distinct(&wire.people, |person| person.id.clone(), "people")?;
    distinct(
        &wire.memberships,
        |row| (row.person.clone(), row.organization.clone()),
        "memberships",
    )?;
    distinct(
        &wire.teams,
        |team| (team.organization.clone(), team.group.clone()),
        "teams",
    )?;
    distinct(
        &wire.team_members,
        |team| (team.organization.clone(), team.group.clone()),
        "teamMembers",
    )?;
    distinct(
        &wire.offers,
        |offer| (offer.resource_org.clone(), offer.subject.clone()),
        "offers",
    )?;
    let orgs: Vec<OrgEntry> = wire
        .orgs
        .into_iter()
        .map(|entry| {
            Ok(OrgEntry {
                organization: organization(entry.organization)?,
                name: domain(OrgName::new(entry.name))?,
                keys: org_keys(entry.keys)?,
                origin: origin(entry.origin)?,
                state: parse_enum(&OrgState::ALL, &entry.state, OrgState::as_str)?,
                effective_policy: policy(&entry.effective_policy),
            })
        })
        .collect::<Result<_, WireError>>()?;
    let records = wire
        .people
        .into_iter()
        .map(|person| {
            let standing = parse_enum(&Standing::ALL, &person.standing, Standing::as_str)?;
            let awaits_listing = match (person.awaits_listing, standing) {
                (None, _) => false,
                (Some(true), Standing::Suspended) => true,
                (Some(_), _) => return Err(malformed("awaitsListing")),
            };
            let found = ViewPerson::from_parts(
                person_id(person.id)?,
                {
                    if person.bindings.is_empty() {
                        return Err(malformed("bindings"));
                    }
                    unique(
                        person.bindings.into_iter().map(binding),
                        MAX_PERSON_BINDINGS,
                        "bindings",
                    )?
                },
                person
                    .email
                    .map(|email| domain(VerifiedEmail::parse(&email)))
                    .transpose()?,
                domain(PersonName::new(person.display_name))?,
                standing,
                person
                    .provider_role
                    .map(|role| parse_enum(&ProviderRole::ALL, &role, ProviderRole::as_str))
                    .transpose()?,
                revision(person.changed_at)?,
            );
            Ok(if awaits_listing {
                found.awaiting_listing()
            } else {
                found
            })
        })
        .collect::<Result<_, WireError>>()?;
    let memberships = wire
        .memberships
        .into_iter()
        .map(|membership| {
            Ok(Membership {
                person: person_id(membership.person)?,
                organization: organization(membership.organization)?,
            })
        })
        .collect::<Result<_, WireError>>()?;
    let mut carried = BTreeSet::new();
    for raw in wire.carried {
        let id = person_id(raw)?;
        if !carried.insert(id) {
            return Err(WireError("duplicate entry in carried".to_owned()));
        }
    }
    let admins = people(wire.admins, MAX_PUBLISHED_PEOPLE, "admins")?;
    let teams = wire
        .teams
        .into_iter()
        .map(|team| {
            Ok(TeamEntry {
                organization: organization(team.organization)?,
                group: domain(GroupId::new(team.group))?,
                name: domain(GroupName::new(team.name))?,
            })
        })
        .collect::<Result<_, WireError>>()?;
    let team_members = wire
        .team_members
        .into_iter()
        .map(|team| {
            Ok(TeamMembers {
                organization: organization(team.organization)?,
                group: domain(GroupId::new(team.group))?,
                members: people(team.members, MAX_PUBLISHED_PEOPLE, "teamMembers")?,
            })
        })
        .collect::<Result<_, WireError>>()?;
    let offers = wire
        .offers
        .into_iter()
        .map(|offer| {
            Ok(ViewOffer {
                resource_org: organization(offer.resource_org)?,
                subject: subject(offer.subject)?,
                offer_revision: counter(offer.offer_revision)?,
            })
        })
        .collect::<Result<_, WireError>>()?;
    let recovery = wire
        .recovery
        .map(|recovery| {
            Ok::<_, WireError>(Recovery::from_parts(
                organization(recovery.organization)?,
                person_id(recovery.person)?,
                revision(recovery.at_revision)?,
                person_id(recovery.requested_by)?,
            ))
        })
        .transpose()?;
    let authority_tls_roots = {
        if wire.authority_tls_roots.is_empty()
            || wire.authority_tls_roots.len() > MAX_AUTHORITY_TLS_ROOTS
        {
            return Err(malformed("authorityTlsRoots"));
        }
        let roots: Vec<Digest> = wire
            .authority_tls_roots
            .into_iter()
            .map(|root| decode_bytes::<DIGEST_BYTES>(&root, "authorityTlsRoots"))
            .collect::<Result<_, _>>()?;
        domain(AuthorityTlsRoots::new(roots))?
    };
    distinct(&wire.invites, |invite| invite.invite.clone(), "invites")?;
    let invites = wire
        .invites
        .into_iter()
        .map(|invite| {
            Ok(ViewInvite {
                invite: domain(InviteRef::parse(invite.invite))?,
                organization_name: domain(OrgName::new(invite.organization_name))?,
                issued_by: invite.issued_by.map(person_id).transpose()?,
                expires_at_ms: instant(invite.expires_at_ms)?,
            })
        })
        .collect::<Result<Vec<_>, WireError>>()?;
    let own = organization(wire.organization.clone())?;
    if wire.of_one && !matches!(orgs.as_slice(), [only] if only.organization == own) {
        return Err(malformed(
            "ofOne: an enterprise of one lists only its own organization".to_owned(),
        ));
    }
    Ok(EnterpriseView::new(ViewParts {
        enterprise: domain(EnterpriseId::new(wire.enterprise))?,
        name: domain(EnterpriseName::new(wire.name))?,
        of_one: wire.of_one,
        organization: organization(wire.organization)?,
        revision: revision(wire.revision)?,
        issued_at_ms: milliseconds(wire.issued_at_ms)?,
        max_age_ms: milliseconds(wire.max_age_ms)?,
        identity: identity(wire.identity)?,
        directory_caught_up: wire.directory_caught_up,
        policy: policy(&wire.policy),
        orgs,
        people: records,
        memberships,
        carried,
        admins,
        teams,
        team_members,
        offers,
        recovery,
        authority_tls_roots,
        invites,
    }))
}

pub fn encode_invite_token(token: &InviteToken) -> Result<String, WireError> {
    let body = WireInviteTokenBody {
        v: 1,
        enterprise: token.enterprise.as_str().to_owned(),
        enterprise_name: token.enterprise_name.as_str().to_owned(),
        invite: token.invite.as_str().to_owned(),
        organization_name: token.organization_name.as_str().to_owned(),
        expires_at_ms: token.expires_at_ms.get(),
        issued_at_ms: token.issued_at_ms.get(),
        authority: WireInviteAuthority {
            origin: token.authority.origin().as_str().to_owned(),
            tls_root_sha256: encode_bytes(token.authority.tls_root_sha256()),
        },
        view_key: encode_bytes(token.view_key.bytes()),
    };
    let val = serde_json::to_value(body).map_err(malformed)?;
    let encoded = format!(
        "{INVITE_TOKEN_PREFIX}{}",
        URL_SAFE_NO_PAD.encode(canonical(&val))
    );
    if encoded.len() > MAX_INVITE_TOKEN_BYTES {
        return Err(malformed("invite token exceeds MAX_INVITE_TOKEN_BYTES"));
    }
    decode_invite_token(&encoded)?;
    Ok(encoded)
}

pub fn decode_invite_token(text: &str) -> Result<InviteToken, WireError> {
    if text.len() > MAX_INVITE_TOKEN_BYTES {
        return Err(malformed("invite token exceeds MAX_INVITE_TOKEN_BYTES"));
    }
    let Some(payload) = text.strip_prefix(INVITE_TOKEN_PREFIX) else {
        return Err(malformed("invite token prefix"));
    };
    let bytes = URL_SAFE_NO_PAD
        .decode(payload)
        .map_err(|_| malformed("invite token base64url"))?;
    let json_text = std::str::from_utf8(&bytes).map_err(|_| malformed("invite token utf-8"))?;
    let parsed = super::strict_json::parse(json_text).map_err(malformed)?;
    if let Err(error) = SHAPES.invite_token.validate(&parsed) {
        return Err(malformed(error));
    }
    let body: WireInviteTokenBody = value(parsed)?;
    if body.v != 1 {
        return Err(malformed("invite token version"));
    }
    let Some(authority_origin) = origin(Some(body.authority.origin))? else {
        return Err(malformed("invite token authority origin"));
    };
    let tls_root_sha256 =
        decode_bytes::<DIGEST_BYTES>(&body.authority.tls_root_sha256, "tlsRootSha256")?;
    let view_key = DeviceKey::new(decode_bytes::<{ DeviceKey::LENGTH }>(
        &body.view_key,
        "viewKey",
    )?);
    Ok(InviteToken {
        enterprise: domain(EnterpriseId::new(body.enterprise))?,
        enterprise_name: domain(EnterpriseName::new(body.enterprise_name))?,
        invite: domain(InviteId::new(body.invite))?,
        organization_name: domain(OrgName::new(body.organization_name))?,
        expires_at_ms: instant(body.expires_at_ms)?,
        issued_at_ms: instant(body.issued_at_ms)?,
        authority: AuthorityAddress::new(authority_origin, tls_root_sha256),
        view_key,
    })
}

pub fn encode_response(response: &Response) -> Result<Value, WireError> {
    let frame = frame_of(response)?;
    decode_response(&frame.to_string())?;
    Ok(frame)
}

fn frame_of(response: &Response) -> Result<Value, WireError> {
    let mut object = Map::new();
    object.insert("id".to_owned(), Value::String(response.id.clone()));
    let result = |fields: Value| ("result", fields);
    let (key, body) = match &response.answer {
        Answer::View(SignedView {
            view,
            signature,
            rotations,
        }) => result(serde_json::json!({
            "kind": "view",
            "view": wire_view(view),
            "signature": encode_bytes(signature),
            "rotations": rotations.iter().map(wire_rotation).collect::<Vec<_>>(),
        })),
        Answer::NotModified => result(serde_json::json!({"kind": "notModified"})),
        Answer::Committed(revision) => {
            result(serde_json::json!({"kind": "committed", "revision": revision.get()}))
        }
        Answer::Invited {
            revision,
            invite,
            token,
        } => result(serde_json::json!({
            "kind": "invited",
            "revision": revision.get(),
            "invite": invite.as_str(),
            "token": encode_invite_token(token)?,
        })),
        Answer::Unchanged => result(serde_json::json!({"kind": "unchanged"})),
        Answer::Bound { person, revision } => result(serde_json::json!({
            "kind": "bound",
            "person": person.as_str(),
            "revision": revision.get(),
        })),
        Answer::People(page) => result(serde_json::json!({
            "kind": "people",
            "people": page
                .people
                .iter()
                .map(|entry| WireAdminPerson {
                    person: entry.person.as_str().to_owned(),
                    name: entry.name.as_str().to_owned(),
                    email: entry.email.as_ref().map(|email| email.as_str().to_owned()),
                    standing: entry.standing.as_str().to_owned(),
                    organizations: entry
                        .organizations
                        .iter()
                        .map(|org| WireAdminPersonOrg {
                            organization: org.organization.as_str().to_owned(),
                            name: org.name.as_str().to_owned(),
                        })
                        .collect(),
                })
                .collect::<Vec<_>>(),
            "after": page.after.as_ref().map(|after| after.as_str().to_owned()),
        })),
        Answer::Error { code, message } => (
            "error",
            serde_json::json!({"code": code.as_str(), "message": message}),
        ),
    };
    object.insert(key.to_owned(), body);
    Ok(Value::Object(object))
}

fn signed_view_as_sent(sent: &Value, wire: WireView) -> Result<EnterpriseView, WireError> {
    let decoded = view(wire)?;
    if canonical(sent) != view_bytes(&decoded) {
        return Err(malformed(
            "view: a signed view is sent in its canonical form, every list in order",
        ));
    }
    Ok(decoded)
}

pub fn decode_response(text: &str) -> Result<Response, WireError> {
    let (id, mut object) = envelope(text, &["result", "error"], &SHAPES.response)?;
    let answer = match (object.remove("result"), object.remove("error")) {
        (Some(result), None) => match value::<WireResult>(result.clone())? {
            WireResult::View {
                view: wire,
                signature,
                rotations,
            } => Answer::View(SignedView {
                view: Box::new(signed_view_as_sent(&result["view"], *wire)?),
                signature: decode_bytes::<SIGNATURE_BYTES>(&signature, "signature")?,
                rotations: signed_rotations(rotations)?,
            }),
            WireResult::NotModified {} => Answer::NotModified,
            WireResult::Committed { revision: value } => Answer::Committed(revision(value)?),
            WireResult::Invited {
                revision: rev,
                invite,
                token,
            } => {
                let invite = domain(InviteRef::parse(invite))?;
                let token = decode_invite_token(&token)?;
                if token.invite_ref() != invite {
                    return Err(malformed("invited: invite ref does not match token"));
                }
                Answer::Invited {
                    revision: revision(rev)?,
                    invite,
                    token: Box::new(token),
                }
            }
            WireResult::Unchanged {} => Answer::Unchanged,
            WireResult::Bound {
                person,
                revision: bound_at,
            } => Answer::Bound {
                person: person_id(person)?,
                revision: revision(bound_at)?,
            },
            WireResult::People { people, after } => {
                if people.len() > MAX_ADMIN_PEOPLE_PAGE {
                    return Err(malformed("people"));
                }
                distinct(&people, |entry| entry.person.clone(), "people")?;
                let mut rows = Vec::with_capacity(people.len());
                for entry in people {
                    distinct(
                        &entry.organizations,
                        |org| org.organization.clone(),
                        "organizations",
                    )?;
                    let organizations = entry
                        .organizations
                        .into_iter()
                        .map(|org| {
                            Ok(AdminPersonOrg {
                                organization: organization(org.organization)?,
                                name: domain(OrgName::new(org.name))?,
                            })
                        })
                        .collect::<Result<Vec<_>, WireError>>()?;
                    rows.push(AdminPerson {
                        person: person_id(entry.person)?,
                        name: domain(PersonName::new(entry.name))?,
                        email: entry
                            .email
                            .map(|email| domain(VerifiedEmail::parse(&email)))
                            .transpose()?,
                        standing: parse_enum(&Standing::ALL, &entry.standing, Standing::as_str)?,
                        organizations,
                    });
                }
                Answer::People(AdminPeoplePage {
                    people: rows,
                    after: after.map(person_id).transpose()?,
                })
            }
        },
        (None, Some(error)) => {
            let body: WireErrorBody = value(error)?;
            if body.message.chars().count() > MAX_MESSAGE_CHARS {
                return Err(malformed("message"));
            }
            Answer::Error {
                code: ErrorCode::parse(&body.code)
                    .ok_or_else(|| malformed(format!("unknown code {}", body.code)))?,
                message: body.message,
            }
        }
        _ => {
            return Err(malformed(
                "a response holds exactly one of result and error",
            ))
        }
    };
    Ok(Response { id, answer })
}
