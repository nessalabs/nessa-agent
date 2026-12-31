use nessa_agent_domain::model_metadata::value_objects::EffortLevel;
use nessa_auth_ports::domain::{OrganizationId, PrincipalId};
use nessa_conversation_core::ConversationId;
use nessa_data::local::rusqlite::{params, OptionalExtension};

use super::{failed, level, unreadable, LocalChannelStore};
use crate::application::{
    ConversationError, ConversationFuture, PinnedStart, ReplyStyleStore, SavedStart,
};
use crate::domain::{ChannelId, ReplyStyle, RoleStyles, StyleRole, StyleText};

fn style_columns(style: &ReplyStyle) -> (&'static str, Option<&str>) {
    match style {
        ReplyStyle::Plain => ("plain", None),
        ReplyStyle::Off => ("off", None),
        ReplyStyle::Custom(text) => ("custom", Some(text.as_str())),
    }
}

fn style_of(style: &str, text: Option<String>) -> Result<ReplyStyle, ConversationError> {
    match (style, text) {
        ("plain", None) => Ok(ReplyStyle::Plain),
        ("off", None) => Ok(ReplyStyle::Off),
        ("custom", Some(text)) => StyleText::new(&text)
            .filter(|read| read.as_str() == text)
            .map(ReplyStyle::Custom)
            .ok_or_else(|| unreadable("reply style")),
        _ => Err(unreadable("reply style")),
    }
}

impl ReplyStyleStore for LocalChannelStore {
    fn styles(
        &self,
        organization: &OrganizationId,
        owner: &PrincipalId,
        channel: Option<&ChannelId>,
    ) -> ConversationFuture<'_, RoleStyles> {
        let key = (
            organization.as_str().to_owned(),
            owner.as_str().to_owned(),
            channel.map_or_else(String::new, |channel| channel.as_str().to_owned()),
        );
        self.run(move |connection| {
            let mut statement = connection
                .prepare_cached(
                    "SELECT role, style, text FROM reply_styles \
                     WHERE organization_id = ?1 AND owner_id = ?2 AND channel = ?3",
                )
                .map_err(failed)?;
            let rows = statement
                .query_map(params![key.0, key.1, key.2], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, Option<String>>(2)?,
                    ))
                })
                .map_err(failed)?;
            let mut styles = RoleStyles::default();
            for row in rows {
                let (role, style, text) = row.map_err(failed)?;
                let role = StyleRole::parse(&role).ok_or_else(|| unreadable("reply style"))?;
                styles = styles.with(role, Some(style_of(&style, text)?));
            }
            Ok(styles)
        })
    }

    fn set_style(
        &self,
        organization: &OrganizationId,
        owner: &PrincipalId,
        channel: Option<&ChannelId>,
        role: StyleRole,
        choice: Option<ReplyStyle>,
    ) -> ConversationFuture<'_, ()> {
        let key = (
            organization.as_str().to_owned(),
            owner.as_str().to_owned(),
            channel.map_or_else(String::new, |channel| channel.as_str().to_owned()),
        );
        self.run(move |connection| {
            match &choice {
                None => connection.execute(
                    "DELETE FROM reply_styles \
                     WHERE organization_id = ?1 AND owner_id = ?2 AND channel = ?3 AND role = ?4",
                    params![key.0, key.1, key.2, role.as_str()],
                ),
                Some(style) => {
                    let (style, text) = style_columns(style);
                    connection.execute(
                        "INSERT INTO reply_styles (organization_id, owner_id, channel, role, style, text) \
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6) \
                         ON CONFLICT (organization_id, owner_id, channel, role) \
                         DO UPDATE SET style = excluded.style, text = excluded.text",
                        params![key.0, key.1, key.2, role.as_str(), style, text],
                    )
                }
            }
            .map_err(failed)?;
            Ok(())
        })
    }

    fn pin(&self, conversation: &ConversationId, start: PinnedStart) -> ConversationFuture<'_, ()> {
        let conversation = conversation.to_string();
        self.run(move |connection| {
            let (style, text) = style_columns(&start.style);
            let saved = start.saved.as_ref().map(serde_json::to_string);
            let saved = saved.transpose().map_err(|_| ConversationError::Metadata)?;
            connection
                .execute(
                    "INSERT INTO conversation_reply_styles \
                     (conversation, role, style, text, job, steps, effort, saved) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8) \
                     ON CONFLICT (conversation) DO UPDATE \
                     SET saved = excluded.saved, effort = excluded.effort \
                     WHERE saved IS NOT excluded.saved",
                    params![
                        conversation,
                        start.role.as_str(),
                        style,
                        text,
                        start.job,
                        start.steps,
                        start.effort.as_ref().map(EffortLevel::as_str),
                        saved
                    ],
                )
                .map_err(failed)?;
            Ok(())
        })
    }

    fn pinned(&self, conversation: &ConversationId) -> ConversationFuture<'_, Option<PinnedStart>> {
        let conversation = conversation.to_string();
        self.run(move |connection| {
            let found = connection
                .query_row(
                    "SELECT role, style, text, job, steps, effort, saved \
                     FROM conversation_reply_styles WHERE conversation = ?1",
                    [conversation],
                    |row| {
                        Ok((
                            row.get::<_, String>(0)?,
                            row.get::<_, String>(1)?,
                            row.get::<_, Option<String>>(2)?,
                            row.get::<_, Option<String>>(3)?,
                            row.get::<_, Option<String>>(4)?,
                            row.get::<_, Option<String>>(5)?,
                            row.get::<_, Option<String>>(6)?,
                        ))
                    },
                )
                .optional()
                .map_err(failed)?;
            found
                .map(|(role, style, text, job, steps, effort, saved)| {
                    let role = StyleRole::parse(&role).ok_or_else(|| unreadable("reply style"))?;
                    Ok(PinnedStart {
                        role,
                        style: style_of(&style, text)?,
                        job,
                        steps,
                        effort: effort.map(level).transpose()?,
                        saved: saved.map(saved_start).transpose()?,
                    })
                })
                .transpose()
        })
    }
}

fn saved_start(text: String) -> Result<SavedStart, ConversationError> {
    serde_json::from_str(&text).map_err(|_| unreadable("saved start"))
}
