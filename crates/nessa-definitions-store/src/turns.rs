use nessa_data::local::rusqlite::{params, Connection, Row, Transaction};

use nessa_definitions::application::{
    KeptTurn, Numbers, Outcome, Page, StoreProblem, Turn, TurnsAsked, Used,
};
use nessa_definitions::domain::{DefinitionId, Exact, Kind, Owner};

use crate::rows::{damaged, one_more, page, unavailable};

fn signed(number: u64) -> i64 {
    i64::try_from(number).unwrap_or(i64::MAX)
}

fn unsigned(number: i64) -> Result<u64, StoreProblem> {
    u64::try_from(number).map_err(unavailable)
}

pub fn ended(
    transaction: &Transaction<'_>,
    owner: &Owner,
    used: &Used,
    turn: &Turn,
) -> Result<(), StoreProblem> {
    let added = transaction
        .execute(
            "INSERT INTO turns (organization, person, chat, turn, ended_at_ms, duration_ms, outcome,
                 error, model, input_tokens, output_tokens, tool_calls, tool_failures, tool_denials)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
             ON CONFLICT DO NOTHING",
            params![
                owner.organization,
                owner.person,
                turn.chat,
                turn.turn,
                signed(turn.ended_at_ms),
                signed(turn.duration_ms),
                turn.outcome.as_str(),
                turn.error,
                turn.model,
                turn.input_tokens.map(signed),
                turn.output_tokens.map(signed),
                signed(turn.tool_calls),
                signed(turn.tool_failures),
                signed(turn.tool_denials),
            ],
        )
        .map_err(unavailable)?;
    if added == 0 {
        return Ok(());
    }
    let number = transaction.last_insert_rowid();
    let agent = used.agent.iter().map(|agent| (Kind::Agent, agent));
    let skills = used.skills.iter().map(|skill| (Kind::Skill, skill));
    for (kind, Exact { name, version }) in agent.chain(skills) {
        transaction
            .execute(
                "INSERT INTO turn_uses (organization, person, kind, name, version, number)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    owner.organization,
                    owner.person,
                    kind.as_str(),
                    name.as_str(),
                    version,
                    number
                ],
            )
            .map_err(unavailable)?;
    }
    Ok(())
}

pub fn loaded(
    connection: &Connection,
    chat: &str,
    turn: &str,
    skill: &Exact,
) -> Result<(), StoreProblem> {
    connection
        .execute(
            "INSERT INTO skill_loads (chat, turn, name, times) VALUES (?1, ?2, ?3, 1)
             ON CONFLICT DO UPDATE SET times = times + 1",
            params![chat, turn, skill.name.as_str()],
        )
        .map_err(unavailable)?;
    Ok(())
}

fn columns<const N: usize>(row: &Row<'_>) -> Result<[i64; N], nessa_data::local::rusqlite::Error> {
    let mut found = [0; N];
    for (at, column) in found.iter_mut().enumerate() {
        *column = row.get(at)?;
    }
    Ok(found)
}

