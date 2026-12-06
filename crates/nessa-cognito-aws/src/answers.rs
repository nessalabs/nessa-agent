use serde::Deserialize;

pub(crate) const FORCE_CHANGE_PASSWORD: &str = "FORCE_CHANGE_PASSWORD";
const MEMBER_STATUSES: [&str; 2] = ["CONFIRMED", "EXTERNAL_PROVIDER"];

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Refusal {
    NoSuchUser,
    UserExists,
    Invalid,
    WrongState,
    Unavailable(String),
}

#[derive(Deserialize)]
struct Failure {
    #[serde(rename = "__type")]
    kind: Option<String>,
}

fn plain(text: &str) -> bool {
    !text.is_empty() && text.len() <= 96 && text.bytes().all(|byte| byte.is_ascii_alphanumeric())
}

pub(crate) fn refusal(status: u16, body: &[u8]) -> Refusal {
    let kind = serde_json::from_slice::<Failure>(body)
        .ok()
        .and_then(|failure| failure.kind)
        .map(|kind| kind.rsplit('#').next().unwrap_or_default().to_owned())
        .filter(|kind| plain(kind))
        .unwrap_or_else(|| format!("status {status}"));
    match kind.as_str() {
        "UserNotFoundException" => Refusal::NoSuchUser,
        "UsernameExistsException" | "AliasExistsException" => Refusal::UserExists,
        "InvalidParameterException" => Refusal::Invalid,
        "UnsupportedUserStateException" => Refusal::WrongState,
        _ => Refusal::Unavailable(kind),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Attribute {
    name: String,
    #[serde(default)]
    value: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct WireUser {
    username: String,
    #[serde(default)]
    attributes: Vec<Attribute>,
    enabled: bool,
    user_status: String,
    #[serde(default)]
    user_create_date: Option<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct WireUsers {
    #[serde(default)]
    users: Vec<WireUser>,
    #[serde(default)]
    pagination_token: Option<String>,
    #[serde(default)]
    next_token: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct WireCreated {
    user: WireUser,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PoolUser {
    pub(crate) username: String,
    pub(crate) subject: String,
    pub(crate) enabled: bool,
    pub(crate) status: String,
    pub(crate) email: Option<String>,
    pub(crate) email_verified: bool,
    pub(crate) name: Option<String>,
    pub(crate) created: u64,
}

impl PoolUser {
    pub(crate) fn is_member(&self) -> bool {
        self.enabled && MEMBER_STATUSES.contains(&self.status.as_str())
    }

    pub(crate) fn is_invited(&self) -> bool {
        self.status == FORCE_CHANGE_PASSWORD
    }
}

#[derive(Debug, PartialEq)]
pub(crate) struct Page {
    pub(crate) users: Vec<PoolUser>,
    pub(crate) next: Option<String>,
}

fn once(attributes: &[Attribute], name: &str) -> Result<Option<String>, ()> {
    let mut found = attributes.iter().filter(|attribute| attribute.name == name);
    let first = found.next();
    if found.next().is_some() {
        return Err(());
    }
    Ok(first.and_then(|attribute| attribute.value.clone()))
}

fn seconds(created: Option<f64>) -> u64 {
    match created {
        Some(at) if (0.0..9_007_199_254_740_991.0).contains(&at) => at as u64,
        _ => 0,
    }
}

fn user(wire: WireUser) -> Result<PoolUser, ()> {
    let subject = once(&wire.attributes, "sub")?
        .filter(|subject| !subject.is_empty())
        .ok_or(())?;
    if wire.username.is_empty() || wire.user_status.is_empty() {
        return Err(());
    }
    Ok(PoolUser {
        subject,
        email: once(&wire.attributes, "email")?,
        email_verified: once(&wire.attributes, "email_verified")?.as_deref() == Some("true"),
        name: once(&wire.attributes, "name")?,
        username: wire.username,
        enabled: wire.enabled,
        status: wire.user_status,
        created: seconds(wire.user_create_date),
    })
}

fn unreadable(what: &str) -> Refusal {
    Refusal::Unavailable(format!("the {what} answer is unreadable"))
}

fn object<'a, T: Deserialize<'a>>(body: &'a [u8], what: &str) -> Result<T, Refusal> {
    if body.trim_ascii_start().first() != Some(&b'{') {
        return Err(unreadable(what));
    }
    serde_json::from_slice(body).map_err(|_| unreadable(what))
}

pub(crate) fn page(body: &[u8], what: &str) -> Result<Page, Refusal> {
    let wire: WireUsers = object(body, what)?;
    let next = match (wire.pagination_token, wire.next_token) {
        (Some(_), Some(_)) => return Err(unreadable(what)),
        (token, None) | (None, token) => token.filter(|token| !token.is_empty()),
    };
    let users = wire
        .users
        .into_iter()
        .map(user)
        .collect::<Result<Vec<_>, ()>>()
        .map_err(|()| unreadable(what))?;
    Ok(Page { users, next })
}

pub(crate) fn created(body: &[u8]) -> Result<PoolUser, Refusal> {
    let wire: WireCreated = object(body, "AdminCreateUser")?;
    user(wire.user).map_err(|()| unreadable("AdminCreateUser"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reads(status: u16, kind: &str) -> Refusal {
        refusal(
            status,
            format!(r#"{{"__type":"{kind}","message":"m"}}"#).as_bytes(),
        )
    }

    fn outage(kind: &str) -> Refusal {
        Refusal::Unavailable(kind.to_owned())
    }

    #[test]
    fn spec_idp_005_every_cognito_refusal_reads_as_one_kind() {
        for (status, kind, expected) in [
            (400, "UserNotFoundException", Refusal::NoSuchUser),
            (400, "UsernameExistsException", Refusal::UserExists),
            (400, "AliasExistsException", Refusal::UserExists),
            (400, "InvalidParameterException", Refusal::Invalid),
            (400, "UnsupportedUserStateException", Refusal::WrongState),
            (
                400,
                "TooManyRequestsException",
                outage("TooManyRequestsException"),
            ),
            (
                500,
                "InternalErrorException",
                outage("InternalErrorException"),
            ),
            (
                400,
                "ResourceNotFoundException",
                outage("ResourceNotFoundException"),
            ),
            (
                400,
                "NotAuthorizedException",
                outage("NotAuthorizedException"),
            ),
            (
                400,
                "AccessDeniedException",
                outage("AccessDeniedException"),
            ),
            (
                400,
                "InvalidSignatureException",
                outage("InvalidSignatureException"),
            ),
            (
                400,
                "UnrecognizedClientException",
                outage("UnrecognizedClientException"),
            ),
            (
                400,
                "CodeDeliveryFailureException",
                outage("CodeDeliveryFailureException"),
            ),
            (
                400,
                "OperationNotEnabledException",
                outage("OperationNotEnabledException"),
            ),
        ] {
            assert_eq!(reads(status, kind), expected, "{kind}");
        }
        assert_eq!(
            reads(
                400,
                "com.amazonaws.cognito.identity.idp.model#UserNotFoundException"
            ),
            Refusal::NoSuchUser
        );
        for status in [400, 403, 429, 500, 502, 503] {
            assert_eq!(
                refusal(status, b"<html>not json</html>"),
                outage(&format!("status {status}")),
            );
            assert_eq!(
                refusal(status, br#"{"__type":"a kind with spaces"}"#),
                outage(&format!("status {status}")),
            );
        }
    }

    #[test]
    fn spec_idp_004_a_user_is_read_whole_or_the_page_is_refused() {
        let body = br#"{"Users":[{"Username":"u-1","Enabled":true,"UserStatus":"CONFIRMED",
            "UserCreateDate":1682955829.578,"UserLastModifiedDate":1.0,"MFAOptions":[],
            "Attributes":[{"Name":"sub","Value":"s-1"},{"Name":"email","Value":"a@example.com"},
            {"Name":"email_verified","Value":"true"},{"Name":"name","Value":"Ada"},
            {"Name":"custom:team","Value":"x"}]}],"PaginationToken":"t+/="}"#;
        assert_eq!(
            page(body, "ListUsers"),
            Ok(Page {
                users: vec![PoolUser {
                    username: "u-1".into(),
                    subject: "s-1".into(),
                    enabled: true,
                    status: "CONFIRMED".into(),
                    email: Some("a@example.com".into()),
                    email_verified: true,
                    name: Some("Ada".into()),
                    created: 1_682_955_829,
                }],
                next: Some("t+/=".into()),
            })
        );
        assert_eq!(
            page(br#"{"Users":[],"NextToken":"n"}"#, "ListUsersInGroup")
                .unwrap()
                .next
                .as_deref(),
            Some("n")
        );
        assert_eq!(page(b"{}", "ListUsers").unwrap().next, None);
        for broken in [
            &br#"{"Users":[{"Username":"u","Enabled":true,"UserStatus":"CONFIRMED","Attributes":[]}]}"#[..],
            br#"{"Users":[{"Username":"u","Enabled":true,"UserStatus":"CONFIRMED","Attributes":[{"Name":"sub","Value":""}]}]}"#,
            br#"{"Users":[{"Username":"u","Enabled":true,"UserStatus":"CONFIRMED","Attributes":[{"Name":"sub","Value":"a"},{"Name":"sub","Value":"b"}]}]}"#,
            br#"{"Users":[{"Username":"u","UserStatus":"CONFIRMED","Attributes":[{"Name":"sub","Value":"a"}]}]}"#,
            br#"{"Users":[{"Username":"u","Enabled":true,"Attributes":[{"Name":"sub","Value":"a"}]}]}"#,
            br#"{"Users":[{"Enabled":true,"UserStatus":"CONFIRMED","Attributes":[{"Name":"sub","Value":"a"}]}]}"#,
            br#"{"Users":[{"Username":"u","Username":"v","Enabled":true,"UserStatus":"CONFIRMED","Attributes":[{"Name":"sub","Value":"a"}]}]}"#,
            br#"{"Users":[],"PaginationToken":"a","NextToken":"b"}"#,
            br#"{"Users":{}}"#,
            b"",
            b"[]",
        ] {
            assert!(
                matches!(page(broken, "ListUsers"), Err(Refusal::Unavailable(_))),
                "{}",
                String::from_utf8_lossy(broken)
            );
        }
    }

    #[test]
    fn spec_idp_004_only_an_enabled_confirmed_user_is_a_member() {
        let of = |enabled: bool, status: &str| PoolUser {
            username: "u".into(),
            subject: "s".into(),
            enabled,
            status: status.into(),
            email: None,
            email_verified: false,
            name: None,
            created: 0,
        };
        for (enabled, status, member, invited) in [
            (true, "CONFIRMED", true, false),
            (true, "EXTERNAL_PROVIDER", true, false),
            (false, "CONFIRMED", false, false),
            (false, "EXTERNAL_PROVIDER", false, false),
            (true, "FORCE_CHANGE_PASSWORD", false, true),
            (true, "UNCONFIRMED", false, false),
            (true, "RESET_REQUIRED", false, false),
            (true, "ARCHIVED", false, false),
            (true, "COMPROMISED", false, false),
            (true, "UNKNOWN", false, false),
            (true, "confirmed", false, false),
        ] {
            let user = of(enabled, status);
            assert_eq!(user.is_member(), member, "{enabled} {status}");
            assert_eq!(user.is_invited(), invited, "{enabled} {status}");
        }
    }
}
