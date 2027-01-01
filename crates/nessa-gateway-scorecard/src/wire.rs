use nessa_contract_sessions::shapes::{
    ScorecardChanges as WireChanges, ScorecardListMoreRunsResult, ScorecardListMoreSteersResult,
    ScorecardListMoreToolsResult, ScorecardListRulesResult, ScorecardListRunsResult,
    ScorecardListSteersResult, ScorecardListToolsResult, ScorecardLongestWait as WireLongestWait,
    ScorecardOverview as WireOverview, ScorecardRule as WireRule,
    ScorecardRuleState as WireRuleState, ScorecardRuleUse as WireRuleUse,
    ScorecardRulesSummary as WireRulesSummary, ScorecardSpot as WireSpot,
    ScorecardStanding as WireStanding, ScorecardStandingState as WireStandingState,
    ScorecardSteer as WireSteer, ScorecardSteerAsk as WireSteerAsk,
    ScorecardSteerKind as WireSteerKind, ScorecardSteerKindFilter as WireSteerKindFilter,
    ScorecardSteerOrigin as WireSteerOrigin, ScorecardSteerOriginFilter as WireSteerOriginFilter,
    ScorecardSteerOriginKind as WireSteerOriginKind, ScorecardSteerPlace as WireSteerPlace,
    ScorecardTestsStand as WireTestsStand, ScorecardTestsState as WireTestsState,
    ScorecardTimeSpent as WireTimeSpent, ScorecardToolAsk as WireToolAsk,
    ScorecardToolFailure as WireToolFailure, ScorecardToolGroup as WireToolGroup,
    ScorecardToolGroupKind as WireToolGroupKind, ScorecardToolGroupPart as WireToolGroupPart,
    ScorecardToolNotRunBy as WireToolNotRunBy, ScorecardToolRun as WireToolRun,
    ScorecardToolRunEnd as WireToolRunEnd, ScorecardToolRunState as WireToolRunState,
    ScorecardToolSection as WireToolSection, ScorecardToolSectionId as WireToolSectionId,
    ScorecardToolShow as WireToolShow,
};
use nessa_conversation::application::{
    ScorecardOverview, ScorecardPart, ScorecardRule, ScorecardRuleState, ScorecardRuleUse,
    ScorecardSpot, ScorecardStanding, ScorecardSteer, ScorecardSteerAsk, ScorecardSteerPlace,
    ScorecardTestsStand, ScorecardTestsState, ScorecardToolAsk, ScorecardToolFailure,
    ScorecardToolGroup, ScorecardToolGroupKind, ScorecardToolNotRunBy, ScorecardToolRun,
    ScorecardToolRunEnd, ScorecardToolSection, ScorecardToolSectionId, ScorecardToolShow,
    SteerOriginKind,
};
use nessa_conversation_core::scorecard::SteerKind;

pub(super) fn wire_overview(o: ScorecardOverview) -> WireOverview {
    let standing = match o.standing {
        ScorecardStanding::Working => WireStanding {
            state: WireStandingState::Working,
            is_pushed: None,
            still_failing: None,
            tool: None,
            question: None,
            failed_times: None,
        },
        ScorecardStanding::Stopped => WireStanding {
            state: WireStandingState::Stopped,
            is_pushed: None,
            still_failing: None,
            tool: None,
            question: None,
            failed_times: None,
        },
        ScorecardStanding::Ready {
            is_pushed,
            still_failing,
        } => WireStanding {
            state: WireStandingState::Ready,
            is_pushed,
            still_failing,
            tool: None,
            question: None,
            failed_times: None,
        },
        ScorecardStanding::NeedsOk { tool } => WireStanding {
            state: WireStandingState::NeedsOk,
            is_pushed: None,
            still_failing: None,
            tool: Some(tool),
            question: None,
            failed_times: None,
        },
        ScorecardStanding::NeedsAnswer { question } => WireStanding {
            state: WireStandingState::NeedsAnswer,
            is_pushed: None,
            still_failing: None,
            tool: None,
            question: Some(question),
            failed_times: None,
        },
        ScorecardStanding::Stuck { failed_times } => WireStanding {
            state: WireStandingState::Stuck,
            is_pushed: None,
            still_failing: None,
            tool: None,
            question: None,
            failed_times: Some(u64::from(failed_times)),
        },
    };
    let tests = o.tests.map(|t| match t {
        ScorecardTestsStand::Ran { state, command } => WireTestsStand {
            state: match state {
                ScorecardTestsState::Passed => WireTestsState::Passed,
                ScorecardTestsState::Failing => WireTestsState::Failing,
            },
            command: Some(command),
        },
        ScorecardTestsStand::NotRun => WireTestsStand {
            state: WireTestsState::NotRun,
            command: None,
        },
    });
    WireOverview {
        standing,
        tests,
        changes: o.changes.map(|c| WireChanges {
            additions: c.additions,
            deletions: c.deletions,
        }),
        rules: o.rules.map(|r| WireRulesSummary {
            corrected: u64::from(r.corrected),
        }),
        steers: o.steers,
        tool_calls: o.tool_calls,
        cost_micros: o.cost_micros,
        time: o.time.map(|t| WireTimeSpent {
            total_ms: t.total_ms,
            waited_on_you_ms: t.waited_on_you_ms,
            longest_wait: t
                .longest_wait
                .map(|w| WireLongestWait { ms: w.ms, on: w.on }),
        }),
    }
}

