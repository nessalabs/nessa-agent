use base64::{engine::general_purpose::STANDARD, Engine};
use serde::{Deserialize, Serialize};

pub const UPDATE_PART_BYTES: usize = 96 * 1024;

pub const MOST_UPDATE_BYTES: u64 = 1 << 30;

pub const UPDATE_SEND_DEADLINE: std::time::Duration = std::time::Duration::from_secs(600);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum FromGateway {
    VersionRefused {
        protocol: String,
    },
    Update {
        digest: String,
        size: u64,
        protocol: String,
    },
    UpdatePart {
        data: String,
    },
    UpdateEnd,
    UpdateRefused {
        reason: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum FromEnvironment {
    UpdateWanted {
        os: String,
        arch: String,
        libc: String,
    },
}

pub fn from_gateway(body: &[u8]) -> Option<FromGateway> {
    serde_json::from_slice(body).ok()
}

pub fn from_environment(body: &[u8]) -> Option<FromEnvironment> {
    serde_json::from_slice(body).ok()
}

pub fn encode<T: Serialize>(frame: &T) -> Result<Vec<u8>, crate::lease::FrameRefused> {
    crate::lease::encode(frame)
}

pub fn part(bytes: &[u8]) -> FromGateway {
    FromGateway::UpdatePart {
        data: STANDARD.encode(bytes),
    }
}

pub fn part_bytes(data: &str) -> Option<Vec<u8>> {
    STANDARD.decode(data).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn wire<T: Serialize>(frame: &T) -> Value {
        serde_json::to_value(frame).unwrap()
    }

    #[test]
    fn every_frame_keeps_its_shape() {
        assert_eq!(
            wire(&FromGateway::VersionRefused {
                protocol: "0123456789abcdef".into()
            }),
            json!({"type": "versionRefused", "protocol": "0123456789abcdef"})
        );
        assert_eq!(
            wire(&FromGateway::Update {
                digest: "ab".into(),
                size: 3,
                protocol: "cd".into()
            }),
            json!({"type": "update", "digest": "ab", "size": 3, "protocol": "cd"})
        );
        assert_eq!(
            wire(&part(b"abc")),
            json!({"type": "updatePart", "data": "YWJj"})
        );
        assert_eq!(wire(&FromGateway::UpdateEnd), json!({"type": "updateEnd"}));
        assert_eq!(
            wire(&FromGateway::UpdateRefused {
                reason: "platform".into()
            }),
            json!({"type": "updateRefused", "reason": "platform"})
        );
        assert_eq!(
            wire(&FromEnvironment::UpdateWanted {
                os: "linux".into(),
                arch: "x86_64".into(),
                libc: "gnu".into()
            }),
            json!({"type": "updateWanted", "os": "linux", "arch": "x86_64", "libc": "gnu"})
        );
    }

    #[test]
    fn a_reader_ignores_fields_it_does_not_know() {
        assert_eq!(
            from_gateway(br#"{"type":"versionRefused","protocol":"p","later":1}"#),
            Some(FromGateway::VersionRefused {
                protocol: "p".into()
            })
        );
        assert_eq!(
            from_environment(
                br#"{"type":"updateWanted","os":"linux","arch":"x86_64","libc":"gnu","more":true}"#
            ),
            Some(FromEnvironment::UpdateWanted {
                os: "linux".into(),
                arch: "x86_64".into(),
                libc: "gnu".into()
            })
        );
    }

    #[test]
    fn a_lease_frame_is_not_one_of_these() {
        assert_eq!(from_gateway(br#"{"type":"keepalive"}"#), None);
        assert_eq!(
            from_environment(br#"{"type":"hello","build":"1","protocol":"p","workspace":"/w"}"#),
            None
        );
    }

    #[test]
    fn a_part_carries_its_bytes_back() {
        let FromGateway::UpdatePart { data } = part(&[0, 1, 2, 255]) else {
            unreachable!()
        };
        assert_eq!(part_bytes(&data), Some(vec![0, 1, 2, 255]));
        assert_eq!(part_bytes("not base64!"), None);
    }

    #[test]
    fn a_full_part_fits_a_lease_frame() {
        encode(&part(&vec![7; UPDATE_PART_BYTES])).unwrap();
    }
}
