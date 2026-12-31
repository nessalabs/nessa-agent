use ring::hmac;
use sha2::{Digest, Sha256};

use crate::hex;

pub const ALGORITHM: &str = "AWS4-HMAC-SHA256";

pub struct Signing<'a> {
    pub access_key: &'a str,
    pub secret_key: &'a str,
    pub region: &'a str,
    pub service: &'a str,
    pub amz_date: &'a str,
}

pub struct Request<'a> {
    pub method: &'a str,
    pub path: &'a str,
    pub query: &'a str,
    pub headers: &'a [(&'a str, &'a str)],
    pub payload: &'a [u8],
}

pub fn percent_encode(text: &str) -> String {
    let mut encoded = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            encoded.push(char::from(byte));
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

pub fn percent_decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        match bytes[at] {
            b'%' => {
                let pair = text.get(at + 1..at + 3)?;
                decoded.push(u8::from_str_radix(pair, 16).ok()?);
                at += 3;
            }
            b'+' => {
                decoded.push(b' ');
                at += 1;
            }
            byte => {
                decoded.push(byte);
                at += 1;
            }
        }
    }
    String::from_utf8(decoded).ok()
}

pub fn form(pairs: &[(String, String)]) -> String {
    let mut pairs: Vec<&(String, String)> = pairs.iter().collect();
    pairs.sort();
    pairs
        .iter()
        .map(|(name, value)| format!("{}={}", percent_encode(name), percent_encode(value)))
        .collect::<Vec<_>>()
        .join("&")
}

pub fn amz_date(unix_seconds: i64) -> Option<String> {
    let at = time::OffsetDateTime::from_unix_timestamp(unix_seconds).ok()?;
    Some(format!(
        "{:04}{:02}{:02}T{:02}{:02}{:02}Z",
        at.year(),
        u8::from(at.month()),
        at.day(),
        at.hour(),
        at.minute(),
        at.second()
    ))
}

fn mac(key: &[u8], text: &str) -> Vec<u8> {
    hmac::sign(&hmac::Key::new(hmac::HMAC_SHA256, key), text.as_bytes())
        .as_ref()
        .to_vec()
}

fn signed_header_names(headers: &[(&str, &str)]) -> (String, String) {
    let mut headers: Vec<(String, String)> = headers
        .iter()
        .map(|(name, value)| {
            (
                name.to_ascii_lowercase(),
                value.split_whitespace().collect::<Vec<_>>().join(" "),
            )
        })
        .collect();
    headers.sort();
    let canonical = headers
        .iter()
        .map(|(name, value)| format!("{name}:{value}\n"))
        .collect();
    let names = headers
        .iter()
        .map(|(name, _)| name.as_str())
        .collect::<Vec<_>>()
        .join(";");
    (canonical, names)
}

pub const UNSIGNED_PAYLOAD: &str = "UNSIGNED-PAYLOAD";

fn sign(signing: &Signing<'_>, canonical: &str) -> (String, String) {
    let scope = scope(signing);
    let date = &signing.amz_date[..signing.amz_date.len().min(8)];
    let to_sign = format!(
        "{ALGORITHM}\n{}\n{scope}\n{}",
        signing.amz_date,
        hex(&Sha256::digest(canonical.as_bytes()))
    );
    let mut key = mac(format!("AWS4{}", signing.secret_key).as_bytes(), date);
    for part in [signing.region, signing.service, "aws4_request"] {
        key = mac(&key, part);
    }
    (hex(&mac(&key, &to_sign)), scope)
}

fn scope(signing: &Signing<'_>) -> String {
    let date = &signing.amz_date[..signing.amz_date.len().min(8)];
    format!("{date}/{}/{}/aws4_request", signing.region, signing.service)
}

fn signature_with_digest(
    signing: &Signing<'_>,
    request: &Request<'_>,
    payload_digest: &str,
) -> (String, String) {
    let (canonical_headers, names) = signed_header_names(request.headers);
    let canonical = format!(
        "{}\n{}\n{}\n{}\n{}\n{payload_digest}",
        request.method, request.path, request.query, canonical_headers, names
    );
    sign(signing, &canonical)
}

pub fn signature(signing: &Signing<'_>, request: &Request<'_>) -> (String, String) {
    let digest = hex(&Sha256::digest(request.payload));
    signature_with_digest(signing, request, &digest)
}

pub struct Presign<'a> {
    pub method: &'a str,
    pub host: &'a str,
    pub path: &'a str,
    pub expires_seconds: u64,
    pub session_token: Option<&'a str>,
}

