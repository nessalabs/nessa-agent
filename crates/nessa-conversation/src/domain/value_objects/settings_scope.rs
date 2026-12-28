use super::channel::ChannelId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SettingsScope {
    Global,
    Channel(ChannelId),
}
impl SettingsScope {
    pub fn channel(&self) -> Option<&ChannelId> {
        match self {
            Self::Global => None,
            Self::Channel(channel) => Some(channel),
        }
    }
}
