use super::ScorecardSteerPlace;
use nessa_auth_core::{Owner, OwnerRef};
use nessa_conversation_core::scorecard::{
    ScorecardAccessFacts, ScorecardAction, ScorecardCallerKind, ScorecardOwnerKind,
    ScorecardSendPlace,
};

#[derive(Clone, Debug)]
pub struct ScorecardCallerFacts {
    pub caller_id: String,
    pub caller_organization: String,
    pub caller_kind: ScorecardCallerKind,
    pub member_groups: Vec<String>,
    pub grant_capabilities: Vec<String>,
    pub grant_binding_owner: Option<String>,
    pub app_acts_for: Option<String>,
    pub app_rights: Vec<String>,
    pub catalogue_owner_id: String,
}

impl ScorecardCallerFacts {
    pub fn with_project_eval_rights(mut self) -> Self {
        if self
            .app_rights
            .iter()
            .any(|r| r == "projects.change.everywhere")
            && !self
                .app_rights
                .iter()
                .any(|r| r == "sessions.change.everywhere")
        {
            self.app_rights
                .push("sessions.change.everywhere".to_owned());
        }
        self
    }

    pub fn into_personal_eval_access_facts(self) -> ScorecardAccessFacts {
        let cat = self.catalogue_owner_id.clone();
        let org = self.caller_organization.clone();
        ScorecardAccessFacts {
            caller_id: self.caller_id,
            caller_organization: org.clone(),
            caller_app_namespace: "nessa".to_owned(),
            caller_kind: self.caller_kind,
            member_groups: self.member_groups,
            grant_capabilities: self.grant_capabilities,
            grant_binding_owner: None,
            app_acts_for: self.app_acts_for,
            app_rights: self.app_rights,
            target_id: cat.clone(),
            target_organization: org,
            target_app_namespace: "nessa".to_owned(),
            target_owner_kind: ScorecardOwnerKind::Person,
            target_owner_id: cat.clone(),
            target_deleted: false,
            target_decision_helper: false,
            target_made_for: None,
            project_owner_kind: None,
            project_owner_id: None,
            send_place: Some(ScorecardSendPlace::Everywhere),
            catalogue_owner_id: Some(cat),
        }
    }

    pub fn into_project_eval_access_facts(
        self,
        project_id: &str,
        project_org: &str,
        proj_owner_kind: ScorecardOwnerKind,
        proj_owner_id: String,
    ) -> ScorecardAccessFacts {
        ScorecardAccessFacts {
            caller_id: self.caller_id,
            caller_organization: self.caller_organization,
            caller_app_namespace: "nessa".to_owned(),
            caller_kind: self.caller_kind,
            member_groups: self.member_groups,
            grant_capabilities: self.grant_capabilities,
            grant_binding_owner: None,
            app_acts_for: self.app_acts_for,
            app_rights: self.app_rights,
            target_id: project_id.to_owned(),
            target_organization: project_org.to_owned(),
            target_app_namespace: "nessa".to_owned(),
            target_owner_kind: proj_owner_kind,
            target_owner_id: proj_owner_id.clone(),
            target_deleted: false,
            target_decision_helper: false,
            target_made_for: None,
            project_owner_kind: Some(proj_owner_kind),
            project_owner_id: Some(proj_owner_id),
            send_place: Some(ScorecardSendPlace::Project),
            catalogue_owner_id: Some(self.catalogue_owner_id),
        }
    }
}

pub struct ScorecardSessionTargetFacts<'a> {
    pub action: ScorecardAction,
    pub send_place: Option<ScorecardSteerPlace>,
    pub session_id: &'a str,
    pub project_id: &'a str,
    pub target_organization: &'a str,
    pub target_owner: (ScorecardOwnerKind, String),
    pub project_owner: (ScorecardOwnerKind, String),
    pub target_deleted: bool,
    pub target_decision_helper: bool,
    pub target_made_for: Option<String>,
}

pub fn build_session_scorecard_access_facts(
    caller: ScorecardCallerFacts,
    target: ScorecardSessionTargetFacts<'_>,
) -> ScorecardAccessFacts {
    let (target_owner_kind, target_owner_id) = target.target_owner;
    let (proj_owner_kind, proj_owner_id) = target.project_owner;
    let (target_id, res_owner_kind, res_owner_id) = match target.action {
        ScorecardAction::SteersProject => (
            target.project_id.to_owned(),
            proj_owner_kind,
            proj_owner_id.clone(),
        ),
        ScorecardAction::SteersEverywhere => (
            caller.catalogue_owner_id.clone(),
            ScorecardOwnerKind::Person,
            caller.catalogue_owner_id.clone(),
        ),
        _ => (
            target.session_id.to_owned(),
            target_owner_kind,
            target_owner_id,
        ),
    };
    ScorecardAccessFacts {
        caller_id: caller.caller_id,
        caller_organization: caller.caller_organization,
        caller_app_namespace: "nessa".to_owned(),
        caller_kind: caller.caller_kind,
        member_groups: caller.member_groups,
        grant_capabilities: caller.grant_capabilities,
        grant_binding_owner: caller.grant_binding_owner,
        app_acts_for: caller.app_acts_for,
        app_rights: caller.app_rights,
        target_id,
        target_organization: target.target_organization.to_owned(),
        target_app_namespace: "nessa".to_owned(),
        target_owner_kind: res_owner_kind,
        target_owner_id: res_owner_id,
        target_deleted: target.target_deleted,
        target_decision_helper: target.target_decision_helper,
        target_made_for: target.target_made_for,
        project_owner_kind: Some(proj_owner_kind),
        project_owner_id: Some(proj_owner_id),
        send_place: target.send_place.map(map_scorecard_send_place),
        catalogue_owner_id: Some(caller.catalogue_owner_id),
    }
}

pub fn map_scorecard_owner_parts(owner: &Owner) -> (ScorecardOwnerKind, String) {
    match owner.subject() {
        OwnerRef::Person(p) => (ScorecardOwnerKind::Person, p.as_str().to_owned()),
        OwnerRef::Group(g) => (ScorecardOwnerKind::Group, g.as_str().to_owned()),
    }
}

pub fn map_scorecard_send_place(place: ScorecardSteerPlace) -> ScorecardSendPlace {
    match place {
        ScorecardSteerPlace::Chat => ScorecardSendPlace::Chat,
        ScorecardSteerPlace::Project => ScorecardSendPlace::Project,
        ScorecardSteerPlace::Everywhere => ScorecardSendPlace::Everywhere,
    }
}
