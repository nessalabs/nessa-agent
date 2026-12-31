use nessa_contract_work::methods::{
    DefinitionsAddFoundError, DefinitionsGetError, DefinitionsListNumbersError,
    DefinitionsListTurnsError, DefinitionsListVersionsError, DefinitionsReadFileError,
    DefinitionsSaveError, DefinitionsSetArchivedError, DefinitionsSetInUseError,
    DefinitionsSetLookError,
};
use nessa_contract_work::shapes::{
    DefinitionChanged, DefinitionErrorCode, DefinitionFieldFate, DefinitionFieldReport,
    DefinitionFileAbout, DefinitionFileChange, DefinitionFormat, DefinitionFound,
    DefinitionFoundReady, DefinitionInvalidDetails, DefinitionKind, DefinitionLook,
    DefinitionNumbers, DefinitionProblem, DefinitionRuns, DefinitionSkill, DefinitionSource,
    DefinitionStanding, DefinitionSummary, DefinitionTurn, DefinitionTurnOutcome,
    DefinitionVersion, DefinitionsConvertResult, DefinitionsGetResult, DefinitionsListFoundResult,
    DefinitionsListNumbersResult, DefinitionsListResult, DefinitionsListTurnsResult,
    DefinitionsListVersionsResult, DefinitionsReadFileResult,
};
use nessa_definitions::application::{
    file_digests, ChangeProblem, Done, FileRead, Found, FoundPage, KeptTurn, Listed, Made, Numbers,
    Outcome, Page, Read, Standing,
};
use nessa_definitions::domain::{
    Converted, DefinitionId, Fate, Files, Format, Invalid, Kind, Look, Name, Piece, Refusal,
    Reported, Runs, SkillRef, Source, Why, MAX_FIELD_CHARACTERS, MAX_PATH_BYTES,
};
use nessa_gateway_frame::Refused;
use nessa_product_values::SharedRefusal;
use nessa_protocol::protocol::LISTED_ROOM_BYTES;
use serde::Serialize;

pub const PAGE: usize = 100;
pub const VERSIONS_PAGE: usize = 20;
pub const TURNS_PAGE: usize = 50;
pub const FOUND_PAGE: usize = 20;
pub const PART_JSON_BYTES: usize = 48 * 1024;
pub const MAX_ERROR_CHARACTERS: usize = 128;
pub const MAX_MODEL_CHARACTERS: usize = 256;

pub fn kind(kind: DefinitionKind) -> Kind {
    match kind {
        DefinitionKind::Agent => Kind::Agent,
        DefinitionKind::Skill => Kind::Skill,
    }
}

pub fn format(format: DefinitionFormat) -> Result<Format, SharedRefusal> {
    Format::named(format.as_str()).ok_or(SharedRefusal::InvalidRequest)
}

pub fn id(of: DefinitionKind, name: &str) -> Result<DefinitionId, SharedRefusal> {
    let name = Name::new(name).map_err(|_| SharedRefusal::InvalidRequest)?;
    let kind = kind(of);
    Ok(DefinitionId { kind, name })
}

pub fn number(number: u64) -> Result<u32, SharedRefusal> {
    u32::try_from(number).map_err(|_| SharedRefusal::InvalidRequest)
}

pub fn version(asked: u64) -> Result<u32, SharedRefusal> {
    match number(asked)? {
        0 => Err(SharedRefusal::InvalidRequest),
        version => Ok(version),
    }
}

pub fn bytes(asked: Option<u64>) -> Result<usize, SharedRefusal> {
    usize::try_from(asked.unwrap_or(0)).map_err(|_| SharedRefusal::InvalidRequest)
}

pub fn pieces(files: Vec<DefinitionFileChange>) -> Result<Vec<Piece>, SharedRefusal> {
    let piece = |file: DefinitionFileChange| {
        let kept = file.keep_start.is_some() || file.keep_end.is_some();
        if kept && file.text.is_none() {
            return Err(SharedRefusal::InvalidRequest);
        }
        Ok(Piece {
            path: file.path,
            text: file.text,
            start: bytes(file.keep_start)?,
            end: bytes(file.keep_end)?,
        })
    };
    files.into_iter().map(piece).collect()
}

