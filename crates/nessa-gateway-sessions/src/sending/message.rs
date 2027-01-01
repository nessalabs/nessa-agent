use std::ops::RangeInclusive;

use nessa_agent_domain::agent_execution::prompts::{ViewId, ViewPress, ViewVersion};
use nessa_contract_sessions::shapes::{
    ImageAttachment, LinkedFile, SavedVersion, SessionArtifactReference, SessionBase,
    SessionExpectedSelection, SessionScreenBody, SessionScreenReach, SessionScreenShown,
    SessionSendParams, SessionStart, SessionViewPress, SessionsCreateParams,
    SessionsGetReceiptParams, UploadedFileAttachment,
};
use nessa_conversation::application::{
    AskedStart, AskedVersion, Base, RequestedAgent, RequestedConversation, ScreenReach, SentFrom,
    SubmittedArtifact, SubmittedFile, SubmittedImage, SubmittedMessage, SubmittedScreen,
    SubmittedUpload,
};
use nessa_conversation::domain::{BranchWords, ChannelId};
use nessa_product_values::shapes::{ScreenMark, ScreenSpot};
use nessa_session_view::domain::ConversationModelId;
use nessa_types::agents::AgentId;
use nessa_workspace_windows::{
    limits::{MAX_STEPS, SPOTS, WIDTH},
    CardBody, Mark, MarkKind, ScreenShown, ScreenSpot as Spot,
};

use crate::running::mode;

pub(super) struct Malformed;

fn images(images: Vec<ImageAttachment>) -> Vec<SubmittedImage> {
    images
        .into_iter()
        .map(|image| SubmittedImage {
            digest: image.digest,
            media_type: image.media_type,
            size: image.size,
        })
        .collect()
}

fn uploads(uploads: Option<Vec<UploadedFileAttachment>>) -> Vec<SubmittedUpload> {
    uploads
        .unwrap_or_default()
        .into_iter()
        .map(|file| SubmittedUpload {
            digest: file.digest,
            media_type: file.media_type,
            size: file.size,
            name: file.name,
        })
        .collect()
}

fn files(files: Vec<LinkedFile>) -> Vec<SubmittedFile> {
    files
        .into_iter()
        .map(|file| SubmittedFile { path: file.path })
        .collect()
}

fn artifact(artifact: SessionArtifactReference) -> SubmittedArtifact {
    SubmittedArtifact {
        artifact: artifact.artifact_id,
        version: u32::try_from(artifact.version).unwrap_or(u32::MAX),
        quote: artifact.quote,
        comment: artifact.comment_id,
    }
}

fn press(press: SessionViewPress) -> Result<ViewPress, Malformed> {
    let view = ViewId::read(&press.view_id).ok_or(Malformed)?;
    let version = ViewVersion::read(&press.version).ok_or(Malformed)?;
    let pressed = ViewPress::new(view, version, &press.action).map_err(|_| Malformed)?;
    pressed.showing(press.words.as_deref()).or(Err(Malformed))
}

fn selection(
    expected: SessionExpectedSelection,
) -> Result<(AgentId, ConversationModelId), Malformed> {
    let agent = AgentId::parse(&expected.agent).ok_or(Malformed)?;
    let model = ConversationModelId::new(expected.model).map_err(|_| Malformed)?;
    Ok((agent, model))
}

pub(super) fn sent(
    params: SessionSendParams,
    client: Option<&str>,
    connection: u64,
) -> Result<SubmittedMessage, Malformed> {
    Ok(SubmittedMessage {
        person_words: Vec::new(),
        expected_ask_id: params.if_ask_id,
        returns_ask: params.returns_ask.unwrap_or(false),
        follow_up_of: params.follow_up_of,
        voice_grant_id: params.voice_grant_id,
        expected_selection: params.if_selection.map(selection).transpose()?,
        sent_from: client.map(|client| SentFrom {
            client: client.to_owned(),
            spoken: params.spoken.unwrap_or(false),
        }),
        uploads: uploads(params.uploads),
        text: params.text,
        images: images(params.attachments),
        files: files(params.files),
        artifact: params.artifact.map(artifact),
        press: params.press.map(press).transpose()?,
        screen: params
            .screen
            .map(|screen| {
                Ok::<_, Malformed>(SubmittedScreen {
                    app: screen.app,
                    reach: match screen.reach {
                        SessionScreenReach::Point => ScreenReach::Point,
                        SessionScreenReach::All => ScreenReach::All,
                    },
                    shown: screen.shown.map(shown).transpose()?,
                    missed: screen.missed.unwrap_or_default(),
                    connection,
                })
            })
            .transpose()?,
    })
}