pub(super) fn domain_tool_ask(ask: WireToolAsk) -> ScorecardToolAsk {
    ScorecardToolAsk {
        find: ask.find,
        show: match ask.show {
            WireToolShow::Everything => ScorecardToolShow::Everything,
            WireToolShow::Look => ScorecardToolShow::Look,
            WireToolShow::Edit => ScorecardToolShow::Edit,
            WireToolShow::Command => ScorecardToolShow::Command,
            WireToolShow::Failed => ScorecardToolShow::Failed,
        },
    }
}

pub(super) fn domain_section_id(id: WireToolSectionId) -> ScorecardToolSectionId {
    match id {
        WireToolSectionId::Failing => ScorecardToolSectionId::Failing,
        WireToolSectionId::Failed => ScorecardToolSectionId::Failed,
        WireToolSectionId::Command => ScorecardToolSectionId::Command,
        WireToolSectionId::Edit => ScorecardToolSectionId::Edit,
        WireToolSectionId::Look => ScorecardToolSectionId::Look,
        WireToolSectionId::Other => ScorecardToolSectionId::Other,
    }
}

fn wire_spot(spot: ScorecardSpot) -> WireSpot {
    WireSpot {
        turn_id: spot.turn_id,
        tool_call_id: spot.tool_call_id,
    }
}

fn wire_tool_run(run: ScorecardToolRun) -> WireToolRun {
    let end = match run.end {
        ScorecardToolRunEnd::Waiting => WireToolRunEnd {
            state: WireToolRunState::Waiting,
            ms: None,
            why: None,
            by: None,
        },
        ScorecardToolRunEnd::Running => WireToolRunEnd {
            state: WireToolRunState::Running,
            ms: None,
            why: None,
            by: None,
        },
        ScorecardToolRunEnd::Completed { ms } => WireToolRunEnd {
            state: WireToolRunState::Completed,
            ms,
            why: None,
            by: None,
        },
        ScorecardToolRunEnd::Failed { why } => WireToolRunEnd {
            state: WireToolRunState::Failed,
            ms: None,
            why: why.map(|w| match w {
                ScorecardToolFailure::ExitCode => WireToolFailure::ExitCode,
                ScorecardToolFailure::TimedOut => WireToolFailure::TimedOut,
                ScorecardToolFailure::RefusedByRule => WireToolFailure::RefusedByRule,
                ScorecardToolFailure::Connection => WireToolFailure::Connection,
                ScorecardToolFailure::AgentError => WireToolFailure::AgentError,
            }),
            by: None,
        },
        ScorecardToolRunEnd::NotRun { by } => WireToolRunEnd {
            state: WireToolRunState::NotRun,
            ms: None,
            why: None,
            by: Some(match by {
                ScorecardToolNotRunBy::You => WireToolNotRunBy::You,
                ScorecardToolNotRunBy::Stop => WireToolNotRunBy::Stop,
            }),
        },
    };
    WireToolRun {
        id: run.id,
        turn: u64::from(run.turn),
        turn_text: run.turn_text,
        spot: wire_spot(run.spot),
        end,
    }
}

