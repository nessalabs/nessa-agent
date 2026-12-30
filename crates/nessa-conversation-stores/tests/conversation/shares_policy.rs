use super::*;
use crate::domain::ChannelId;
use nessa_auth_ports::domain::{AppNamespace, GroupId, OwnerRef};

#[derive(Clone, Copy)]
enum Ends {
    Never,
    Passed,
    Later,
}

#[derive(Clone, Copy)]
enum Asker {
    Person(&'static str),
    Elsewhere(&'static str),
    OtherApp(&'static str),
    Turn(&'static str, bool),
    TurnElsewhere(&'static str),
    Helper(&'static str),
    HelperElsewhere(&'static str),
}

#[derive(Clone, Copy)]
enum Grantee {
    Nobody,
    Person(&'static str),
    Team,
}

#[derive(Clone, Copy)]
struct Row {
    scenario: &'static str,
    asker: Asker,
    action: AccessAction,
    deleted: bool,
    share: Option<(ShareRole, Ends)>,
    api_key: Option<bool>,
    asked_of: Option<&'static str>,
    grantee: Grantee,
    subject: &'static str,
    channel: bool,
    today: bool,
}

const ASK: Row = Row {
    scenario: "",
    asker: Asker::Person("kai"),
    action: AccessAction::Read,
    deleted: false,
    share: None,
    api_key: None,
    asked_of: None,
    grantee: Grantee::Nobody,
    subject: "kai",
    channel: false,
    today: false,
};

const fn kai(scenario: &'static str, action: AccessAction, role: ShareRole) -> Row {
    Row {
        scenario,
        action,
        share: Some((role, Ends::Never)),
        api_key: Some(true),
        ..ASK
    }
}

const fn owner(scenario: &'static str, action: AccessAction) -> Row {
    Row {
        scenario,
        asker: Asker::Person("boss"),
        action,
        ..ASK
    }
}

const ROWS: &[Row] = &[
    Row {
        grantee: Grantee::Person("kai"),
        today: true,
        ..owner("owner-shares", AccessAction::ShareGrant)
    },
    Row {
        grantee: Grantee::Team,
        today: true,
        ..owner("owner-shares", AccessAction::ShareGrant)
    },
    Row {
        grantee: Grantee::Person("boss"),
        ..owner("owner-shares", AccessAction::ShareGrant)
    },
    Row {
        asker: Asker::Elsewhere("boss"),
        grantee: Grantee::Person("kai"),
        ..owner("owner-shares", AccessAction::ShareGrant)
    },
    Row {
        asker: Asker::OtherApp("boss"),
        grantee: Grantee::Person("kai"),
        ..owner("owner-shares", AccessAction::ShareGrant)
    },
    Row {
        today: true,
        ..owner("owner-shares", AccessAction::ShareManage)
    },
    Row {
        asker: Asker::Elsewhere("boss"),
        ..owner("owner-shares", AccessAction::ShareManage)
    },
    Row {
        asker: Asker::OtherApp("boss"),
        ..owner("owner-shares", AccessAction::ShareManage)
    },
    Row {
        asker: Asker::Elsewhere("boss"),
        ..owner("owner-shares", AccessAction::Unshare)
    },
    Row {
        asker: Asker::OtherApp("boss"),
        ..owner("owner-shares", AccessAction::Shares)
    },
    Row {
        grantee: Grantee::Person("ana"),
        ..kai(
            "sharee-cannot-share",
            AccessAction::ShareGrant,
            ShareRole::Use,
        )
    },
    kai(
        "sharee-cannot-share",
        AccessAction::ShareManage,
        ShareRole::Use,
    ),
    kai("sharee-cannot-share", AccessAction::Unshare, ShareRole::Use),
    Row {
        deleted: true,
        grantee: Grantee::Person("kai"),
        ..owner("deleted-chat", AccessAction::ShareGrant)
    },
    Row {
        deleted: true,
        today: true,
        ..owner("deleted-chat", AccessAction::ShareManage)
    },
    Row {
        deleted: true,
        today: true,
        ..owner("deleted-chat", AccessAction::Unshare)
    },
    Row {
        today: true,
        ..kai("reads-while-it-lasts", AccessAction::Read, ShareRole::Read)
    },
    Row {
        today: true,
        ..kai(
            "reads-while-it-lasts",
            AccessAction::ArtifactRead,
            ShareRole::Read,
        )
    },
    Row {
        share: Some((ShareRole::Read, Ends::Later)),
        today: true,
        ..kai("reads-while-it-lasts", AccessAction::Read, ShareRole::Read)
    },
    Row {
        share: Some((ShareRole::Read, Ends::Passed)),
        ..kai("reads-while-it-lasts", AccessAction::Read, ShareRole::Read)
    },
    Row {
        deleted: true,
        ..kai("reads-while-it-lasts", AccessAction::Read, ShareRole::Read)
    },
    Row {
        asker: Asker::Elsewhere("kai"),
        ..kai("reads-while-it-lasts", AccessAction::Read, ShareRole::Read)
    },
    Row {
        asker: Asker::OtherApp("kai"),
        ..kai("reads-while-it-lasts", AccessAction::Read, ShareRole::Read)
    },
    Row {
        asker: Asker::Person("ana"),
        ..kai("reads-while-it-lasts", AccessAction::Read, ShareRole::Read)
    },
    Row {
        today: true,
        ..owner("artifact-reads-follow-read", AccessAction::ArtifactRead)
    },
    Row {
        today: true,
        ..kai(
            "artifact-reads-follow-read",
            AccessAction::ArtifactRead,
            ShareRole::Read,
        )
    },
    Row {
        share: Some((ShareRole::Read, Ends::Passed)),
        ..kai(
            "artifact-reads-follow-read",
            AccessAction::ArtifactRead,
            ShareRole::Read,
        )
    },
    Row {
        deleted: true,
        ..owner("artifact-reads-follow-read", AccessAction::ArtifactRead)
    },
    Row {
        share: None,
        ..kai(
            "artifact-reads-follow-read",
            AccessAction::ArtifactRead,
            ShareRole::Read,
        )
    },
    Row {
        today: true,
        ..owner(
            "artifact-comments-follow-comment",
            AccessAction::ArtifactComment,
        )
    },
    Row {
        today: true,
        ..kai(
            "artifact-comments-follow-comment",
            AccessAction::ArtifactComment,
            ShareRole::Comment,
        )
    },
    Row {
        today: true,
        ..kai(
            "artifact-comments-follow-comment",
            AccessAction::ArtifactComment,
            ShareRole::Use,
        )
    },
    kai(
        "artifact-comments-follow-comment",
        AccessAction::ArtifactComment,
        ShareRole::Read,
    ),
    Row {
        share: Some((ShareRole::Comment, Ends::Passed)),
        ..kai(
            "artifact-comments-follow-comment",
            AccessAction::ArtifactComment,
            ShareRole::Comment,
        )
    },
    Row {
        deleted: true,
        ..kai(
            "artifact-comments-follow-comment",
            AccessAction::ArtifactComment,
            ShareRole::Comment,
        )
    },
    Row {
        deleted: true,
        ..owner(
            "artifact-comments-follow-comment",
            AccessAction::ArtifactComment,
        )
    },
    Row {
        asker: Asker::Elsewhere("boss"),
        ..owner(
            "artifact-comments-follow-comment",
            AccessAction::ArtifactComment,
        )
    },
    Row {
        today: true,
        ..owner(
            "artifact-writes-stay-with-owner",
            AccessAction::ArtifactRevise,
        )
    },
    Row {
        today: true,
        ..owner(
            "artifact-writes-stay-with-owner",
            AccessAction::ArtifactUnlink,
        )
    },
    kai(
        "artifact-writes-stay-with-owner",
        AccessAction::ArtifactRevise,
        ShareRole::Use,
    ),
    kai(
        "artifact-writes-stay-with-owner",
        AccessAction::ArtifactRevise,
        ShareRole::Comment,
    ),
    kai(
        "artifact-writes-stay-with-owner",
        AccessAction::ArtifactUnlink,
        ShareRole::Use,
    ),
    kai(
        "artifact-writes-stay-with-owner",
        AccessAction::ArtifactUnlink,
        ShareRole::Comment,
    ),
    Row {
        deleted: true,
        ..owner(
            "artifact-writes-stay-with-owner",
            AccessAction::ArtifactRevise,
        )
    },
    Row {
        asker: Asker::Elsewhere("boss"),
        ..owner(
            "artifact-writes-stay-with-owner",
            AccessAction::ArtifactRevise,
        )
    },
    Row {
        asker: Asker::OtherApp("boss"),
        ..owner(
            "artifact-writes-stay-with-owner",
            AccessAction::ArtifactUnlink,
        )
    },
    kai("nothing-past-reading", AccessAction::Act, ShareRole::Use),
    kai("nothing-past-reading", AccessAction::Share, ShareRole::Use),
    kai("nothing-past-reading", AccessAction::Shares, ShareRole::Use),
    Row {
        today: true,
        ..kai(
            "comment-needs-comment",
            AccessAction::Comment,
            ShareRole::Comment,
        )
    },
    Row {
        today: true,
        api_key: Some(false),
        ..kai(
            "comment-needs-comment",
            AccessAction::Comment,
            ShareRole::Use,
        )
    },
    kai(
        "comment-needs-comment",
        AccessAction::Comment,
        ShareRole::Read,
    ),
    Row {
        share: Some((ShareRole::Comment, Ends::Passed)),
        ..kai(
            "comment-needs-comment",
            AccessAction::Comment,
            ShareRole::Comment,
        )
    },
    Row {
        deleted: true,
        ..kai(
            "comment-needs-comment",
            AccessAction::Comment,
            ShareRole::Comment,
        )
    },
    Row {
        today: true,
        ..kai(
            "drive-needs-use-and-a-key",
            AccessAction::Drive,
            ShareRole::Use,
        )
    },
    Row {
        api_key: Some(false),
        ..kai(
            "drive-needs-use-and-a-key",
            AccessAction::Drive,
            ShareRole::Use,
        )
    },
    kai(
        "drive-needs-use-and-a-key",
        AccessAction::Drive,
        ShareRole::Comment,
    ),
    Row {
        share: Some((ShareRole::Use, Ends::Passed)),
        ..kai(
            "drive-needs-use-and-a-key",
            AccessAction::Drive,
            ShareRole::Use,
        )
    },
    Row {
        deleted: true,
        ..kai(
            "drive-needs-use-and-a-key",
            AccessAction::Drive,
            ShareRole::Use,
        )
    },
    Row {
        asker: Asker::Elsewhere("kai"),
        ..kai(
            "drive-needs-use-and-a-key",
            AccessAction::Drive,
            ShareRole::Use,
        )
    },
    Row {
        asker: Asker::OtherApp("kai"),
        ..kai(
            "drive-needs-use-and-a-key",
            AccessAction::Drive,
            ShareRole::Use,
        )
    },
    Row {
        today: true,
        api_key: Some(false),
        ..kai(
            "drive-needs-use-and-a-key",
            AccessAction::ShareDrive,
            ShareRole::Use,
        )
    },
    kai(
        "drive-needs-use-and-a-key",
        AccessAction::ShareDrive,
        ShareRole::Comment,
    ),
    Row {
        share: Some((ShareRole::Use, Ends::Passed)),
        ..kai(
            "drive-needs-use-and-a-key",
            AccessAction::ShareDrive,
            ShareRole::Use,
        )
    },
    Row {
        deleted: true,
        ..kai(
            "drive-needs-use-and-a-key",
            AccessAction::ShareDrive,
            ShareRole::Use,
        )
    },
    Row {
        asker: Asker::Elsewhere("kai"),
        ..kai(
            "drive-needs-use-and-a-key",
            AccessAction::ShareDrive,
            ShareRole::Use,
        )
    },
    Row {
        asker: Asker::OtherApp("kai"),
        ..kai(
            "drive-needs-use-and-a-key",
            AccessAction::ShareDrive,
            ShareRole::Use,
        )
    },
    Row {
        subject: "ana",
        ..kai(
            "drive-needs-use-and-a-key",
            AccessAction::ShareDrive,
            ShareRole::Use,
        )
    },
    Row {
        asked_of: Some("kai"),
        today: true,
        ..kai(
            "answered-by-its-person",
            AccessAction::Settle,
            ShareRole::Use,
        )
    },
    Row {
        asked_of: Some("ana"),
        ..kai(
            "answered-by-its-person",
            AccessAction::Settle,
            ShareRole::Use,
        )
    },
    Row {
        asked_of: Some("kai"),
        api_key: Some(false),
        ..kai(
            "answered-by-its-person",
            AccessAction::Settle,
            ShareRole::Use,
        )
    },
    Row {
        asked_of: Some("kai"),
        share: Some((ShareRole::Use, Ends::Passed)),
        ..kai(
            "answered-by-its-person",
            AccessAction::Settle,
            ShareRole::Use,
        )
    },
    Row {
        asked_of: Some("kai"),
        deleted: true,
        ..kai(
            "answered-by-its-person",
            AccessAction::Settle,
            ShareRole::Use,
        )
    },
    Row {
        asked_of: Some("kai"),
        asker: Asker::Elsewhere("kai"),
        ..kai(
            "answered-by-its-person",
            AccessAction::Settle,
            ShareRole::Use,
        )
    },
    Row {
        asked_of: Some("kai"),
        asker: Asker::Person("boss"),
        ..kai(
            "answered-by-its-person",
            AccessAction::Settle,
            ShareRole::Use,
        )
    },
    Row {
        asker: Asker::Person("gone"),
        subject: "gone",
        ..kai(
            "former-member-holds-nothing",
            AccessAction::Read,
            ShareRole::Use,
        )
    },
    Row {
        asker: Asker::Person("gone"),
        subject: "gone",
        ..kai(
            "former-member-holds-nothing",
            AccessAction::Drive,
            ShareRole::Use,
        )
    },
    Row {
        asker: Asker::Person("gone-later"),
        subject: "gone-later",
        today: true,
        ..kai(
            "former-member-holds-nothing",
            AccessAction::Read,
            ShareRole::Use,
        )
    },
    Row {
        asker: Asker::Turn("kai", false),
        today: true,
        ..kai(
            "turn-tools-follow-the-share",
            AccessAction::ReadTurns,
            ShareRole::Use,
        )
    },
    Row {
        asker: Asker::Turn("kai", false),
        today: true,
        ..kai(
            "turn-tools-follow-the-share",
            AccessAction::PlanWrite,
            ShareRole::Use,
        )
    },
    Row {
        asker: Asker::Turn("kai", false),
        today: true,
        ..kai(
            "turn-tools-follow-the-share",
            AccessAction::ViewShow,
            ShareRole::Use,
        )
    },
    Row {
        asker: Asker::Turn("kai", false),
        today: true,
        ..kai(
            "turn-tools-follow-the-share",
            AccessAction::Post,
            ShareRole::Use,
        )
    },
    Row {
        asker: Asker::Turn("kai", false),
        api_key: Some(false),
        ..kai(
            "turn-tools-follow-the-share",
            AccessAction::ReadTurns,
            ShareRole::Use,
        )
    },
    Row {
        asker: Asker::Turn("kai", false),
        ..kai(
            "turn-tools-follow-the-share",
            AccessAction::ReadTurns,
            ShareRole::Comment,
        )
    },
    Row {
        asker: Asker::Turn("kai", false),
        share: Some((ShareRole::Use, Ends::Passed)),
        ..kai(
            "turn-tools-follow-the-share",
            AccessAction::ReadTurns,
            ShareRole::Use,
        )
    },
    Row {
        asker: Asker::Turn("kai", false),
        deleted: true,
        ..kai(
            "turn-tools-follow-the-share",
            AccessAction::ReadTurns,
            ShareRole::Use,
        )
    },
    Row {
        asker: Asker::Turn("kai", false),
        ..kai(
            "turn-tools-follow-the-share",
            AccessAction::AgentTools,
            ShareRole::Use,
        )
    },
    Row {
        asker: Asker::Turn("kai", false),
        ..kai(
            "turn-tools-follow-the-share",
            AccessAction::RequestAccess,
            ShareRole::Use,
        )
    },
    Row {
        asker: Asker::Turn("kai", true),
        ..kai(
            "turn-tools-follow-the-share",
            AccessAction::ReadTurns,
            ShareRole::Use,
        )
    },
    Row {
        channel: true,
        grantee: Grantee::Person("kai"),
        today: true,
        ..owner("owner-shares", AccessAction::ShareGrant)
    },
    Row {
        channel: true,
        grantee: Grantee::Person("boss"),
        ..owner("owner-shares", AccessAction::ShareGrant)
    },
    Row {
        channel: true,
        asker: Asker::Elsewhere("boss"),
        grantee: Grantee::Person("kai"),
        ..owner("owner-shares", AccessAction::ShareGrant)
    },
    Row {
        channel: true,
        today: true,
        ..owner("owner-shares", AccessAction::ShareManage)
    },
    Row {
        channel: true,
        asker: Asker::Elsewhere("boss"),
        ..owner("owner-shares", AccessAction::ShareManage)
    },
    Row {
        channel: true,
        grantee: Grantee::Person("ana"),
        ..kai(
            "sharee-cannot-share",
            AccessAction::ShareGrant,
            ShareRole::Use,
        )
    },
    Row {
        channel: true,
        ..kai(
            "sharee-cannot-share",
            AccessAction::ShareManage,
            ShareRole::Use,
        )
    },
    Row {
        today: true,
        ..owner("owner-shares", AccessAction::Shares)
    },
    Row {
        today: true,
        ..owner("owner-shares", AccessAction::Unshare)
    },
    Row {
        asker: Asker::OtherApp("boss"),
        ..owner("owner-shares", AccessAction::Unshare)
    },
    Row {
        asker: Asker::Elsewhere("boss"),
        ..owner("owner-shares", AccessAction::Shares)
    },
    Row {
        asker: Asker::Person("ana"),
        ..owner("owner-shares", AccessAction::Shares)
    },
    Row {
        asker: Asker::Person("ana"),
        ..kai(
            "comment-needs-comment",
            AccessAction::Comment,
            ShareRole::Comment,
        )
    },
    Row {
        asker: Asker::Elsewhere("kai"),
        ..kai(
            "comment-needs-comment",
            AccessAction::Comment,
            ShareRole::Comment,
        )
    },
    Row {
        asker: Asker::OtherApp("kai"),
        ..kai(
            "comment-needs-comment",
            AccessAction::Comment,
            ShareRole::Comment,
        )
    },
    Row {
        asker: Asker::Person("ana"),
        ..kai(
            "drive-needs-use-and-a-key",
            AccessAction::Drive,
            ShareRole::Use,
        )
    },
    Row {
        api_key: None,
        ..kai(
            "drive-needs-use-and-a-key",
            AccessAction::Drive,
            ShareRole::Use,
        )
    },
    Row {
        asked_of: Some("kai"),
        asker: Asker::OtherApp("kai"),
        ..kai(
            "answered-by-its-person",
            AccessAction::Settle,
            ShareRole::Use,
        )
    },
    Row {
        asked_of: Some("ana"),
        asker: Asker::Person("ana"),
        ..kai(
            "answered-by-its-person",
            AccessAction::Settle,
            ShareRole::Use,
        )
    },
    Row {
        asker: Asker::TurnElsewhere("kai"),
        ..kai(
            "turn-tools-follow-the-share",
            AccessAction::ReadTurns,
            ShareRole::Use,
        )
    },
    Row {
        asker: Asker::Turn("ana", false),
        ..kai(
            "turn-tools-follow-the-share",
            AccessAction::ReadTurns,
            ShareRole::Use,
        )
    },
    Row {
        asker: Asker::Helper("kai"),
        asked_of: Some("kai"),
        today: true,
        ..kai(
            "helper-shares",
            AccessAction::DecisionScreen,
            ShareRole::Use,
        )
    },
    Row {
        asker: Asker::Helper("kai"),
        asked_of: Some("ana"),
        today: false,
        ..kai(
            "helper-shares",
            AccessAction::DecisionScreen,
            ShareRole::Use,
        )
    },
    Row {
        asker: Asker::Helper("kai"),
        asked_of: Some("kai"),
        api_key: Some(false),
        today: false,
        ..kai(
            "helper-shares",
            AccessAction::DecisionScreen,
            ShareRole::Use,
        )
    },
    Row {
        asker: Asker::Helper("kai"),
        asked_of: Some("kai"),
        deleted: true,
        today: false,
        ..kai(
            "helper-shares",
            AccessAction::DecisionScreen,
            ShareRole::Use,
        )
    },
    Row {
        asker: Asker::Helper("kai"),
        asked_of: Some("kai"),
        share: Some((ShareRole::Use, Ends::Passed)),
        today: false,
        ..kai(
            "helper-shares",
            AccessAction::DecisionScreen,
            ShareRole::Use,
        )
    },
    Row {
        asker: Asker::HelperElsewhere("kai"),
        asked_of: Some("kai"),
        today: false,
        ..kai(
            "helper-shares",
            AccessAction::DecisionScreen,
            ShareRole::Use,
        )
    },
    Row {
        asker: Asker::Helper("ana"),
        asked_of: Some("ana"),
        today: false,
        ..kai(
            "helper-shares",
            AccessAction::DecisionScreen,
            ShareRole::Use,
        )
    },
    Row {
        asker: Asker::Helper("kai"),
        today: true,
        ..kai(
            "helper-shares",
            AccessAction::HelperContextRead,
            ShareRole::Read,
        )
    },
    Row {
        asker: Asker::Helper("kai"),
        deleted: true,
        today: false,
        ..kai(
            "helper-shares",
            AccessAction::HelperContextRead,
            ShareRole::Read,
        )
    },
    Row {
        asker: Asker::Helper("kai"),
        share: Some((ShareRole::Read, Ends::Passed)),
        today: false,
        ..kai(
            "helper-shares",
            AccessAction::HelperContextRead,
            ShareRole::Read,
        )
    },
    Row {
        asker: Asker::HelperElsewhere("kai"),
        today: false,
        ..kai(
            "helper-shares",
            AccessAction::HelperContextRead,
            ShareRole::Read,
        )
    },
    Row {
        asker: Asker::Helper("ana"),
        today: false,
        ..kai(
            "helper-shares",
            AccessAction::HelperContextRead,
            ShareRole::Read,
        )
    },
];

#[derive(Clone, Copy)]
struct Paired {
    who: &'static str,
    target_org: &'static str,
    bound: &'static str,
    grant: &'static str,
    deleted: bool,
    today: bool,
}

const PAIRED: &[Paired] = &[
    Paired {
        who: "boss",
        target_org: "org",
        bound: "boss",
        grant: "sessions.history",
        deleted: false,
        today: true,
    },
    Paired {
        who: "boss",
        target_org: "org",
        bound: "ana",
        grant: "sessions.history",
        deleted: false,
        today: false,
    },
    Paired {
        who: "boss",
        target_org: "elsewhere",
        bound: "boss",
        grant: "sessions.history",
        deleted: false,
        today: false,
    },
    Paired {
        who: "boss",
        target_org: "org",
        bound: "boss",
        grant: "conversation.serve",
        deleted: false,
        today: false,
    },
    Paired {
        who: "boss",
        target_org: "org",
        bound: "boss",
        grant: "sessions.history",
        deleted: true,
        today: false,
    },
    Paired {
        who: "kai",
        target_org: "org",
        bound: "kai",
        grant: "sessions.history",
        deleted: false,
        today: false,
    },
];

fn paired_answer(policy: &CedarConversationAccessPolicy, row: &Paired) -> bool {
    let chat = conversation("org", "boss", row.deleted);
    let grants = [grant(row.grant, gateway())];
    allowed(&share(
        policy,
        &chat,
        row.who,
        row.target_org,
        row.bound,
        &grants,
    ))
}

#[derive(Default)]
struct World(std::sync::Mutex<(Vec<ShareRow>, Option<bool>)>);

impl ShareRows for World {
    fn reaching(
        &self,
        _: &OrganizationId,
        _: nessa_auth_ports::application::resource_shares::SharedResource<'_>,
    ) -> Result<Vec<ShareRow>, nessa_auth_ports::application::ports::AccessError> {
        Ok(self.0.lock().unwrap().0.clone())
    }
}

impl AgentBillings for World {
    fn billing(
        &self,
        _: Option<&ConversationId>,
        _: &Owner,
        _: AgentId,
    ) -> Result<AgentBilling, nessa_auth_ports::application::ports::AccessError> {
        match self.0.lock().unwrap().1 {
            Some(true) => Ok(AgentBilling::ApiKey),
            Some(false) => Ok(AgentBilling::Subscription),
            None => Err(nessa_auth_ports::application::ports::AccessError::Unavailable),
        }
    }
}

struct Bundle {
    policy: CedarConversationAccessPolicy,
    world: std::sync::Arc<World>,
}

fn bundle(shares: &str) -> Result<Bundle, String> {
    let mut sources = POLICIES;
    sources[1] = shares;
    let world = std::sync::Arc::new(World::default());
    let policy = CedarConversationAccessPolicy::from_sources(SCHEMA, &sources.join("\n"))?
        .with_groups(std::sync::Arc::new(Closures))
        .with_shares(world.clone())
        .with_billings(world.clone());
    Ok(Bundle { policy, world })
}

fn answer(bundle: &Bundle, row: &Row) -> bool {
    let rows = row
        .share
        .map(|(role, ends)| {
            let ends = match ends {
                Ends::Never => None,
                Ends::Passed => Some(1),
                Ends::Later => Some(LATER),
            };
            vec![super::row(
                OwnerRef::Person(principal(row.subject)),
                role,
                ends,
            )]
        })
        .unwrap_or_default();
    *bundle.world.0.lock().unwrap() = (rows, row.api_key);
    let chat = conversation("org", "boss", row.deleted);
    let (home, elsewhere) = (organization("org"), organization("elsewhere"));
    let other_app = AppNamespace::extension("tracker-a").unwrap();
    let grantee = match row.grantee {
        Grantee::Nobody => None,
        Grantee::Person(who) => Some(OwnerRef::Person(principal(who))),
        Grantee::Team => Some(OwnerRef::Group(GroupId::new("team").unwrap())),
    };
    let named = |who: &str| principal(who);
    let (who, org, namespace) = match row.asker {
        Asker::Person(who) | Asker::Turn(who, _) | Asker::Helper(who) => {
            (named(who), &home, &AppNamespace::DEFAULT)
        }
        Asker::Elsewhere(who) | Asker::TurnElsewhere(who) | Asker::HelperElsewhere(who) => {
            (named(who), &elsewhere, &AppNamespace::DEFAULT)
        }
        Asker::OtherApp(who) => (named(who), &home, &other_app),
    };
    let mut ask = AccessAsk::person_in(row.action, &chat, org, &who, namespace);
    ask.request.grantee = grantee.as_ref();
    let owner = nessa_auth_ports::domain::Owner::person(home.clone(), principal("boss"));
    let channel = ChannelId::new("ch_aaaaaaaaaa").unwrap();
    ask.resource = if row.channel {
        AccessResource::Channel {
            id: Some(&channel),
            owner: &owner,
            made_for: None,
        }
    } else {
        AccessResource::asked(&chat, row.asked_of)
    };
    let turn = match row.asker {
        Asker::Turn(_, owner_initiated) => Some((owner_initiated, false)),
        Asker::TurnElsewhere(_) => Some((false, false)),
        Asker::Helper(_) | Asker::HelperElsewhere(_) => Some((true, true)),
        _ => None,
    };
    if let Some((owner_initiated, is_helper)) = turn {
        ask.subject = AccessSubject::AgentTurn {
            organization: org,
            principal: &who,
            owner_initiated,
            conversation: "turn-chat",
            is_helper,
        };
    }
    allowed(&bundle.policy.evaluate(&ask))
}

fn disagreements(shares: &str) -> Result<Vec<&'static str>, String> {
    let built = bundle(shares)?;
    let rows = ROWS
        .iter()
        .enumerate()
        .filter(|(_, row)| answer(&built, row) != row.today)
        .map(|(_, row)| row.scenario);
    let paired = PAIRED
        .iter()
        .enumerate()
        .filter(|(_, row)| paired_answer(&built.policy, row) != row.today)
        .map(|_| "paired-reader-share");
    Ok(rows.chain(paired).collect())
}

fn holds(scenario: &str) {
    let rows: Vec<nessa_policy_table::Row<&Row, bool>> = ROWS
        .iter()
        .map(|row| nessa_policy_table::Row::new(row.scenario, row, row.today))
        .collect();
    let checked_in = bundle(POLICIES[1]).unwrap();
    nessa_policy_table::assert_scenario(&checked_in, &rows, scenario, |bundle, row| {
        answer(bundle, row.request)
    });
}

#[test]
fn spec_artifact_010_artifact_reads_follow_read() {
    holds("artifact-reads-follow-read");
}

#[test]
fn spec_artifact_010_artifact_comments_follow_comment() {
    holds("artifact-comments-follow-comment");
}

#[test]
fn spec_artifact_010_artifact_writes_stay_with_owner() {
    holds("artifact-writes-stay-with-owner");
}

#[test]
fn spec_share_001_owner_shares() {
    holds("owner-shares");
}

#[test]
fn spec_share_001_sharee_cannot_share() {
    holds("sharee-cannot-share");
}

#[test]
fn spec_share_001_deleted_chat() {
    holds("deleted-chat");
}

#[test]
fn spec_share_002_reads_while_it_lasts() {
    holds("reads-while-it-lasts");
}

#[test]
fn spec_share_002_nothing_past_reading() {
    holds("nothing-past-reading");
}

#[test]
fn spec_share_003_comment_needs_comment() {
    holds("comment-needs-comment");
}

#[test]
fn spec_share_004_drive_needs_use_and_a_key() {
    holds("drive-needs-use-and-a-key");
}

#[test]
fn spec_share_005_answered_by_its_person() {
    holds("answered-by-its-person");
}

#[test]
fn spec_share_006_former_member_holds_nothing() {
    holds("former-member-holds-nothing");
}

#[test]
fn spec_share_007_turn_tools_follow_the_share() {
    holds("turn-tools-follow-the-share");
}

#[test]
fn spec_share_008_paired_reader_share() {
    for (at, row) in PAIRED.iter().enumerate() {
        assert_eq!(paired_answer(&policy(), row), row.today, "paired row {at}");
    }
}

const MUTANTS: &[(&str, &str, &str, &str)] = &[
    ("share.read", "reads-while-it-lasts", "    !resource.deleted &&\n", ""),
    ("share.read", "reads-while-it-lasts", "    principal.appNamespace == resource.appNamespace &&\n", ""),
    ("share.read", "reads-while-it-lasts", "    principal.organization == resource.organization &&\n", ""),
    ("share.read", "reads-while-it-lasts", "context.nowMs < context.share.endsAtMs", "true"),
    ("share.comment", "comment-needs-comment", "contains(\"comment\")", "contains(\"read\")"),
    ("share.comment", "comment-needs-comment", "context.nowMs < context.share.endsAtMs", "true"),
    ("share.comment", "comment-needs-comment", "    !resource.deleted &&\n", ""),
    ("share.comment", "artifact-comments-follow-comment", "NessaConversation::Action::\"artifact.comment\"", "NessaConversation::Action::\"conversation.comment\""),
    ("share.drive", "drive-needs-use-and-a-key", "    context.agentCredential == \"api_key\" &&\n", ""),
    ("share.drive", "drive-needs-use-and-a-key", "contains(\"drive\")", "contains(\"comment\")"),
    ("share.drive", "drive-needs-use-and-a-key", "context.nowMs < context.share.endsAtMs", "true"),
    ("share.drive", "drive-needs-use-and-a-key", "    principal.organization == resource.organization &&\n", ""),
    ("share.drive", "drive-needs-use-and-a-key", "    principal.appNamespace == resource.appNamespace &&\n", ""),
    ("share.drive", "drive-needs-use-and-a-key", "    !resource.deleted &&\n", ""),
    ("share.has_drive", "drive-needs-use-and-a-key", "contains(\"drive\")", "contains(\"comment\")"),
    ("share.has_drive", "drive-needs-use-and-a-key", "context.nowMs < context.share.endsAtMs", "true"),
    ("share.has_drive", "drive-needs-use-and-a-key", "    principal.organization == resource.organization &&\n", ""),
    ("share.has_drive", "drive-needs-use-and-a-key", "    principal.appNamespace == resource.appNamespace &&\n", ""),
    ("share.has_drive", "drive-needs-use-and-a-key", "    !resource.deleted &&\n", ""),
    ("share.has_drive", "drive-needs-use-and-a-key", "    principal in context.share.subject &&\n", ""),
    ("share.decision_settle", "answered-by-its-person", "    resource.askedOf == principal.id &&\n", ""),
    ("share.decision_settle", "answered-by-its-person", "    context.agentCredential == \"api_key\" &&\n", ""),
    ("share.decision_settle", "answered-by-its-person", "context.nowMs < context.share.endsAtMs", "true"),
    ("share.decision_settle", "answered-by-its-person", "    principal.organization == resource.organization &&\n", ""),
    ("share.decision_settle", "answered-by-its-person", "    !resource.deleted &&\n", ""),
    ("share.member_only", "former-member-holds-nothing", "!(context has memberNow && context.memberNow)", "!(context has memberNow)"),
    ("share.turn_tools", "turn-tools-follow-the-share", "    context.agentCredential == \"api_key\" &&\n", ""),
    ("share.turn_tools", "turn-tools-follow-the-share", "contains(\"drive\")", "contains(\"comment\")"),
    ("share.turn_tools", "turn-tools-follow-the-share", "context.nowMs < context.share.endsAtMs", "true"),
    ("share.turn_tools", "turn-tools-follow-the-share", "    !resource.deleted &&\n", ""),
    ("owner.share_grant", "owner-shares", "    !(context.request.grantee.kind == \"person\" &&\n      context.request.grantee.id == principal.id) &&\n", ""),
    ("owner.share_grant", "deleted-chat", "    !resource.deleted\n", "    true\n"),
    ("owner.share_grant", "owner-shares", "    principal.appNamespace == resource.appNamespace &&\n", ""),
    ("owner.share_grant", "owner-shares", "    principal.organization == resource.organization &&\n", ""),
    ("owner.share_grant", "sharee-cannot-share", "    principal in resource.owner &&\n", ""),
    ("owner.share_grant_channel", "owner-shares", "    !(context.request.grantee.kind == \"person\" &&\n      context.request.grantee.id == principal.id) &&\n", ""),
    ("owner.share_grant_channel", "sharee-cannot-share", "    principal in resource.owner &&\n    principal.organization", "    principal.organization"),
    ("owner.share_grant_channel", "owner-shares", "    principal in resource.owner &&\n    principal.organization == resource.organization\n", "    principal in resource.owner\n"),
    ("owner.share_manage_channel", "sharee-cannot-share", "    principal in resource.owner &&\n    principal.organization", "    principal.organization"),
    ("owner.share_manage_channel", "owner-shares", "    principal in resource.owner &&\n    principal.organization == resource.organization\n", "    principal in resource.owner\n"),
    ("owner.share_manage", "owner-shares", "    principal.organization == resource.organization &&\n", ""),
    ("owner.share_manage", "owner-shares", "    principal.appNamespace == resource.appNamespace\n", "    true\n"),
    ("owner.share_manage", "sharee-cannot-share", "    principal in resource.owner &&\n", ""),
    ("owner.unshare", "owner-shares", "    principal.organization == resource.organization &&\n", ""),
    ("owner.unshare", "sharee-cannot-share", "    principal in resource.owner &&\n", ""),
    ("owner.shares", "owner-shares", "    principal.appNamespace == resource.appNamespace\n", "    true\n"),
    ("owner.share", "paired-reader-share", "    context.target.bindingOwner == principal.id &&\n", ""),
    ("owner.share", "paired-reader-share", "    !resource.deleted &&\n", ""),
    ("owner.share", "paired-reader-share", "    context.target.organization == principal.organization &&\n", ""),
    ("owner.share", "paired-reader-share", "        action: \"sessions.history\",\n", "        action: \"conversation.serve\",\n"),
    ("share.read", "reads-while-it-lasts", "    principal in context.share.subject &&\n", ""),
    ("share.comment", "comment-needs-comment", "    principal in context.share.subject &&\n", ""),
    ("share.comment", "comment-needs-comment", "    principal.organization == resource.organization &&\n", ""),
    ("share.comment", "comment-needs-comment", "    principal.appNamespace == resource.appNamespace &&\n", ""),
    ("share.drive", "drive-needs-use-and-a-key", "    principal in context.share.subject &&\n", ""),
    ("share.decision_settle", "answered-by-its-person", "    principal.appNamespace == resource.appNamespace &&\n", ""),
    ("share.decision_settle", "answered-by-its-person", "    principal in context.share.subject &&\n", ""),
    ("share.turn_tools", "turn-tools-follow-the-share", "    principal.organization == resource.organization &&\n", ""),
    ("share.turn_tools", "turn-tools-follow-the-share", "    principal in context.share.subject &&\n", ""),
    ("owner.shares", "owner-shares", "    principal.organization == resource.organization &&\n", ""),
    ("owner.shares", "owner-shares", "    principal in resource.owner &&\n", ""),
    ("owner.unshare", "owner-shares", "    principal.appNamespace == resource.appNamespace\n", "    true\n"),
    ("share.helper_decision_screen", "helper-shares", "    resource.askedOf == principal.id &&\n", ""),
    ("share.helper_decision_screen", "helper-shares", "    context.agentCredential == \"api_key\" &&\n", ""),
    ("share.helper_decision_screen", "helper-shares", "context.nowMs < context.share.endsAtMs", "true"),
    ("share.helper_decision_screen", "helper-shares", "    !resource.deleted &&\n", ""),
    ("share.helper_decision_screen", "helper-shares", "    principal.organization == resource.organization &&\n", ""),
    ("share.helper_decision_screen", "helper-shares", "    principal in context.share.subject &&\n", ""),
    ("share.helper_context_read", "helper-shares", "context.nowMs < context.share.endsAtMs", "true"),
    ("share.helper_context_read", "helper-shares", "    !resource.deleted &&\n", ""),
    ("share.helper_context_read", "helper-shares", "    principal.organization == resource.organization &&\n", ""),
    ("share.helper_context_read", "helper-shares", "    principal in context.share.subject &&\n", ""),
];

const EQUIVALENT: &[(&str, &str, &str, &str)] = &[
    (
        "share.read",
        "    context.share.capabilities.contains(\"read\") &&\n",
        "",
        "every role reads, so no share lacks read",
    ),
    (
        "share.turn_tools",
        "    !principal.ownerInitiated &&\n",
        "",
        "the evaluator reads no share for a turn its owner started",
    ),
];

fn shares_source() -> String {
    POLICIES[1].replace("\r\n", "\n")
}

fn mutate(policy: &str, from: &str, to: &str) -> String {
    let source = shares_source();
    let at = source.find(&format!("@id(\"{policy}\")")).unwrap();
    let end = source[at + 4..]
        .find("@id(")
        .map_or(source.len(), |next| at + 4 + next);
    let body = &source[at..end];
    assert_eq!(body.matches(from).count(), 1, "{policy}: {from:?}");
    format!(
        "{}{}{}",
        &source[..at],
        body.replace(from, to),
        &source[end..]
    )
}

#[test]
fn every_shares_mutant_breaks_a_row_and_every_policy_has_one() {
    for (policy, guarded, from, to) in MUTANTS {
        let broken = disagreements(&mutate(policy, from, to))
            .unwrap_or_else(|error| panic!("{policy} {from:?} does not validate: {error}"));
        assert!(
            broken.contains(guarded),
            "no {guarded} row catches {policy} without {from:?}, only {broken:?}"
        );
    }
    for (policy, from, to, why) in EQUIVALENT {
        assert_eq!(
            disagreements(&mutate(policy, from, to)),
            Ok(Vec::new()),
            "{policy} without {from:?} is no longer equivalent: {why}"
        );
    }
    let source = shares_source();
    let ids: std::collections::BTreeSet<_> = source
        .match_indices("@id(\"")
        .map(|(at, _)| source[at + 5..].split('"').next().unwrap())
        .collect();
    let mutated: std::collections::BTreeSet<_> =
        MUTANTS.iter().map(|(policy, ..)| *policy).collect();
    assert_eq!(ids, mutated, "every shares policy has a mutant");
}
