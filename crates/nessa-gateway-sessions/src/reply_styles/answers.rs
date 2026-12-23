use nessa_conversation::domain::{ReplyStyle, ReplyStyleSettings, RoleStyles, StyleRole};
use nessa_protocol::product::generated::{
    ReplyStyleChoice, ReplyStyleEffective, ReplyStyleMode, ReplyStyleRoles, ReplyStyles,
};

fn choice(style: &ReplyStyle) -> ReplyStyleChoice {
    let (mode, text) = match style {
        ReplyStyle::Plain => (ReplyStyleMode::Plain, None),
        ReplyStyle::Off => (ReplyStyleMode::Off, None),
        ReplyStyle::Custom(text) => (ReplyStyleMode::Custom, Some(text.as_str().to_owned())),
    };
    ReplyStyleChoice { mode, text }
}

fn roles(styles: &RoleStyles) -> ReplyStyleRoles {
    ReplyStyleRoles {
        coordinator: styles.get(StyleRole::Coordinator).map(choice),
        thread: styles.get(StyleRole::Thread).map(choice),
    }
}

pub(super) fn answer(settings: &ReplyStyleSettings) -> ReplyStyles {
    let channel = settings.scope().channel();
    ReplyStyles {
        channel_id: channel.map(|channel| channel.as_str().to_owned()),
        nessa: roles(settings.nessa()),
        channel: channel.map(|_| roles(settings.channel())),
        effective: ReplyStyleEffective {
            coordinator: choice(&settings.effective(StyleRole::Coordinator)),
            thread: choice(&settings.effective(StyleRole::Thread)),
        },
    }
}
