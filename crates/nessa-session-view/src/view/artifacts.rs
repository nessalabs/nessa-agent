use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationArtifact {
    pub artifact_id: String,
    pub version: u32,
    pub source: ConversationArtifactSource,
    pub actor: ConversationArtifactActor,
    #[serde(rename = "recordedAtMs")]
    pub recorded_at: u64,
    #[serde(rename = "turnId", skip_serializing_if = "Option::is_none")]
    pub execution_id: Option<String>,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub digest: String,
    #[serde(rename = "mediaType")]
    pub mime_type: String,
    pub size: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub comment_id: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationArtifactSource {
    pub kind: ConversationArtifactSourceKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lease: Option<String>,
    #[serde(rename = "plugin", skip_serializing_if = "Option::is_none")]
    pub app: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationArtifactSourceKind {
    Lease,
    Person,
    #[serde(rename = "plugin")]
    App,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationArtifactActor {
    pub kind: ConversationArtifactActorKind,
    pub person: String,
    pub surface: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub person_name: Option<String>,
    #[serde(rename = "turnId", skip_serializing_if = "Option::is_none")]
    pub execution_id: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationArtifactActorKind {
    Person,
    Agent,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationSkippedAsk {
    pub tool_id: String,
    pub tool_name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationUploadedFile {
    pub digest: String,
    #[serde(rename = "mediaType")]
    pub mime_type: String,
    pub size: u64,
    pub name: String,
}