fn wire_tool_group(group: ScorecardToolGroup) -> WireToolGroup {
    WireToolGroup {
        key: group.key,
        kind: match group.kind {
            ScorecardToolGroupKind::Command => WireToolGroupKind::Command,
            ScorecardToolGroupKind::Edit => WireToolGroupKind::Edit,
            ScorecardToolGroupKind::Read => WireToolGroupKind::Read,
            ScorecardToolGroupKind::Search => WireToolGroupKind::Search,
            ScorecardToolGroupKind::Other => WireToolGroupKind::Other,
        },
        target: group.target,
        runs: u64::from(group.runs),
        failures: u64::from(group.failures),
        is_failing: group.is_failing,
        latest: wire_tool_run(group.latest),
    }
}

pub(super) fn wire_tools_result(sections: Vec<ScorecardToolSection>) -> ScorecardListToolsResult {
    ScorecardListToolsResult {
        items: sections
            .into_iter()
            .map(|s| {
                let (next, left) = match s.groups.more {
                    Some(m) => (Some(m.cursor), Some(u64::from(m.left))),
                    None => (None, None),
                };
                WireToolSection {
                    id: match s.id {
                        ScorecardToolSectionId::Failing => WireToolSectionId::Failing,
                        ScorecardToolSectionId::Failed => WireToolSectionId::Failed,
                        ScorecardToolSectionId::Command => WireToolSectionId::Command,
                        ScorecardToolSectionId::Edit => WireToolSectionId::Edit,
                        ScorecardToolSectionId::Look => WireToolSectionId::Look,
                        ScorecardToolSectionId::Other => WireToolSectionId::Other,
                    },
                    count: u64::from(s.count),
                    groups: WireToolGroupPart {
                        items: s.groups.items.into_iter().map(wire_tool_group).collect(),
                        next,
                        left,
                    },
                }
            })
            .collect(),
    }
}

pub(super) fn wire_more_tools_result(
    part: ScorecardPart<ScorecardToolGroup>,
) -> ScorecardListMoreToolsResult {
    let (next, left) = match part.more {
        Some(m) => (Some(m.cursor), Some(u64::from(m.left))),
        None => (None, None),
    };
    ScorecardListMoreToolsResult {
        items: part.items.into_iter().map(wire_tool_group).collect(),
        next,
        left,
    }
}

pub(super) fn wire_runs_result(part: ScorecardPart<ScorecardToolRun>) -> ScorecardListRunsResult {
    let (next, left) = match part.more {
        Some(m) => (Some(m.cursor), Some(u64::from(m.left))),
        None => (None, None),
    };
    ScorecardListRunsResult {
        items: part.items.into_iter().map(wire_tool_run).collect(),
        next,
        left,
    }
}

pub(super) fn wire_more_runs_result(
    part: ScorecardPart<ScorecardToolRun>,
) -> ScorecardListMoreRunsResult {
    let (next, left) = match part.more {
        Some(m) => (Some(m.cursor), Some(u64::from(m.left))),
        None => (None, None),
    };
    ScorecardListMoreRunsResult {
        items: part.items.into_iter().map(wire_tool_run).collect(),
        next,
        left,
    }
}

pub(super) fn wire_rules_result(rules: Vec<ScorecardRule>) -> ScorecardListRulesResult {
    ScorecardListRulesResult {
        items: rules
            .into_iter()
            .map(|r| WireRule {
                id: r.id,
                rev: r.rev,
                text: r.text,
                state: match r.state {
                    ScorecardRuleState::Corrected => WireRuleState::Corrected,
                    ScorecardRuleState::Followed => WireRuleState::Followed,
                    ScorecardRuleState::NotUsed => WireRuleState::NotUsed,
                    ScorecardRuleState::Told => WireRuleState::Told,
                },
                uses: r.uses.into_iter().map(wire_rule_use).collect(),
            })
            .collect(),
    }
}

fn wire_rule_use(u: ScorecardRuleUse) -> WireRuleUse {
    WireRuleUse {
        id: u.id,
        turn: u64::from(u.turn),
        note: u.note,
        spot: wire_spot(u.spot),
    }
}

pub(super) fn domain_steer_place(place: WireSteerPlace) -> ScorecardSteerPlace {
    match place {
        WireSteerPlace::Session => ScorecardSteerPlace::Chat,
        WireSteerPlace::Project => ScorecardSteerPlace::Project,
        WireSteerPlace::Everywhere => ScorecardSteerPlace::Everywhere,
    }
}

