pub const MAX_ORIGIN_BYTES: usize = 256;
const GITHUB: [&str; 3] = ["github.com", "www.github.com", "ssh.github.com"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Origin(String);

impl Origin {
    pub fn read(written: &str) -> Option<Self> {
        let written = written.trim();
        let plain = match written.split_once("://") {
            Some((_, rest)) => without_sign_in(rest),
            None => match written.split_once(':') {
                Some((host, path)) if host.contains('@') => {
                    format!("{}/{path}", without_sign_in(host))
                }
                _ => written.to_owned(),
            },
        };
        let plain = plain.split(['?', '#']).next()?.trim_end_matches('/');
        let plain = plain.strip_suffix(".git").unwrap_or(plain);
        let plain = match plain.split_once('/') {
            Some((host, path)) if GITHUB.iter().any(|its| host.eq_ignore_ascii_case(its)) => path,
            _ => plain,
        };
        let is_name = |part: &str| {
            !["", ".", ".."].contains(&part)
                && !part.contains(|each: char| {
                    each.is_control() || each.is_whitespace() || "\\:@".contains(each)
                })
        };
        let is_address = plain.len() <= MAX_ORIGIN_BYTES && !plain.starts_with(['~', '.']);
        (is_address && plain.split('/').all(is_name)).then(|| Self(plain.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn without_sign_in(address: &str) -> String {
    let (host, path) = match address.split_once('/') {
        Some((host, path)) => (host, Some(path)),
        None => (address, None),
    };
    let host = host.rsplit('@').next().unwrap_or(host);
    let host = host.split(':').next().unwrap_or(host);
    match path {
        Some(path) => format!("{host}/{path}"),
        None => host.to_owned(),
    }
}
