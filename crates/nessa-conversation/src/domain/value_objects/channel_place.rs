use super::channel::{ChannelId, ChannelRefusal, MAX_CHANNEL_TWINS, MAX_TWIN_GATEWAY_BYTES};
pub const MAX_PLACE_VERSION: u64 = 9_007_199_254_740_991;

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PlaceBox(String);

impl PlaceBox {
    pub fn new(value: &str) -> Result<Self, ChannelRefusal> {
        match uuid::Uuid::parse_str(value) {
            Ok(parsed) if parsed.hyphenated().to_string() == value => Ok(Self(value.to_owned())),
            _ => Err(ChannelRefusal::Place),
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChannelTwin {
    box_id: PlaceBox,
    channel: ChannelId,
}

impl ChannelTwin {
    pub fn new(box_id: PlaceBox, channel: ChannelId) -> Result<Self, ChannelRefusal> {
        if channel.is_default() {
            return Err(ChannelRefusal::Place);
        }
        Ok(Self { box_id, channel })
    }

    pub fn box_id(&self) -> &PlaceBox {
        &self.box_id
    }

    pub fn channel(&self) -> &ChannelId {
        &self.channel
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChannelPlace {
    version: u64,
    home: Option<PlaceBox>,
    twins: Vec<ChannelTwin>,
}

impl Default for ChannelPlace {
    fn default() -> Self {
        Self::here()
    }
}

impl ChannelPlace {
    pub fn here() -> Self {
        Self {
            version: 0,
            home: None,
            twins: Vec::new(),
        }
    }

    pub fn new(
        version: u64,
        home: Option<PlaceBox>,
        twins: Vec<ChannelTwin>,
    ) -> Result<Self, ChannelRefusal> {
        let ordered = twins.windows(2).all(|pair| pair[0].box_id < pair[1].box_id);
        let home_is_a_twin = home
            .as_ref()
            .is_none_or(|home| twins.iter().any(|twin| &twin.box_id == home));
        if version > MAX_PLACE_VERSION
            || twins.len() > MAX_CHANNEL_TWINS
            || !ordered
            || !home_is_a_twin
        {
            return Err(ChannelRefusal::Place);
        }
        Ok(Self {
            version,
            home,
            twins,
        })
    }

    pub fn version(&self) -> u64 {
        self.version
    }

    pub fn home(&self) -> Option<&PlaceBox> {
        self.home.as_ref()
    }

    pub fn home_twin(&self) -> Option<&ChannelTwin> {
        let home = self.home.as_ref()?;
        self.twins.iter().find(|twin| &twin.box_id == home)
    }

    pub fn twins(&self) -> &[ChannelTwin] {
        &self.twins
    }

    pub fn homed(&self, home: Option<&ChannelTwin>) -> Result<Self, ChannelRefusal> {
        let mut twins = self.twins.clone();
        if let Some(twin) = home {
            twins.retain(|kept| kept.box_id != twin.box_id);
            twins.push(twin.clone());
            twins.sort_by(|left, right| left.box_id.cmp(&right.box_id));
        }
        Self::new(
            self.version.checked_add(1).ok_or(ChannelRefusal::Place)?,
            home.map(|twin| twin.box_id.clone()),
            twins,
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TwinOf {
    gateway: String,
    channel: ChannelId,
    coordinator: Option<nessa_conversation_core::ConversationId>,
    chat: Option<nessa_conversation_core::ConversationId>,
}

impl TwinOf {
    pub fn new(gateway: &str, channel: ChannelId) -> Result<Self, ChannelRefusal> {
        if gateway.is_empty()
            || gateway.len() > MAX_TWIN_GATEWAY_BYTES
            || gateway.chars().any(char::is_control)
        {
            return Err(ChannelRefusal::Place);
        }
        Ok(Self {
            gateway: gateway.to_owned(),
            channel,
            coordinator: None,
            chat: None,
        })
    }

    #[must_use]
    pub fn sharing(self, coordinator: Option<nessa_conversation_core::ConversationId>) -> Self {
        Self {
            coordinator,
            ..self
        }
    }

    #[must_use]
    pub fn made_for(self, chat: Option<nessa_conversation_core::ConversationId>) -> Self {
        Self { chat, ..self }
    }

    pub fn same_root(&self, other: &Self) -> bool {
        self.gateway == other.gateway && self.channel == other.channel && self.chat == other.chat
    }

    pub fn chat(&self) -> Option<&nessa_conversation_core::ConversationId> {
        self.chat.as_ref()
    }

    pub fn coordinator(&self) -> Option<&nessa_conversation_core::ConversationId> {
        self.coordinator.as_ref()
    }

    pub fn gateway(&self) -> &str {
        &self.gateway
    }

    pub fn channel(&self) -> &ChannelId {
        &self.channel
    }
}

#[cfg(test)]
#[path = "../../../tests/conversation/channel_place.rs"]
mod tests;
