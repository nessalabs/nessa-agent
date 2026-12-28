use super::*;

fn other(name: &str) -> AgentId {
    AgentId::parse(name).unwrap()
}

fn level(name: &str) -> EffortLevel {
    EffortLevel::new(name.to_owned()).unwrap()
}

fn model(id: &str, modes: &[ConversationApprovalMode], efforts: &[&str]) -> StartableModel {
    StartableModel {
        model: ConversationModelId::new(id).unwrap(),
        name: format!("{id} name"),
        listed: true,
        modes: modes.to_vec(),
        efforts: efforts.iter().map(|name| level(name)).collect(),
    }
}

const EVERY: &[ConversationApprovalMode] = &[
    ConversationApprovalMode::Ask,
    ConversationApprovalMode::Auto,
    ConversationApprovalMode::Full,
];
const ONLY_ASK: &[ConversationApprovalMode] = &[ConversationApprovalMode::Ask];
const LEVELS: &[&str] = &["low", "medium", "high"];

fn agent(id: AgentId, models: Vec<StartableModel>) -> StartableAgent {
    StartableAgent {
        agent: id,
        default_model: models[0].model.clone(),
        models,
    }
}

fn claude() -> StartableAgent {
    agent(
        AgentId::CLAUDE,
        vec![
            model("claude-opus-5", EVERY, LEVELS),
            model("claude-opus-5-6", ONLY_ASK, LEVELS),
        ],
    )
}

fn codex() -> StartableAgent {
    agent(
        AgentId::CODEX,
        vec![
            model("gpt-5.6-terra", EVERY, LEVELS),
            model("gpt-6.2-sol", ONLY_ASK, LEVELS),
        ],
    )
}

fn antigravity() -> StartableAgent {
    agent(
        other("antigravity"),
        vec![model("gemini-4-neon", EVERY, LEVELS)],
    )
}

fn kiro() -> StartableAgent {
    agent(
        other("kiro"),
        vec![
            model("kiro-first", EVERY, &[]),
            model("kiro-own", EVERY, &[]),
        ],
    )
}

fn project(agent: AgentId, model: &str, mode: ConversationApprovalMode) -> ChannelDefaults {
    ChannelDefaults {
        agent,
        model: ConversationModelId::new(model).unwrap(),
        mode,
    }
}

fn asking() -> ChannelDefaults {
    project(
        AgentId::CLAUDE,
        "claude-opus-5",
        ConversationApprovalMode::Ask,
    )
}

fn pick(agent: AgentId, model: &str, effort: Option<&str>) -> StepPick {
    StepPick {
        agent,
        model: ConversationModelId::new(model).unwrap(),
        effort: effort.map(level),
    }
}

type Line<'a> = (AgentId, &'a str, Option<&'a str>);

fn suggested(steps: &StepAgents) -> Vec<Line<'_>> {
    steps
        .steps()
        .iter()
        .map(|step| {
            let pick = step.suggested.as_ref().unwrap();
            (
                pick.agent,
                pick.model.as_str(),
                pick.effort.as_ref().map(EffortLevel::as_str),
            )
        })
        .collect()
}

const OPUS: Line<'static> = (AgentId::CLAUDE, "claude-opus-5-6", Some("medium"));
const SOL: Line<'static> = (AgentId::CODEX, "gpt-6.2-sol", Some("medium"));
fn neon() -> Line<'static> {
    (other("antigravity"), "gemini-4-neon", Some("high"))
}

#[test]
fn spec_whodoes_002_everything_is_here() {
    let agents = [kiro(), antigravity(), codex(), claude()];
    let steps = StepAgents::of(&asking(), &StepPicks::default(), &agents);
    assert_eq!(suggested(&steps), [neon(), SOL, OPUS, SOL, OPUS]);
    assert_eq!(
        steps
            .steps()
            .iter()
            .map(|step| step.step)
            .collect::<Vec<_>>(),
        Step::ALL
    );

    let on_codex = project(
        AgentId::CODEX,
        "gpt-5.6-terra",
        ConversationApprovalMode::Ask,
    );
    let steps = StepAgents::of(&on_codex, &StepPicks::default(), &agents);
    assert_eq!(suggested(&steps), [neon(), OPUS, SOL, OPUS, SOL]);
}

#[test]
fn spec_whodoes_002_only_one_company() {
    let steps = StepAgents::of(&asking(), &StepPicks::default(), &[claude()]);
    assert_eq!(suggested(&steps), [OPUS; 5]);
    let steps = StepAgents::of(&asking(), &StepPicks::default(), &[codex()]);
    assert_eq!(suggested(&steps), [SOL; 5]);
    let steps = StepAgents::of(&asking(), &StepPicks::default(), &[]);
    assert!(steps.steps().iter().all(|step| step.used.is_none()));
    assert_eq!(steps.told(&asking(), &[]), None);
}

#[test]
fn spec_whodoes_002_the_usual_model_cannot_start() {
    let agents = [claude(), codex()];
    let auto = project(
        AgentId::CLAUDE,
        "claude-opus-5",
        ConversationApprovalMode::Auto,
    );
    let steps = StepAgents::of(&auto, &StepPicks::default(), &agents);
    assert!(steps.steps().iter().all(|step| {
        let used = step.used.as_ref().unwrap();
        startable(used, &agents)
            .unwrap()
            .modes
            .contains(&ConversationApprovalMode::Auto)
    }));
    let work = steps.steps()[2].used.as_ref().unwrap();
    assert_eq!(work.model.as_str(), "claude-opus-5");
}

