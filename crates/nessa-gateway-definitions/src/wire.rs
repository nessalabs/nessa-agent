use nessa_contract_work::methods::{
    DefinitionsGetError, DefinitionsListNumbersError, DefinitionsListTurnsError,
    DefinitionsListVersionsError, DefinitionsSaveError, DefinitionsSetArchivedError,
    DefinitionsSetInUseError,
};
use nessa_contract_work::shapes::{
    DefinitionChanged, DefinitionErrorCode, DefinitionFieldFate, DefinitionFieldReport,
    DefinitionFile, DefinitionFormat, DefinitionInvalidDetails, DefinitionKind, DefinitionNumbers,
    DefinitionProblem, DefinitionSummary, DefinitionTurn, DefinitionTurnOutcome, DefinitionVersion,
    DefinitionsConvertResult, DefinitionsGetResult, DefinitionsListNumbersResult,
    DefinitionsListResult, DefinitionsListTurnsResult, DefinitionsListVersionsResult,
};
use nessa_definitions::application::{
    ChangeProblem, Done, KeptTurn, Listed, Made, Numbers, Outcome, Page, Read,
};
use nessa_definitions::domain::{
    Converted, DefinitionId, Fate, Files, Format, Invalid, Kind, Name, Refusal, Why,
    MAX_FIELD_CHARACTERS, MAX_PATH_BYTES,
};
use nessa_gateway_frame::Refused;
use nessa_product_values::SharedRefusal;
use nessa_protocol::protocol::LISTED_ROOM_BYTES;
use serde::Serialize;

pub const PAGE: usize = 100;
pub const VERSIONS_PAGE: usize = 20;
pub const TURNS_PAGE: usize = 50;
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

pub fn files(files: Vec<DefinitionFile>) -> Result<Files, Invalid> {
    Files::new(files.into_iter().map(|file| (file.path, file.text)))
}

fn summary(listed: Listed) -> DefinitionSummary {
    DefinitionSummary {
        name: listed.id.name.as_str().into(),
        description: listed.description,
        latest: listed.versions.latest().into(),
        in_use: listed.versions.in_use().into(),
        archived: listed.versions.archived(),
        changed_at_ms: listed.changed_at_ms,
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
    let files = read.saved.files.iter();
    let files = files.map(|(path, text)| DefinitionFile {
        path: path.into(),
        text: text.into(),
    });
    DefinitionsGetResult {
        latest: read.about.versions.latest().into(),
        in_use: read.about.versions.in_use().into(),
        archived: read.about.versions.archived(),
        files: files.collect(),
        version: made(read.saved.made),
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

pub fn turned(turned: Converted, to: Format) -> Result<DefinitionsConvertResult, Invalid> {
    let fields = turned.report.into_iter().map(|told| DefinitionFieldReport {
        field: told.field,
        fate: match told.fate {
            Fate::Same => DefinitionFieldFate::Same,
            Fate::Changed => DefinitionFieldFate::Changed,
            Fate::KeptAside => DefinitionFieldFate::KeptAside,
            Fate::Dropped => DefinitionFieldFate::Dropped,
        },
    });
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
gives!(DefinitionsListVersionsError: DefinitionNotFound);
gives!(DefinitionsListNumbersError: DefinitionNotFound);
gives!(DefinitionsListTurnsError: DefinitionNotFound);
gives!(DefinitionsSetArchivedError: DefinitionNotFound);
gives!(DefinitionsSetInUseError: DefinitionNotFound, DefinitionVersionNotFound, DefinitionChanged, DefinitionArchived);

impl FromCode for DefinitionsSaveError {
    fn from_code(code: DefinitionErrorCode, details: Option<Invalid>) -> Option<Self> {
        match code {
            DefinitionErrorCode::DefinitionNotFound => Some(Self::DefinitionNotFound),
            DefinitionErrorCode::DefinitionSkillNotFound => Some(Self::DefinitionSkillNotFound),
            DefinitionErrorCode::DefinitionInvalid => {
                details.map(|why| Self::DefinitionInvalid(invalid(why)))
            }
            DefinitionErrorCode::DefinitionChanged => Some(Self::DefinitionChanged),
            DefinitionErrorCode::DefinitionArchived => Some(Self::DefinitionArchived),
            DefinitionErrorCode::DefinitionsFull => Some(Self::DefinitionsFull),
            DefinitionErrorCode::DefinitionVersionsFull => Some(Self::DefinitionVersionsFull),
            DefinitionErrorCode::DefinitionVersionNotFound => None,
        }
    }
}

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