pub(super) fn domain_steer_ask(ask: WireSteerAsk) -> ScorecardSteerAsk {
    let kind = match ask.kind {
        WireSteerKindFilter::Any => None,
        WireSteerKindFilter::Steered => Some(SteerKind::Steered),
        WireSteerKindFilter::Stopped => Some(SteerKind::Stopped),
        WireSteerKindFilter::Refused => Some(SteerKind::Refused),
        WireSteerKindFilter::OtherAnswer => Some(SteerKind::OtherAnswer),
        WireSteerKindFilter::ChangedPlan => Some(SteerKind::ChangedPlan),
        WireSteerKindFilter::Undone => Some(SteerKind::Undone),
    };
    let origin = ask.origin.map(|o| {
        match o {
            WireSteerOriginFilter::Any => "any",
            WireSteerOriginFilter::Human => "human",
            WireSteerOriginFilter::Person => "person",
            WireSteerOriginFilter::Grant => "grant",
            WireSteerOriginFilter::Agent => "agent",
            WireSteerOriginFilter::Workflow => "workflow",
            WireSteerOriginFilter::Event => "event",
            WireSteerOriginFilter::DecisionHelper => "decision_helper",
            WireSteerOriginFilter::AutoPick => "auto_pick",
            WireSteerOriginFilter::App => "app",
            WireSteerOriginFilter::Plugin => "plugin",
            WireSteerOriginFilter::Nudge => "nudge",
            WireSteerOriginFilter::Internal => "internal",
        }
        .to_owned()
    });
    ScorecardSteerAsk {
        place: domain_steer_place(ask.place),
        kind,
        days: ask.days.and_then(|d| u32::try_from(d).ok()),
        is_unsent_only: ask.is_unsent_only,
        origin,
    }
}

fn wire_steer(s: ScorecardSteer) -> WireSteer {
    WireSteer {
        id: s.id,
        kind: match s.kind {
            SteerKind::Steered => WireSteerKind::Steered,
            SteerKind::Stopped => WireSteerKind::Stopped,
            SteerKind::Refused => WireSteerKind::Refused,
            SteerKind::OtherAnswer => WireSteerKind::OtherAnswer,
            SteerKind::ChangedPlan => WireSteerKind::ChangedPlan,
            SteerKind::Undone => WireSteerKind::Undone,
        },
        origin: WireSteerOrigin {
            kind: match s.origin.kind {
                SteerOriginKind::Person => WireSteerOriginKind::Person,
                SteerOriginKind::Grant => WireSteerOriginKind::Grant,
                SteerOriginKind::Agent => WireSteerOriginKind::Agent,
                SteerOriginKind::Workflow => WireSteerOriginKind::Workflow,
                SteerOriginKind::Event => WireSteerOriginKind::Event,
                SteerOriginKind::DecisionHelper => WireSteerOriginKind::DecisionHelper,
                SteerOriginKind::AutoPick => WireSteerOriginKind::AutoPick,
                SteerOriginKind::App => WireSteerOriginKind::App,
                SteerOriginKind::Plugin => WireSteerOriginKind::Plugin,
                SteerOriginKind::Nudge => WireSteerOriginKind::Nudge,
                SteerOriginKind::Internal => WireSteerOriginKind::Internal,
            },
            detail: s.origin.detail,
        },
        words: s.words,
        at_ms: s.at_ms,
        sent_at_ms: s.sent_at_ms,
        session_title: s.chat_title,
        before: s.before,
        target: s.target,
        after: s.after,
    }
}

pub(super) fn wire_steers_result(part: ScorecardPart<ScorecardSteer>) -> ScorecardListSteersResult {
    let (next, left) = match part.more {
        Some(m) => (Some(m.cursor), Some(u64::from(m.left))),
        None => (None, None),
    };
    ScorecardListSteersResult {
        items: part.items.into_iter().map(wire_steer).collect(),
        next,
        left,
    }
}

pub(super) fn wire_more_steers_result(
    part: ScorecardPart<ScorecardSteer>,
) -> ScorecardListMoreSteersResult {
    let (next, left) = match part.more {
        Some(m) => (Some(m.cursor), Some(u64::from(m.left))),
        None => (None, None),
    };
    ScorecardListMoreSteersResult {
        items: part.items.into_iter().map(wire_steer).collect(),
        next,
        left,
    }
}