fn shown(shown: SessionScreenShown) -> Result<ScreenShown, Malformed> {
    let spot = |ScreenSpot { x, y }| {
        let part = |at| u32::try_from(at).ok().filter(|at| *at <= SPOTS);
        let spot = |(x, y)| Spot { x, y };
        part(x).zip(part(y)).map(spot).ok_or(Malformed)
    };
    let within = |number: Option<u64>, allowed: RangeInclusive<u32>| {
        let number = number.map(u32::try_from).transpose().ok();
        let is_allowed = |number: &u32| allowed.contains(number);
        number
            .filter(|number| number.as_ref().is_none_or(is_allowed))
            .ok_or(Malformed)
    };
    let mark = |mark: ScreenMark| {
        Ok(Mark {
            kind: MarkKind::named(mark.kind.as_str()).ok_or(Malformed)?,
            from: spot(mark.from)?,
            to: spot(mark.to)?,
            label: mark.label,
        })
    };
    Ok(ScreenShown {
        text: shown.text,
        body: shown.body.map(|body| match body {
            SessionScreenBody::Drawing => CardBody::Drawing,
            SessionScreenBody::Trips => CardBody::Trips,
            SessionScreenBody::Question => CardBody::Question,
            SessionScreenBody::Click => CardBody::Click,
        }),
        at: shown.at.map(spot).transpose()?,
        marks: shown
            .marks
            .unwrap_or_default()
            .into_iter()
            .map(mark)
            .collect::<Result<_, _>>()?,
        step: within(shown.step, 1..=MAX_STEPS as u32)?,
        guess: within(shown.guess, 0..=WIDTH)?,
    })
}

pub(super) fn looked_up(params: SessionsGetReceiptParams) -> Result<SubmittedMessage, Malformed> {
    if asks_for_a_chat(&params) {
        return Err(Malformed);
    }
    Ok(SubmittedMessage {
        person_words: Vec::new(),
        expected_ask_id: params.if_ask_id,
        returns_ask: params.returns_ask.unwrap_or(false),
        follow_up_of: params.follow_up_of,
        voice_grant_id: None,
        expected_selection: None,
        sent_from: None,
        uploads: uploads(params.uploads),
        text: params.text.ok_or(Malformed)?,
        images: images(params.attachments.unwrap_or_default()),
        files: files(params.files.unwrap_or_default()),
        artifact: params.artifact.map(artifact),
        press: params.press.map(press).transpose()?,
        screen: None,
    })
}

pub(super) fn asks_for_a_chat(params: &SessionsGetReceiptParams) -> bool {
    params.agent.is_some()
        || params.model.is_some()
        || params.approval_mode.is_some()
        || params.environment.is_some()
        || params.base.is_some()
        || params.starts_with.is_some()
}

pub(super) fn says_something(params: &SessionsGetReceiptParams) -> bool {
    params.if_ask_id.is_some()
        || params.returns_ask.is_some()
        || params.follow_up_of.is_some()
        || params.text.is_some()
        || params.attachments.is_some()
        || params.files.is_some()
        || params.uploads.is_some()
        || params.press.is_some()
}

fn base(base: SessionBase) -> Result<Base, Malformed> {
    match (base.branch, base.own_copy) {
        (Some(branch), own_copy) => Ok(Base::Branch { branch, own_copy }),
        (None, true) => Ok(Base::ByItself),
        (None, false) => Err(Malformed),
    }
}

fn about(base: &SessionBase) -> Option<BranchWords> {
    BranchWords::of(base.about.as_deref()?)
}

fn starts_with(start: SessionStart) -> Result<AskedStart, Malformed> {
    let version =
        |asked: SavedVersion| AskedVersion::new(asked.name, asked.version).ok_or(Malformed);
    let agent = start.agent.map(version).transpose()?;
    let skills = start.skills.unwrap_or_default().into_iter().map(version);
    AskedStart::new(agent, skills.collect::<Result<_, _>>()?).ok_or(Malformed)
}

fn agent(name: &str) -> RequestedAgent {
    AgentId::parse(name).map_or(RequestedAgent::Unknown, RequestedAgent::Known)
}

fn project(id: Option<String>) -> Result<Option<ChannelId>, Malformed> {
    id.as_deref()
        .map(ChannelId::new)
        .transpose()
        .map_err(|_| Malformed)
}

pub(super) fn wanted(params: SessionsCreateParams) -> Result<RequestedConversation, Malformed> {
    Ok(RequestedConversation {
        agent: params.agent.as_deref().map(agent),
        model: params.model,
        approval_mode: params.approval_mode.map(mode),
        environment: params.environment,
        channel: project(params.project_id)?,
        about: params.base.as_ref().and_then(about),
        base: params.base.map(base).transpose()?,
        starts_with: params.starts_with.map(starts_with).transpose()?,
        ..RequestedConversation::default()
    })
}

pub(super) fn wanted_before(
    params: SessionsGetReceiptParams,
) -> Result<RequestedConversation, Malformed> {
    if params.turn_id.is_some() || says_something(&params) {
        return Err(Malformed);
    }
    wanted(SessionsCreateParams {
        session_id: params.session_id,
        request_id: params.of_request_id,
        agent: params.agent,
        model: params.model,
        approval_mode: params.approval_mode,
        environment: params.environment,
        project_id: params.project_id,
        base: params.base,
        starts_with: params.starts_with,
    })
}