pub fn numbers(
    connection: &Connection,
    owner: &Owner,
    id: &DefinitionId,
    before: Option<u32>,
    most: usize,
) -> Result<Page<Numbers>, StoreProblem> {
    let mut statement = connection
        .prepare_cached(
            "SELECT u.version, COUNT(*), SUM(t.outcome = 'finished'), SUM(t.outcome = 'stopped'),
                 SUM(t.outcome = 'failed'), COUNT(l.times), SUM(t.duration_ms),
                 SUM(t.input_tokens IS NOT NULL OR t.output_tokens IS NOT NULL),
                 COALESCE(SUM(t.input_tokens), 0), COALESCE(SUM(t.output_tokens), 0),
                 SUM(t.tool_calls), SUM(t.tool_failures), SUM(t.tool_denials), MAX(t.ended_at_ms)
             FROM turn_uses u JOIN turns t USING (number)
             LEFT JOIN skill_loads l
                 ON u.kind = 'skill' AND l.chat = t.chat AND l.turn = t.turn AND l.name = u.name
             WHERE u.organization = ?1 AND u.person = ?2 AND u.kind = ?3 AND u.name = ?4
                 AND u.version < ?5
             GROUP BY u.version ORDER BY u.version DESC LIMIT ?6",
        )
        .map_err(unavailable)?;
    let rows = statement
        .query_map(
            params![
                owner.organization,
                owner.person,
                id.kind.as_str(),
                id.name.as_str(),
                before.map_or(i64::MAX, i64::from),
                one_more(most)
            ],
            columns::<14>,
        )
        .map_err(unavailable)?;
    page(rows, most, |row| {
        let mut found = [0; 14];
        for (to, from) in found.iter_mut().zip(row) {
            *to = unsigned(from)?;
        }
        let [version, turns, finished, stopped, failed, turns_loaded, duration_ms, turns_with_tokens, input_tokens, output_tokens, tool_calls, tool_failures, tool_denials, last_at_ms] =
            found;
        Ok(Numbers {
            version: u32::try_from(version).map_err(unavailable)?,
            turns,
            finished,
            stopped,
            failed,
            turns_loaded,
            duration_ms,
            turns_with_tokens,
            input_tokens,
            output_tokens,
            tool_calls,
            tool_failures,
            tool_denials,
            last_at_ms,
        })
    })
}

type TurnRow = (
    [i64; 8],
    String,
    String,
    String,
    Option<String>,
    Option<String>,
    Option<i64>,
    Option<i64>,
);

fn turn_row(row: &Row<'_>) -> Result<TurnRow, nessa_data::local::rusqlite::Error> {
    Ok((
        columns::<8>(row)?,
        row.get(8)?,
        row.get(9)?,
        row.get(10)?,
        row.get(11)?,
        row.get(12)?,
        row.get(13)?,
        row.get(14)?,
    ))
}

fn kept_turn(row: TurnRow) -> Result<KeptTurn, StoreProblem> {
    let (numbers, chat, turn, outcome, error, model, input_tokens, output_tokens) = row;
    let [number, version, loads, ended_at, duration, calls, failures, denials] = numbers;
    Ok(KeptTurn {
        number: unsigned(number)?,
        version: u32::try_from(version).map_err(unavailable)?,
        loads: unsigned(loads)?,
        turn: Turn {
            chat,
            turn,
            ended_at_ms: unsigned(ended_at)?,
            duration_ms: unsigned(duration)?,
            outcome: Outcome::read(&outcome).ok_or_else(damaged)?,
            error,
            model,
            input_tokens: input_tokens.map(unsigned).transpose()?,
            output_tokens: output_tokens.map(unsigned).transpose()?,
            tool_calls: unsigned(calls)?,
            tool_failures: unsigned(failures)?,
            tool_denials: unsigned(denials)?,
        },
    })
}

pub fn turns(
    connection: &Connection,
    owner: &Owner,
    id: &DefinitionId,
    asked: TurnsAsked,
) -> Result<Page<KeptTurn>, StoreProblem> {
    let mut statement = connection
        .prepare_cached(
            "SELECT t.number, u.version, COALESCE(l.times, 0), t.ended_at_ms, t.duration_ms,
                 t.tool_calls, t.tool_failures, t.tool_denials,
                 t.chat, t.turn, t.outcome, t.error, t.model, t.input_tokens, t.output_tokens
             FROM turn_uses u JOIN turns t USING (number)
             LEFT JOIN skill_loads l
                 ON u.kind = 'skill' AND l.chat = t.chat AND l.turn = t.turn AND l.name = u.name
             WHERE u.organization = ?1 AND u.person = ?2 AND u.kind = ?3 AND u.name = ?4
                 AND (?5 IS NULL OR u.version = ?5) AND u.number < ?6
             ORDER BY u.number DESC LIMIT ?7",
        )
        .map_err(unavailable)?;
    let rows = statement
        .query_map(
            params![
                owner.organization,
                owner.person,
                id.kind.as_str(),
                id.name.as_str(),
                asked.version,
                asked.before.map_or(i64::MAX, signed),
                one_more(asked.most)
            ],
            turn_row,
        )
        .map_err(unavailable)?;
    page(rows, asked.most, kept_turn)
}