pub fn presigned_query(signing: &Signing<'_>, presign: &Presign<'_>) -> String {
    let mut pairs = vec![
        ("X-Amz-Algorithm".to_owned(), ALGORITHM.to_owned()),
        (
            "X-Amz-Credential".to_owned(),
            format!("{}/{}", signing.access_key, scope(signing)),
        ),
        ("X-Amz-Date".to_owned(), signing.amz_date.to_owned()),
        (
            "X-Amz-Expires".to_owned(),
            presign.expires_seconds.to_string(),
        ),
        ("X-Amz-SignedHeaders".to_owned(), "host".to_owned()),
    ];
    if let Some(token) = presign.session_token {
        pairs.push(("X-Amz-Security-Token".to_owned(), token.to_owned()));
    }
    let query = form(&pairs);
    let canonical = format!(
        "{}\n{}\n{query}\nhost:{}\n\nhost\n{UNSIGNED_PAYLOAD}",
        presign.method, presign.path, presign.host
    );
    let (signature, _) = sign(signing, &canonical);
    format!("{query}&X-Amz-Signature={signature}")
}

pub fn path_encode(path: &str) -> String {
    path.split('/')
        .map(percent_encode)
        .collect::<Vec<_>>()
        .join("/")
}

pub fn authorization_with_digest(
    signing: &Signing<'_>,
    request: &Request<'_>,
    payload_digest: &str,
) -> String {
    let (signature, scope) = signature_with_digest(signing, request, payload_digest);
    let (_, names) = signed_header_names(request.headers);
    format!(
        "{ALGORITHM} Credential={}/{scope}, SignedHeaders={names}, Signature={signature}",
        signing.access_key
    )
}

pub fn authorization(signing: &Signing<'_>, request: &Request<'_>) -> String {
    let digest = hex(&Sha256::digest(request.payload));
    authorization_with_digest(signing, request, &digest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_esbx_006_the_published_signature_example() {
        let signing = Signing {
            access_key: "AKIDEXAMPLE",
            secret_key: "wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY",
            region: "us-east-1",
            service: "iam",
            amz_date: "20150830T123600Z",
        };
        let request = Request {
            method: "GET",
            path: "/",
            query: "Action=ListUsers&Version=2010-05-08",
            headers: &[
                (
                    "Content-Type",
                    "application/x-www-form-urlencoded; charset=utf-8",
                ),
                ("Host", "iam.amazonaws.com"),
                ("X-Amz-Date", "20150830T123600Z"),
            ],
            payload: b"",
        };
        assert_eq!(
            authorization(&signing, &request),
            "AWS4-HMAC-SHA256 Credential=AKIDEXAMPLE/20150830/us-east-1/iam/aws4_request, \
             SignedHeaders=content-type;host;x-amz-date, \
             Signature=5d672d79c15b13162d9279b0855cfba6789a8edb4c82c400e06b5924a6f2b5d7"
        );
    }

    #[test]
    fn spec_hcmp_002_the_published_presigned_url_example() {
        let signing = Signing {
            access_key: "AKIAIOSFODNN7EXAMPLE",
            secret_key: "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY",
            region: "us-east-1",
            service: "s3",
            amz_date: "20130524T000000Z",
        };
        let query = presigned_query(
            &signing,
            &Presign {
                method: "GET",
                host: "examplebucket.s3.amazonaws.com",
                path: "/test.txt",
                expires_seconds: 86400,
                session_token: None,
            },
        );
        assert_eq!(
            query,
            "X-Amz-Algorithm=AWS4-HMAC-SHA256\
             &X-Amz-Credential=AKIAIOSFODNN7EXAMPLE%2F20130524%2Fus-east-1%2Fs3%2Faws4_request\
             &X-Amz-Date=20130524T000000Z&X-Amz-Expires=86400&X-Amz-SignedHeaders=host\
             &X-Amz-Signature=aeeed9bbccd4d02ee5c0109b86d86835f995330da4c265957d157751f604d404"
        );
        assert_eq!(path_encode("/d_acme/a b/c+d"), "/d_acme/a%20b/c%2Bd");
    }

    #[test]
    fn a_date_reads_as_the_basic_iso_form() {
        assert_eq!(amz_date(1_440_938_160).as_deref(), Some("20150830T123600Z"));
        assert_eq!(amz_date(0).as_deref(), Some("19700101T000000Z"));
    }

    #[test]
    fn every_byte_outside_the_unreserved_set_is_escaped_and_reads_back() {
        let text = "a b+c/d=e&f~g_h-i.j%é\n\"'";
        let encoded = percent_encode(text);
        assert!(encoded
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_.~%".contains(&byte)));
        assert_eq!(percent_decode(&encoded).as_deref(), Some(text));
        assert_eq!(percent_decode("%zz"), None);
        assert_eq!(percent_decode("%4"), None);
    }

    #[test]
    fn a_form_is_sorted_by_name() {
        assert_eq!(
            form(&[
                ("b".to_owned(), "2".to_owned()),
                ("a".to_owned(), "1 2".to_owned())
            ]),
            "a=1%202&b=2"
        );
    }
}