#[test]
fn spec_whodoes_002_an_unlisted_model_is_not_suggested() {
    let mut claude = claude();
    claude.models[1].listed = false;
    claude
        .models
        .push(model("claude-opus-5-9", ONLY_ASK, LEVELS));
    claude.default_model = ConversationModelId::new("claude-opus-5-9").unwrap();
    let newest = (AgentId::CLAUDE, "claude-opus-5-9", Some("medium"));
    let steps = StepAgents::of(&asking(), &StepPicks::default(), &[claude.clone()]);
    assert_eq!(suggested(&steps), [newest; 5]);

    for model in &mut claude.models {
        model.listed = false;
    }
    let own = project(
        AgentId::CLAUDE,
        "claude-sonnet-5",
        ConversationApprovalMode::Ask,
    );
    let steps = StepAgents::of(&own, &StepPicks::default(), &[claude.clone()]);
    assert_eq!(
        suggested(&steps),
        [(AgentId::CLAUDE, "claude-opus-5", Some("medium")); 5]
    );

    let older = pick(AgentId::CLAUDE, "claude-opus-5-6", Some("medium"));
    assert!(startable(&older, &[claude]).is_some());
}

#[test]
fn spec_whodoes_002_the_projects_own_model() {
    let mut claude = claude();
    claude
        .models
        .push(model("claude-haiku-4-5", EVERY, &["low"]));
    let own = project(
        AgentId::CLAUDE,
        "claude-haiku-4-5",
        ConversationApprovalMode::Ask,
    );
    let steps = StepAgents::of(&own, &StepPicks::default(), &[claude, codex()]);
    let haiku = (AgentId::CLAUDE, "claude-haiku-4-5", None);
    assert_eq!(suggested(&steps), [haiku, SOL, haiku, SOL, haiku]);
}

#[test]
fn spec_whodoes_002_none_of_the_usual_agents() {
    let own = project(other("kiro"), "kiro-own", ConversationApprovalMode::Ask);
    let steps = StepAgents::of(&own, &StepPicks::default(), &[kiro()]);
    assert_eq!(suggested(&steps), [(other("kiro"), "kiro-own", None); 5]);
}

#[test]
fn spec_whodoes_003_a_review_follows_the_pick() {
    let agents = [claude(), codex()];
    let sol = pick(AgentId::CODEX, "gpt-6.2-sol", Some("high"));
    let picks = StepPicks::default().with(&[Step::Work], Some(&sol));
    let steps = StepAgents::of(&asking(), &picks, &agents);
    assert_eq!(steps.steps()[2].used, Some(sol.clone()));
    assert_eq!(suggested(&steps), [OPUS, SOL, OPUS, OPUS, OPUS]);

    let gone = StepAgents::of(&asking(), &picks, &[claude()]);
    assert_eq!(gone.steps()[2].picked, Some(sol));
    assert_eq!(gone.steps()[2].used, gone.steps()[2].suggested);
}

#[test]
fn spec_whodoes_003_refused_picks() {
    let agents = [claude(), codex()];
    for (pick, starts) in [
        (pick(AgentId::CODEX, "gpt-6.2-sol", Some("medium")), true),
        (pick(AgentId::CODEX, "gpt-6.2-sol", None), true),
        (pick(AgentId::CODEX, "gpt-6.2-sol", Some("xhigh")), false),
        (pick(AgentId::CODEX, "claude-opus-5-6", None), false),
        (pick(other("kiro"), "kiro-own", None), false),
    ] {
        assert_eq!(startable(&pick, &agents).is_some(), starts, "{pick:?}");
    }
}

#[test]
fn spec_whodoes_005_the_text_names_what_create_thread_takes() {
    let agents = [claude(), codex()];
    let steps = StepAgents::of(&asking(), &StepPicks::default(), &agents);
    let told = steps.told(&asking(), &agents).unwrap();
    assert!(told.starts_with(BEFORE) && told.ends_with(AFTER));
    assert_eq!(told.lines().count(), Step::ALL.len() + 2);
    assert!(told.contains(
        "\n- Work (does the task): claude-opus-5-6 name, agent \"claude\", model \"claude-opus-5-6\", effort \"medium\"\n"
    ), "{told}");
    assert!(!told.contains("access \"ask\""));

    let auto = project(
        AgentId::CLAUDE,
        "claude-opus-5",
        ConversationApprovalMode::Auto,
    );
    let picks = StepPicks::default().with(
        &[Step::Docs],
        Some(&pick(AgentId::CODEX, "gpt-6.2-sol", None)),
    );
    let told = StepAgents::of(&auto, &picks, &agents)
        .told(&auto, &agents)
        .unwrap();
    assert!(told.contains(
        "\n- Docs (writes down what was done): gpt-6.2-sol name, agent \"codex\", model \"gpt-6.2-sol\", access \"ask\"\n"
    ), "{told}");
    assert_eq!(told.matches("access \"ask\"").count(), 1);
}