pub fn runs_said(runs: DefinitionRuns) -> Result<Runs, SharedRefusal> {
    let skill = |skill: DefinitionSkill| {
        Ok(SkillRef {
            name: Name::new(&skill.name).map_err(|_| SharedRefusal::InvalidRequest)?,
            version: skill.version.map(version).transpose()?,
        })
    };
    Ok(Runs {
        agent: runs.agent,
        model: runs.model,
        effort: runs.effort,
        skills: runs
            .skills
            .into_iter()
            .map(skill)
            .collect::<Result<_, _>>()?,
    })
}

fn skills(skills: Vec<SkillRef>) -> Vec<DefinitionSkill> {
    let skill = |skill: SkillRef| DefinitionSkill {
        name: skill.name.as_str().into(),
        version: skill.version.map(u64::from),
    };
    skills.into_iter().map(skill).collect()
}

fn runs(runs: Runs) -> DefinitionRuns {
    DefinitionRuns {
        agent: runs.agent,
        model: runs.model,
        effort: runs.effort,
        skills: skills(runs.skills),
    }
}

fn look(look: &Look) -> DefinitionLook {
    DefinitionLook {
        color: look.color().into(),
        picture: look.picture().into(),
    }
}

fn summary(listed: Listed) -> DefinitionSummary {
    DefinitionSummary {
        name: listed.id.name.as_str().into(),
        description: listed.description,
        latest: listed.versions.latest().into(),
        in_use: listed.versions.in_use().into(),
        archived: listed.versions.archived(),
        changed_at_ms: listed.changed_at_ms,
        look: listed.look.as_ref().map(look),
        turns: listed.turns,
        runs: listed.runs.map(runs),
    }
}

fn fitting<Row, Item: Serialize>(page: Page<Row>, told: fn(Row) -> Item) -> (Vec<Item>, bool) {
    let mut left = LISTED_ROOM_BYTES;
    let mut items = Vec::new();
    for row in page.rows {
        let item = told(row);
        let bytes = serde_json::to_vec(&item).map_or(LISTED_ROOM_BYTES, |bytes| bytes.len() + 1);
        if bytes > left && !items.is_empty() {
            return (items, true);
        }
        left = left.saturating_sub(bytes);
        items.push(item);
    }
    (items, page.more)
}

pub fn listed(page: Page<Listed>) -> DefinitionsListResult {
    let (items, more) = fitting(page, summary);
    DefinitionsListResult { items, more }
}

fn made(made: Made) -> DefinitionVersion {
    DefinitionVersion {
        version: made.version.into(),
        digest: made.digest,
        note: made.note,
        saved_by: made.by,
        saved_at_ms: made.at_ms,
    }
}

pub fn versions(page: Page<Made>) -> DefinitionsListVersionsResult {
    let (items, more) = fitting(page, made);
    DefinitionsListVersionsResult { items, more }
}

fn numbers_of(numbers: Numbers) -> DefinitionNumbers {
    DefinitionNumbers {
        version: numbers.version.into(),
        turns: numbers.turns,
        finished: numbers.finished,
        stopped: numbers.stopped,
        failed: numbers.failed,
        turns_loaded: numbers.turns_loaded,
        duration_ms: numbers.duration_ms,
        turns_with_tokens: numbers.turns_with_tokens,
        input_tokens: numbers.input_tokens,
        output_tokens: numbers.output_tokens,
        tool_calls: numbers.tool_calls,
        tool_failures: numbers.tool_failures,
        tool_denials: numbers.tool_denials,
        last_at_ms: numbers.last_at_ms,
    }
}

pub fn numbers(page: Page<Numbers>) -> DefinitionsListNumbersResult {
    let (items, more) = fitting(page, numbers_of);
    DefinitionsListNumbersResult { items, more }
}

fn turn(kept: KeptTurn) -> DefinitionTurn {
    let KeptTurn {
        number,
        version,
        loads,
        turn,
    } = kept;
    DefinitionTurn {
        number,
        version: version.into(),
        session_id: turn.chat,
        turn_id: turn.turn,
        outcome: match turn.outcome {
            Outcome::Finished => DefinitionTurnOutcome::Finished,
            Outcome::Stopped => DefinitionTurnOutcome::Stopped,
            Outcome::Failed => DefinitionTurnOutcome::Failed,
        },
        error: turn
            .error
            .map(|error| clipped(&error, MAX_ERROR_CHARACTERS)),
        model: turn
            .model
            .map(|model| clipped(&model, MAX_MODEL_CHARACTERS)),
        ended_at_ms: turn.ended_at_ms,
        duration_ms: turn.duration_ms,
        input_tokens: turn.input_tokens,
        output_tokens: turn.output_tokens,
        tool_calls: turn.tool_calls,
        tool_failures: turn.tool_failures,
        tool_denials: turn.tool_denials,
        loads,
    }
}

