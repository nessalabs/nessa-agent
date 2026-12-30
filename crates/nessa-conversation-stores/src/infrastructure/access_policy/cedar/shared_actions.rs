use crate::application::AccessAction;

pub(super) const SHARED_ACTIONS: [AccessAction; 7] = [
    AccessAction::Read,
    AccessAction::ArtifactRead,
    AccessAction::Comment,
    AccessAction::ArtifactComment,
    AccessAction::Drive,
    AccessAction::ShareDrive,
    AccessAction::Settle,
];

pub(super) const SHARED_TURN_ACTIONS: [AccessAction; 11] = [
    AccessAction::ReadTurns,
    AccessAction::AskOwner,
    AccessAction::PublishFile,
    AccessAction::ChangesRead,
    AccessAction::ChangesGuideWrite,
    AccessAction::PlanWrite,
    AccessAction::ViewShow,
    AccessAction::Post,
    AccessAction::ProjectRulesRead,
    AccessAction::DecisionScreen,
    AccessAction::HelperContextRead,
];

pub(super) const BILLED_ACTIONS: [AccessAction; 12] = [
    AccessAction::Drive,
    AccessAction::Settle,
    AccessAction::ReadTurns,
    AccessAction::AskOwner,
    AccessAction::PublishFile,
    AccessAction::ChangesRead,
    AccessAction::ChangesGuideWrite,
    AccessAction::PlanWrite,
    AccessAction::ViewShow,
    AccessAction::Post,
    AccessAction::ProjectRulesRead,
    AccessAction::DecisionScreen,
];
