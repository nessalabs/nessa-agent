use super::channel::ChannelId;
use super::settings_scope::SettingsScope;
use std::num::NonZeroU32;

const MIN_SECONDS: u64 = 1;
const MAX_SECONDS: u64 = 4_294_967_295;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VmLifetime {
    #[default]
    Unlimited,
    After(NonZeroU32),
}
impl VmLifetime {
    pub fn from_seconds(seconds: Option<u64>) -> Option<Self> {
        Some(match seconds {
            None => Self::Unlimited,
            Some(value) if (MIN_SECONDS..=MAX_SECONDS).contains(&value) => {
                Self::After(NonZeroU32::new(u32::try_from(value).ok()?)?)
            }
            Some(_) => return None,
        })
    }
    pub const fn seconds(self) -> Option<u32> {
        match self {
            Self::Unlimited => None,
            Self::After(seconds) => Some(seconds.get()),
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/conversation/vm_lifetime.rs"]
mod tests;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VmLifetimeSettings {
    scope: SettingsScope,
    default: VmLifetime,
    channel: Option<VmLifetime>,
}
impl VmLifetimeSettings {
    pub const fn global(default: VmLifetime) -> Self {
        Self {
            scope: SettingsScope::Global,
            default,
            channel: None,
        }
    }
    pub fn for_channel(
        channel: ChannelId,
        default: VmLifetime,
        override_lifetime: Option<VmLifetime>,
    ) -> Self {
        Self {
            scope: SettingsScope::Channel(channel),
            default,
            channel: override_lifetime,
        }
    }
    pub fn scope(&self) -> &SettingsScope {
        &self.scope
    }
    pub const fn default_lifetime(&self) -> VmLifetime {
        self.default
    }
    pub const fn channel_override(&self) -> Option<VmLifetime> {
        self.channel
    }
    pub fn effective(&self) -> VmLifetime {
        crate::settings::resolve_inherited(self.default, [self.channel])
    }
}