pub fn turns(page: Page<KeptTurn>) -> DefinitionsListTurnsResult {
    let (items, more) = fitting(page, turn);
    DefinitionsListTurnsResult { items, more }
}

pub fn read(read: Read) -> DefinitionsGetResult {
    let files = file_digests(&read.saved.files);
    let files = files.map(|(path, bytes, digest)| DefinitionFileAbout {
        path: path.into(),
        bytes: bytes as u64,
        digest,
    });
    DefinitionsGetResult {
        latest: read.about.versions.latest().into(),
        in_use: read.about.versions.in_use().into(),
        archived: read.about.versions.archived(),
        files: files.collect(),
        version: made(read.saved.made),
        description: read.description,
        runs: read.runs.map(runs),
        body_at: read.body_at as u64,
    }
}

pub fn file_read(read: FileRead) -> DefinitionsReadFileResult {
    DefinitionsReadFileResult {
        text: read.part.text,
        bytes: read.bytes as u64,
        next: read.part.next.map(|next| next as u64),
    }
}

fn source(source: Source) -> DefinitionSource {
    match source {
        Source::Claude => DefinitionSource::Claude,
        Source::Codex => DefinitionSource::Codex,
        Source::Shared => DefinitionSource::Shared,
    }
}

fn one_found(Found { place, read }: Found) -> DefinitionFound {
    let (ready, problem) = match read {
        Err(why) => (None, Some(invalid(why))),
        Ok(usable) => (
            Some(DefinitionFoundReady {
                name: usable.id.name.as_str().into(),
                description: usable.description,
                standing: match usable.standing {
                    Standing::New => DefinitionStanding::New,
                    Standing::Changed => DefinitionStanding::Changed,
                    Standing::Same => DefinitionStanding::Same,
                },
                latest: usable.latest.into(),
                archived: usable.archived,
                fields: usable.report.into_iter().map(field).collect(),
                needs: skills(usable.needs),
                left_out: usable.left_out as u64,
            }),
            None,
        ),
    };
    DefinitionFound {
        id: place.written(),
        kind: match place.kind {
            Kind::Agent => DefinitionKind::Agent,
            Kind::Skill => DefinitionKind::Skill,
        },
        source: source(place.source),
        ready,
        problem,
    }
}

pub fn found(FoundPage { page, unread }: FoundPage) -> DefinitionsListFoundResult {
    let (items, more) = fitting(page, one_found);
    DefinitionsListFoundResult {
        items,
        more,
        unread: unread.into_iter().map(source).collect(),
    }
}

pub fn changed(done: Done) -> DefinitionChanged {
    DefinitionChanged {
        version: done.version.into(),
        latest: done.versions.latest().into(),
        in_use: done.versions.in_use().into(),
        archived: done.versions.archived(),
    }
}

fn field(told: Reported) -> DefinitionFieldReport {
    DefinitionFieldReport {
        field: told.field,
        fate: match told.fate {
            Fate::Same => DefinitionFieldFate::Same,
            Fate::Changed => DefinitionFieldFate::Changed,
            Fate::KeptAside => DefinitionFieldFate::KeptAside,
            Fate::Dropped => DefinitionFieldFate::Dropped,
        },
    }
}

pub fn turned(turned: Converted, to: Format) -> Result<DefinitionsConvertResult, Invalid> {
    let fields = turned.report.into_iter().map(field);
    let result = DefinitionsConvertResult {
        text: turned.text,
        fields: fields.collect(),
    };
    let alone = [(to.file().to_owned(), result.text.clone())];
    let bytes = serde_json::to_vec(&result).map_or(usize::MAX, |bytes| bytes.len());
    if Files::new(alone).is_err() || bytes > LISTED_ROOM_BYTES {
        return Err(Invalid::file(to.file(), Why::TooLarge));
    }
    Ok(result)
}

fn clipped(text: &str, most: usize) -> String {
    text.chars().take(most).collect()
}

