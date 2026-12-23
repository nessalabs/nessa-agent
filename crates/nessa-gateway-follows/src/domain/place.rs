/// How far a caller got, in words only the source that made it reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place(String);

impl Place {
    /// The longest place a client may send back, the gateway's name included.
    pub const MOST_BYTES: usize = 1024;

    pub fn new(place: impl Into<String>) -> Self {
        Self(place.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The gateway's own random name. No backup carries it, so a restored gateway
/// has another one and none of the places it gave before count.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GatewayName(String);

impl GatewayName {
    const BETWEEN: char = '.';

    /// `None` when `name` is empty or could be confused with a place.
    pub fn new(name: impl Into<String>) -> Option<Self> {
        let name = name.into();
        let plain = name.bytes().all(|byte| byte.is_ascii_alphanumeric());
        (plain && !name.is_empty()).then_some(Self(name))
    }

    /// The place as the client gets it. `None` when it is too long to come
    /// back.
    pub(crate) fn mark(&self, place: &Place) -> Option<Place> {
        let marked = format!("{}{}{}", self.0, Self::BETWEEN, place.0);
        (marked.len() <= Place::MOST_BYTES).then_some(Place(marked))
    }

    /// The source's own place, when this gateway gave it.
    pub(crate) fn unmark(&self, sent: &str) -> Option<Place> {
        if sent.len() > Place::MOST_BYTES {
            return None;
        }
        let (name, place) = sent.split_once(Self::BETWEEN)?;
        (name == self.0).then(|| Place(place.to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_follow_015_only_places_this_gateway_gave_count() {
        let name = GatewayName::new("a1").unwrap();
        let place = Place::new("7.b");
        let sent = name.mark(&place).unwrap();
        assert_eq!(sent.as_str(), "a1.7.b");
        assert_eq!(name.unmark(sent.as_str()), Some(place));
        assert_eq!(GatewayName::new("a2").unwrap().unmark(sent.as_str()), None);
        assert_eq!(name.unmark("a1"), None);
        assert_eq!(
            name.unmark(&format!("a1.{}", "x".repeat(Place::MOST_BYTES))),
            None
        );
        assert_eq!(name.mark(&Place::new("x".repeat(Place::MOST_BYTES))), None);
        assert_eq!(GatewayName::new(""), None);
        assert_eq!(GatewayName::new("a.b"), None);
    }
}
