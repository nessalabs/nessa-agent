use nessa_account_key::application::KeySecret;
use nessa_cloud_contract::{ChangePart, KeyRef, LiveContent};
use nessa_cloud_sealing::{
    from_text, open_content, seal_content, to_text, Entropy, Field, SealingProblem,
};
use ring::digest::{digest, SHA256};
use std::ops::Deref;
use zeroize::Zeroizing;

pub type Bytes = Zeroizing<Vec<u8>>;

#[derive(Clone, Copy, Debug)]
pub enum Cover<'a> {
    Change {
        room: &'a str,
        request: &'a str,
        part: ChangePart,
    },
    Signal {
        room: &'a str,
        connection: &'a str,
    },
    Saved {
        room: &'a str,
        request: &'a str,
    },
}

pub(crate) const fn part_name(part: ChangePart) -> &'static str {
    match part {
        ChangePart::Content => "content",
        ChangePart::Action => "action",
        ChangePart::Comment => "comment",
    }
}

impl Cover<'_> {
    fn fields(&self) -> Vec<Field<'_>> {
        match self {
            Self::Change {
                room,
                request,
                part,
            } => vec![
                Field::Text("live_change"),
                Field::Text(room),
                Field::Text(request),
                Field::Text(part_name(*part)),
            ],
            Self::Signal { room, connection } => vec![
                Field::Text("live_signal"),
                Field::Text(room),
                Field::Text(connection),
            ],
            Self::Saved { room, request } => vec![
                Field::Text("live_saved_copy"),
                Field::Text(room),
                Field::Text(request),
            ],
        }
    }

    pub fn seal_bytes(
        &self,
        entropy: &dyn Entropy,
        key: Option<&KeySecret>,
        plain: &[u8],
    ) -> Result<Vec<u8>, SealingProblem> {
        match key {
            None => Ok(plain.to_vec()),
            Some(key) => seal_content(entropy, &key.secret, &key.key, &self.fields(), plain),
        }
    }

    pub fn open_bytes(
        &self,
        key: Option<&KeySecret>,
        stored: &[u8],
    ) -> Result<Bytes, SealingProblem> {
        match key {
            None => Ok(Zeroizing::new(stored.to_vec())),
            Some(key) => open_content(&key.secret, &key.key, &self.fields(), stored),
        }
    }
}

pub fn seal(
    entropy: &dyn Entropy,
    key: Option<&KeySecret>,
    cover: Cover<'_>,
    plain: &[u8],
) -> Result<LiveContent, SealingProblem> {
    let data = to_text(&cover.seal_bytes(entropy, key, plain)?);
    Ok(match key {
        None => LiveContent::Open { data },
        Some(key) => LiveContent::Locked {
            key: key.key.clone(),
            sealed: data,
        },
    })
}

pub fn open(
    key_of: impl Fn(&KeyRef) -> Option<KeySecret>,
    cover: Cover<'_>,
    content: &LiveContent,
) -> Result<Bytes, SealingProblem> {
    match content {
        LiveContent::Open { data } => cover.open_bytes(None, from_text(data)?.deref()),
        LiveContent::Locked { key, sealed } => {
            let secret = key_of(key).ok_or(SealingProblem::CannotOpen)?;
            cover.open_bytes(Some(&secret), from_text(sealed)?.deref())
        }
    }
}

#[must_use]
pub fn digest_of(bytes: &[u8]) -> String {
    digest(&SHA256, bytes)
        .as_ref()
        .iter()
        .fold(String::from("sha256:"), |text, byte| {
            format!("{text}{byte:02x}")
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn spec_shareddoc_011_locked_content_is_bound_as_the_contract_says() {
        let vectors = include_str!("../../../nessa-cloud-contract/generated/vectors.json");
        let vectors: Value = serde_json::from_str(vectors).unwrap();
        let bound = &vectors["live"]["bindings"];
        let text = |name: &str| bound[name].as_str().unwrap().to_owned();
        let (room, request, connection) = (text("room"), text("request"), text("sender"));
        let (room, request, connection) = (&*room, &*request, &*connection);
        let part = serde_json::from_value(bound["part"].clone()).unwrap();
        let covers = [
            (
                "changeFields",
                Cover::Change {
                    room,
                    request,
                    part,
                },
            ),
            ("signalFields", Cover::Signal { room, connection }),
            ("savedCopyFields", Cover::Saved { room, request }),
        ];
        for (name, cover) in covers {
            let wanted: Vec<&str> = bound[name]
                .as_array()
                .unwrap()
                .iter()
                .map(|field| field.as_str().unwrap())
                .collect();
            let fields = cover.fields();
            let fields = fields.iter().map(|field| match field {
                Field::Text(text) => *text,
                _ => panic!("{name} has a field that is not text"),
            });
            assert_eq!(fields.collect::<Vec<_>>(), wanted, "{name}");
        }
    }
}
