use nessa_agent_domain::agent_execution::prompts::ViewId;
use nessa_auth_ports::domain::{OrganizationId, PrincipalId};
use nessa_data::local::rusqlite::{params, Connection, OptionalExtension};

use super::{failed, unreadable, LocalChannelStore};
use crate::application::{ConversationError, ConversationFuture, ToolStore};
use crate::domain::{
    ChannelId, ProjectTool, StoredTools, SuggestionStands, ToolSuggestion, ToolWay, ToolWays,
};

type Person = (String, String);

fn person(organization: &OrganizationId, owner: &PrincipalId) -> Person {
    (organization.as_str().to_owned(), owner.as_str().to_owned())
}

fn level(channel: Option<&ChannelId>) -> String {
    channel.map_or_else(String::new, |channel| channel.as_str().to_owned())
}

fn tool_of(name: &str) -> Result<ProjectTool, ConversationError> {
    ProjectTool::parse(name).ok_or_else(|| unreadable("tool"))
}

fn names(tools: &[ProjectTool]) -> Result<String, ConversationError> {
    let names: Vec<_> = tools.iter().map(|tool| tool.as_str()).collect();
    serde_json::to_string(&names).map_err(|_| ConversationError::Metadata)
}

fn ways(
    connection: &Connection,
    (organization, owner): &Person,
    channel: &str,
) -> Result<ToolWays, ConversationError> {
    let mut statement = connection
        .prepare_cached(
            "SELECT tool, way FROM tool_ways \
             WHERE organization_id = ?1 AND owner_id = ?2 AND channel = ?3",
        )
        .map_err(failed)?;
    let rows = statement
        .query_map(params![organization, owner, channel], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(failed)?;
    let mut ways = ToolWays::default();
    for row in rows {
        let (tool, way) = row.map_err(failed)?;
        let way = ToolWay::parse(&way).ok_or_else(|| unreadable("tool"))?;
        ways = ways.with(tool_of(&tool)?, Some(way));
    }
    Ok(ways)
}

fn suggestion(
    connection: &Connection,
    (organization, owner): &Person,
    channel: &str,
) -> Result<Option<ToolSuggestion>, ConversationError> {
    let found = connection
        .query_row(
            "SELECT view, tools, stands FROM tool_suggestions \
             WHERE organization_id = ?1 AND owner_id = ?2 AND channel = ?3",
            params![organization, owner, channel],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            },
        )
        .optional()
        .map_err(failed)?;
    let Some((view, tools, stands)) = found else {
        return Ok(None);
    };
    let wrong = || unreadable("tool suggestion");
    let names: Vec<String> = serde_json::from_str(&tools).map_err(|_| wrong())?;
    Ok(Some(ToolSuggestion {
        view: ViewId::read(&view).ok_or_else(wrong)?,
        tools: names
            .iter()
            .map(|name| tool_of(name))
            .collect::<Result<_, _>>()?,
        stands: SuggestionStands::parse(&stands).ok_or_else(wrong)?,
    }))
}

fn write_way(
    connection: &Connection,
    (organization, owner): &Person,
    channel: &str,
    tool: ProjectTool,
    way: Option<ToolWay>,
) -> Result<(), ConversationError> {
    let written = match way {
        None => connection.execute(
            "DELETE FROM tool_ways \
             WHERE organization_id = ?1 AND owner_id = ?2 AND channel = ?3 AND tool = ?4",
            params![organization, owner, channel, tool.as_str()],
        ),
        Some(way) => connection.execute(
            "INSERT INTO tool_ways (organization_id, owner_id, channel, tool, way) \
             SELECT ?1, ?2, ?3, ?4, ?5 \
             WHERE ?3 = '' OR EXISTS (SELECT 1 FROM channels WHERE channel = ?3) \
             ON CONFLICT (organization_id, owner_id, channel, tool) \
             DO UPDATE SET way = excluded.way",
            params![organization, owner, channel, tool.as_str(), way.as_str()],
        ),
    }
    .map_err(failed)?;
    if way.is_some() && written == 0 {
        return Err(ConversationError::ChannelNotFound);
    }
    Ok(())
}

