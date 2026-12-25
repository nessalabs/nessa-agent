use nessa_contract_sessions::shapes::{
    ReplyStyleChoice, ReplyStyleEffective, ReplyStyleMode, ReplyStyleRoles, ReplyStyles,
};
use nessa_conversation::domain::{ReplyStyle, ReplyStyleSettings, RoleStyles, StyleRole};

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
        session: styles.get(StyleRole::Thread).map(choice),
    }
}

pub(super) fn answer(settings: &ReplyStyleSettings) -> ReplyStyles {
    let channel = settings.scope().channel();
    ReplyStyles {
        project_id: channel.map(|channel| channel.as_str().to_owned()),
        nessa: roles(settings.nessa()),
        project: channel.map(|_| roles(settings.channel())),
        effective: ReplyStyleEffective {
            coordinator: choice(&settings.effective(StyleRole::Coordinator)),
            session: choice(&settings.effective(StyleRole::Thread)),
        },
    }
}
