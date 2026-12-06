use super::IdentityError;

pub const MAX_ADDRESS_BYTES: usize = 255;

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct RelayAddress(Box<str>);

impl RelayAddress {
    pub fn new(value: impl Into<String>) -> Result<Self, IdentityError> {
        let value = value.into();
        if value.is_empty() {
            return Err(IdentityError::Empty {
                field: "relay address",
            });
        }
        if value.len() > MAX_ADDRESS_BYTES {
            return Err(IdentityError::TooLong {
                field: "relay address",
            });
        }
        let Some((host, port)) = value.rsplit_once(':') else {
            return Err(IdentityError::NotAnAddress);
        };
        let host_ok = !host.is_empty()
            && host
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b".-[]:".contains(&byte));
        let digits = (1..=5).contains(&port.len())
            && port.bytes().all(|byte| byte.is_ascii_digit())
            && !port.starts_with('0');
        if !host_ok || !digits || port.parse::<u16>().is_err() {
            return Err(IdentityError::NotAnAddress);
        }
        Ok(Self(value.into_boxed_str()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_is_a_host_and_a_port() {
        for good in ["127.0.0.1:7443", "replica-a.internal:443", "[::1]:9000"] {
            assert!(RelayAddress::new(good).is_ok(), "{good}");
        }
        for bad in [
            "",
            "host",
            "host:0",
            ":443",
            "host:port",
            "a b:1",
            "host:70000",
            "host:0443",
            "host:+443",
            "host:000443",
        ] {
            assert!(RelayAddress::new(bad).is_err(), "{bad}");
        }
    }
}
