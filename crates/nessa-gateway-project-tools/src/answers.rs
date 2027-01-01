use nessa_contract_sessions::shapes;
use nessa_conversation::domain::{ProjectTool, SuggestionStands, ToolSettings, ToolWay, ToolWays};

pub(super) fn tool(tool: shapes::ProjectTool) -> ProjectTool {
    match tool {
        shapes::ProjectTool::Services => ProjectTool::Services,
        shapes::ProjectTool::Keys => ProjectTool::Keys,
        shapes::ProjectTool::Database => ProjectTool::Database,
        shapes::ProjectTool::Api => ProjectTool::Api,
    }
}

fn named(tool: ProjectTool) -> shapes::ProjectTool {
    match tool {
        ProjectTool::Services => shapes::ProjectTool::Services,
        ProjectTool::Keys => shapes::ProjectTool::Keys,
        ProjectTool::Database => shapes::ProjectTool::Database,
        ProjectTool::Api => shapes::ProjectTool::Api,
    }
}

pub(super) fn way(asked: shapes::ToolWaySelection) -> Option<ToolWay> {
    match asked {
        shapes::ToolWaySelection::Default => None,
        shapes::ToolWaySelection::Helps => Some(ToolWay::Helps),
        shapes::ToolWaySelection::Always => Some(ToolWay::Always),
        shapes::ToolWaySelection::Off => Some(ToolWay::Off),
    }
}

fn shown(way: ToolWay) -> shapes::ToolWay {
    match way {
        ToolWay::Helps => shapes::ToolWay::Helps,
        ToolWay::Always => shapes::ToolWay::Always,
        ToolWay::Off => shapes::ToolWay::Off,
    }
}

fn choices(ways: ToolWays) -> shapes::ToolWayChoices {
    shapes::ToolWayChoices {
        services: ways.get(ProjectTool::Services).map(shown),
        keys: ways.get(ProjectTool::Keys).map(shown),
        database: ways.get(ProjectTool::Database).map(shown),
        api: ways.get(ProjectTool::Api).map(shown),
    }
}

fn state(stands: SuggestionStands) -> shapes::ToolSuggestionState {
    match stands {
        SuggestionStands::Showing | SuggestionStands::Open => shapes::ToolSuggestionState::Open,
        SuggestionStands::Added => shapes::ToolSuggestionState::Added,
        SuggestionStands::NotNow => shapes::ToolSuggestionState::NotNow,
    }
}

pub(super) fn answer(settings: ToolSettings) -> shapes::ProjectTools {
    let ToolSettings { scope, stored } = settings;
    let in_use = |tool| shown(stored.way(tool));
    shapes::ProjectTools {
        project_id: scope.channel().map(|channel| channel.as_str().to_owned()),
        usual: choices(stored.usual),
        project: scope.channel().map(|_| choices(stored.channel)),
        effective: shapes::ToolWaysInUse {
            services: in_use(ProjectTool::Services),
            keys: in_use(ProjectTool::Keys),
            database: in_use(ProjectTool::Database),
            api: in_use(ProjectTool::Api),
        },
        suggestions: stored.suggests,
        suggestion: stored.suggestion.map(|asked| shapes::ToolSuggestion {
            view_id: asked.view.to_string(),
            state: state(asked.stands),
            tools: asked.tools.into_iter().map(named).collect(),
        }),
    }
}
