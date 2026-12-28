use nessa_agent_domain::model_metadata::value_objects::EffortLevel;
use nessa_conversation::domain::{ChannelDefaults, StartableAgent, StartableModel};
use nessa_session_view::domain::{ConversationApprovalMode, ConversationModelId};
use nessa_types::agents::AgentId;

pub fn project() -> ChannelDefaults {
    ChannelDefaults {
        agent: AgentId::CLAUDE,
        model: ConversationModelId::new("claude-opus-5").unwrap(),
        mode: ConversationApprovalMode::Ask,
    }
}

pub fn offered() -> Vec<StartableAgent> {
    [
        (AgentId::CLAUDE, "claude-opus-5-6"),
        (AgentId::CODEX, "gpt-6.2-sol"),
    ]
    .into_iter()
    .map(|(agent, id)| {
        let model = ConversationModelId::new(id).unwrap();
        StartableAgent {
            agent,
            default_model: model.clone(),
            models: vec![StartableModel {
                model,
                name: id.to_owned(),
                listed: true,
                modes: vec![ConversationApprovalMode::Ask],
                efforts: ["medium", "high"]
                    .map(|level| EffortLevel::new(level.to_owned()).unwrap())
                    .to_vec(),
            }],
        }
    })
    .collect()
}