pub fn invalid(why: Invalid) -> DefinitionInvalidDetails {
    DefinitionInvalidDetails {
        problem: match why.why {
            Why::Missing => DefinitionProblem::Missing,
            Why::Unreadable => DefinitionProblem::Unreadable,
            Why::Unknown => DefinitionProblem::UnknownField,
            Why::Path => DefinitionProblem::Path,
            Why::Twice => DefinitionProblem::Twice,
            Why::TooMany => DefinitionProblem::TooMany,
            Why::TooLarge => DefinitionProblem::TooLarge,
            Why::OtherName => DefinitionProblem::OtherName,
        },
        file: clipped(&why.file, MAX_PATH_BYTES),
        field: why.field.map(|field| clipped(&field, MAX_FIELD_CHARACTERS)),
    }
}

pub trait FromCode: Sized {
    fn from_code(code: DefinitionErrorCode, details: Option<Invalid>) -> Option<Self>;
}

macro_rules! gives {
    ($error:ident: $($code:ident),+) => {
        impl FromCode for $error {
            fn from_code(code: DefinitionErrorCode, _: Option<Invalid>) -> Option<Self> {
                match code {
                    $(DefinitionErrorCode::$code => Some(Self::$code),)+
                    _ => None,
                }
            }
        }
    };
}

gives!(DefinitionsGetError: DefinitionNotFound, DefinitionVersionNotFound);
gives!(DefinitionsReadFileError: DefinitionNotFound, DefinitionVersionNotFound);
gives!(DefinitionsSetLookError: DefinitionNotFound, DefinitionArchived);
gives!(DefinitionsListVersionsError: DefinitionNotFound);
gives!(DefinitionsListNumbersError: DefinitionNotFound);
gives!(DefinitionsListTurnsError: DefinitionNotFound);
gives!(DefinitionsSetArchivedError: DefinitionNotFound);
gives!(DefinitionsSetInUseError: DefinitionNotFound, DefinitionVersionNotFound, DefinitionChanged, DefinitionArchived);

macro_rules! gives_with_details {
    ($error:ident: $($code:ident),+) => {
        impl FromCode for $error {
            fn from_code(code: DefinitionErrorCode, details: Option<Invalid>) -> Option<Self> {
                match code {
                    DefinitionErrorCode::DefinitionInvalid => {
                        details.map(|why| Self::DefinitionInvalid(invalid(why)))
                    }
                    $(DefinitionErrorCode::$code => Some(Self::$code),)+
                    _ => None,
                }
            }
        }
    };
}

gives_with_details!(DefinitionsSaveError: DefinitionNotFound, DefinitionVersionNotFound, DefinitionSkillNotFound, DefinitionChanged, DefinitionArchived, DefinitionsFull, DefinitionVersionsFull);
gives_with_details!(DefinitionsAddFoundError: DefinitionNotFound, DefinitionSkillNotFound, DefinitionChanged, DefinitionArchived, DefinitionsFull, DefinitionVersionsFull);

pub fn refused<Error: FromCode>(why: ChangeProblem) -> Refused<Error> {
    let (code, details) = match why {
        ChangeProblem::RequestReused => return Refused::Shared(SharedRefusal::RequestReused),
        ChangeProblem::Unavailable(why) => {
            tracing::warn!(%why, "agents and skills could not be reached");
            return Refused::Shared(SharedRefusal::Unavailable);
        }
        ChangeProblem::NotFound => (DefinitionErrorCode::DefinitionNotFound, None),
        ChangeProblem::SkillNotFound => (DefinitionErrorCode::DefinitionSkillNotFound, None),
        ChangeProblem::Invalid(why) => (DefinitionErrorCode::DefinitionInvalid, Some(why)),
        ChangeProblem::TooManyDefinitions => (DefinitionErrorCode::DefinitionsFull, None),
        ChangeProblem::Refused(refusal) => (
            match refusal {
                Refusal::Moved { .. } => DefinitionErrorCode::DefinitionChanged,
                Refusal::NoSuchVersion => DefinitionErrorCode::DefinitionVersionNotFound,
                Refusal::Archived => DefinitionErrorCode::DefinitionArchived,
                Refusal::Full => DefinitionErrorCode::DefinitionVersionsFull,
            },
            None,
        ),
    };
    match Error::from_code(code, details) {
        Some(error) => Refused::Because(error),
        None => {
            tracing::error!(?code, "a refusal this method never gives");
            Refused::Shared(SharedRefusal::Unavailable)
        }
    }
}
