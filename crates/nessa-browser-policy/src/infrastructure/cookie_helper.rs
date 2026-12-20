use serde_json::{Map, Value};

use crate::application::RunFault;
use crate::domain::{
    CookieHelper, CookieHelpers, HelperCookie, HelperHost, SameSite, MAX_COOKIE_HELPERS,
    MAX_HELPER_ARGS, MAX_HELPER_COOKIES, MAX_HELPER_HOSTS,
};

use super::EnterpriseFault;

pub(super) fn helpers_of(value: &Value, faults: &mut Vec<EnterpriseFault>) -> CookieHelpers {
    let Value::Array(entries) = value else {
        faults.push(EnterpriseFault::CookieHelpersShape);
        return CookieHelpers::empty();
    };
    if entries.len() > MAX_COOKIE_HELPERS {
        faults.push(EnterpriseFault::CookieHelpersShape);
        return CookieHelpers::empty();
    }
    let mut kept: Vec<CookieHelper> = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        let Some(helper) = one_helper(entry) else {
            faults.push(EnterpriseFault::CookieHelper { index });
            continue;
        };
        if kept.iter().any(|earlier| {
            helper
                .hosts()
                .iter()
                .any(|host| earlier.serves(host.as_str()))
        }) {
            faults.push(EnterpriseFault::CookieHelperRepeatsHost { index });
            continue;
        }
        kept.push(helper);
    }
    CookieHelpers::try_new(kept).unwrap_or_default()
}

fn one_helper(entry: &Value) -> Option<CookieHelper> {
    let Value::Object(object) = entry else {
        return None;
    };
    if object.keys().any(|key| {
        !matches!(
            key.as_str(),
            "hosts" | "command" | "args" | "cookies" | "cacheSeconds"
        )
    }) {
        return None;
    }
    let hosts = strings(object.get("hosts")?, MAX_HELPER_HOSTS)?
        .iter()
        .map(|text| HelperHost::parse(text))
        .collect::<Option<Vec<_>>>()?;
    let Value::String(command) = object.get("command")? else {
        return None;
    };
    let args = match object.get("args") {
        None | Some(Value::Null) => Vec::new(),
        Some(value) => strings(value, MAX_HELPER_ARGS)?,
    };
    let Value::Array(declared) = object.get("cookies")? else {
        return None;
    };
    if declared.len() > MAX_HELPER_COOKIES {
        return None;
    }
    let cookies = declared.iter().map(cookie_of).collect::<Option<Vec<_>>>()?;
    let cache = object.get("cacheSeconds")?.as_u64()?;
    CookieHelper::new(hosts, command, args, cookies, u32::try_from(cache).ok()?)
}

fn strings(value: &Value, cap: usize) -> Option<Vec<String>> {
    let Value::Array(entries) = value else {
        return None;
    };
    if entries.len() > cap {
        return None;
    }
    entries
        .iter()
        .map(|entry| entry.as_str().map(str::to_owned))
        .collect()
}

fn cookie_of(value: &Value) -> Option<HelperCookie> {
    let Value::Object(object) = value else {
        return None;
    };
    if object
        .keys()
        .any(|key| !matches!(key.as_str(), "name" | "sameSite" | "httpOnly"))
    {
        return None;
    }
    let name = object.get("name")?.as_str()?;
    let same_site = match object.get("sameSite")?.as_str()? {
        "none" => SameSite::None,
        "lax" => SameSite::Lax,
        "strict" => SameSite::Strict,
        _ => return None,
    };
    let http_only = object.get("httpOnly")?.as_bool()?;
    HelperCookie::new(name, same_site, http_only)
}

/// What one cookie helper audit line says about one (host, cookie) pair.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CookieAudit {
    /// Written for every pair before any cookie is set.
    Setting,
    /// Every cookie of the run was kept and read back.
    Set,
    /// The run failed, before or after setting.
    Failed(RunFault),
}

/// JSON for one cookie helper audit record: the host, the cookie name, and
/// `setting`, `set` or the fault code. The object has no field for the token.
pub fn encode_cookie_audit(host: &HelperHost, name: &str, result: CookieAudit) -> String {
    let mut object = Map::new();
    object.insert("host".to_owned(), Value::String(host.as_str().to_owned()));
    object.insert("cookie".to_owned(), Value::String(name.to_owned()));
    object.insert(
        "result".to_owned(),
        Value::String(match result {
            CookieAudit::Setting => "setting".to_owned(),
            CookieAudit::Set => "set".to_owned(),
            CookieAudit::Failed(fault) => fault.code().to_owned(),
        }),
    );
    object.insert(
        "initiator".to_owned(),
        Value::String("cookieHelper".to_owned()),
    );
    Value::Object(object).to_string()
}