impl ToolStore for LocalChannelStore {
    fn tools(
        &self,
        organization: &OrganizationId,
        owner: &PrincipalId,
        channel: Option<&ChannelId>,
    ) -> ConversationFuture<'_, StoredTools> {
        let person = person(organization, owner);
        let channel = channel.map(|channel| channel.as_str().to_owned());
        self.run(move |connection| {
            let connection = &*connection.transaction().map_err(failed)?;
            let suggests = connection
                .query_row(
                    "SELECT suggests FROM tool_suggesters \
                     WHERE organization_id = ?1 AND owner_id = ?2",
                    params![person.0, person.1],
                    |row| row.get(0),
                )
                .optional()
                .map_err(failed)?;
            let (own, asked) = match &channel {
                Some(channel) => (
                    ways(connection, &person, channel)?,
                    suggestion(connection, &person, channel)?,
                ),
                None => (ToolWays::default(), None),
            };
            Ok(StoredTools {
                usual: ways(connection, &person, "")?,
                channel: own,
                suggests: suggests.unwrap_or(true),
                suggestion: asked,
            })
        })
    }

    fn set_tool_way(
        &self,
        organization: &OrganizationId,
        owner: &PrincipalId,
        channel: Option<&ChannelId>,
        tool: ProjectTool,
        way: Option<ToolWay>,
    ) -> ConversationFuture<'_, ()> {
        let (person, channel) = (person(organization, owner), level(channel));
        self.run(move |connection| write_way(connection, &person, &channel, tool, way))
    }

    fn set_suggests(
        &self,
        organization: &OrganizationId,
        owner: &PrincipalId,
        suggests: bool,
    ) -> ConversationFuture<'_, ()> {
        let person = person(organization, owner);
        self.run(move |connection| {
            connection
                .execute(
                    "INSERT INTO tool_suggesters (organization_id, owner_id, suggests) \
                     VALUES (?1, ?2, ?3) \
                     ON CONFLICT (organization_id, owner_id) \
                     DO UPDATE SET suggests = excluded.suggests",
                    params![person.0, person.1, suggests],
                )
                .map_err(failed)?;
            Ok(())
        })
    }

    fn set_suggestion(
        &self,
        organization: &OrganizationId,
        owner: &PrincipalId,
        channel: &ChannelId,
        suggestion: Option<ToolSuggestion>,
    ) -> ConversationFuture<'_, ()> {
        let (person, channel) = (person(organization, owner), channel.as_str().to_owned());
        self.run(move |connection| {
            let Some(asked) = suggestion else {
                connection
                    .execute(
                        "DELETE FROM tool_suggestions \
                         WHERE organization_id = ?1 AND owner_id = ?2 AND channel = ?3",
                        params![person.0, person.1, channel],
                    )
                    .map_err(failed)?;
                return Ok(());
            };
            let tools = names(&asked.tools)?;
            let written = connection
                .execute(
                    "INSERT INTO tool_suggestions \
                     (organization_id, owner_id, channel, view, tools, stands) \
                     SELECT ?1, ?2, ?3, ?4, ?5, ?6 \
                     WHERE EXISTS (SELECT 1 FROM channels WHERE channel = ?3) \
                     ON CONFLICT (organization_id, owner_id, channel) DO UPDATE \
                     SET view = excluded.view, tools = excluded.tools, stands = excluded.stands",
                    params![
                        person.0,
                        person.1,
                        channel,
                        asked.view.to_string(),
                        tools,
                        asked.stands.as_str()
                    ],
                )
                .map_err(failed)?;
            if written == 0 {
                return Err(ConversationError::ChannelNotFound);
            }
            Ok(())
        })
    }

    fn answer_suggestion(
        &self,
        organization: &OrganizationId,
        owner: &PrincipalId,
        channel: &ChannelId,
        view: ViewId,
        added: Vec<ProjectTool>,
    ) -> ConversationFuture<'_, bool> {
        let (person, channel) = (person(organization, owner), channel.as_str().to_owned());
        self.run(move |connection| {
            let transaction = connection.transaction().map_err(failed)?;
            let (stands, kept) = if added.is_empty() {
                (SuggestionStands::NotNow, None)
            } else {
                (SuggestionStands::Added, Some(names(&added)?))
            };
            let answered = transaction
                .execute(
                    "UPDATE tool_suggestions SET stands = ?5, tools = COALESCE(?6, tools) \
                     WHERE organization_id = ?1 AND owner_id = ?2 AND channel = ?3 \
                     AND view = ?4 AND stands IN ('showing', 'open')",
                    params![
                        person.0,
                        person.1,
                        channel,
                        view.to_string(),
                        stands.as_str(),
                        kept
                    ],
                )
                .map_err(failed)?;
            if answered == 0 {
                return Ok(false);
            }
            for tool in added {
                write_way(&transaction, &person, &channel, tool, Some(ToolWay::Always))?;
            }
            transaction.commit().map_err(failed)?;
            Ok(true)
        })
    }
}
