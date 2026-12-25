use std::collections::HashMap;

use nessa_workflows_core::{
    gaps::{gaps, Gap, Missing},
    route::{turn, Ended, Turn, Way},
    workflow::{
        Does, Link, Malformed, Starts, Step, StepId, Workflow, MAX_CRON_BYTES, MAX_ID_BYTES,
        MAX_LINKS, MAX_NAME_CHARS, MAX_SCRIPT_BYTES, MAX_STEPS, MAX_WORDS_BYTES, MAX_ZONE_BYTES,
    },
};

fn id(name: &str) -> StepId {
    StepId::new(name).expect("a step id")
}

fn step(name: &str, does: Does) -> Step {
    Step {
        id: id(name),
        name: name.into(),
        does,
        place: None,
    }
}

fn script(name: &str) -> Step {
    step(
        name,
        Does::Script {
            code: "() => 1".into(),
        },
    )
}

fn choice(name: &str) -> Step {
    let (words, code) = ("it is so".into(), "() => true".into());
    step(name, Does::If { words, code })
}

fn link(from: &str, to: &str, way: Way) -> Link {
    Link {
        from: id(from),
        to: id(to),
        way,
    }
}

fn made(steps: Vec<Step>, links: Vec<Link>) -> Result<Workflow, Malformed> {
    Workflow::new("Refunds".into(), steps, links)
}

fn ends(workflow: &Workflow, choices: &HashMap<StepId, Way>) -> HashMap<StepId, Turn> {
    let mut ended: HashMap<StepId, Ended> = HashMap::new();
    while ended.len() < workflow.steps().len() {
        let before = ended.len();
        for step in workflow.steps() {
            let links: Vec<_> = workflow.links_to(&step.id).collect();
            if ended.contains_key(&step.id) || links.iter().any(|l| !ended.contains_key(&l.from)) {
                continue;
            }
            let runs = step.does == Does::Start
                || turn(links.iter().map(|l| (l.way, ended[&l.from]))) == Turn::Run;
            let way = choices.get(&step.id).copied().unwrap_or(Way::Next);
            let end = if runs {
                Ended::Took(way)
            } else {
                Ended::PassedBy
            };
            ended.insert(step.id.clone(), end);
        }
        assert!(ended.len() > before, "a step never ended");
    }
    let turns = ended.into_iter().map(|(id, end)| match end {
        Ended::Took(_) => (id, Turn::Run),
        Ended::PassedBy => (id, Turn::PassBy),
    });
    turns.collect()
}

fn on_a_taken_path(workflow: &Workflow, choices: &HashMap<StepId, Way>, to: &StepId) -> bool {
    if workflow
        .step(to)
        .is_some_and(|step| step.does == Does::Start)
    {
        return true;
    }
    let taken = |link: &&Link| link.way == *choices.get(&link.from).unwrap_or(&Way::Next);
    let mut links = workflow.links_to(to).filter(taken);
    links.any(|link| on_a_taken_path(workflow, choices, &link.from))
}

#[test]
fn spec_workflow_003_every_small_workflow() {
    let names = ["start", "a", "b", "c"];
    let pairs: Vec<_> = (0..4)
        .flat_map(|from| (from + 1..4).map(move |to| (from, to)))
        .collect();
    let (mut workflows, mut passed, mut met) = (0, 0, 0);
    for kinds in 0..8_u32 {
        let chooses = |at: usize| at > 0 && kinds >> (at - 1) & 1 == 1;
        for mut drawn in 0..4_u32.pow(pairs.len() as u32) {
            let mut links = Vec::new();
            for &(from, to) in &pairs {
                let how = drawn % 4;
                drawn /= 4;
                let ways: &[Way] = match (chooses(from), how) {
                    (_, 0) => &[],
                    (false, 1) => &[Way::Next],
                    (true, 1) => &[Way::Yes],
                    (true, 2) => &[Way::No],
                    (true, _) => &[Way::Yes, Way::No],
                    (false, _) => continue,
                };
                links.extend(ways.iter().map(|&way| link(names[from], names[to], way)));
            }
            let steps = (0..4).map(|at| match at {
                0 => step(names[at], Does::Start),
                _ if chooses(at) => choice(names[at]),
                _ => script(names[at]),
            });
            let workflow = made(steps.collect(), links).expect("a workflow");
            workflows += 1;
            for answers in 0..8_u32 {
                let choices: HashMap<_, _> = (1..4)
                    .filter(|&at| chooses(at))
                    .map(|at| {
                        let yes = answers >> (at - 1) & 1 == 1;
                        (id(names[at]), if yes { Way::Yes } else { Way::No })
                    })
                    .collect();
                for (step, turn) in ends(&workflow, &choices) {
                    let path = on_a_taken_path(&workflow, &choices, &step);
                    assert_eq!(turn == Turn::Run, path, "{step:?} in {workflow:?}");
                    passed += usize::from(turn == Turn::PassBy);
                    met += usize::from(path && workflow.links_to(&step).count() > 1);
                }
            }
        }
    }
    assert!(workflows > 10_000 && passed > 0 && met > 0);
}

#[test]
fn spec_workflow_004_each_refusal() {
    let start = || step("start", Does::Start);
    let refused = |steps, links| made(steps, links).expect_err("a refusal");
    assert_eq!(refused(vec![], vec![]), Malformed::NotOneStart);
    let two = vec![start(), step("again", Does::Start)];
    assert_eq!(refused(two, vec![]), Malformed::NotOneStart);
    let same = vec![start(), script("a"), script("a")];
    assert_eq!(refused(same, vec![]), Malformed::RepeatedStep(id("a")));
    let steps = || {
        vec![
            start(),
            script("a"),
            script("b"),
            choice("so"),
            step("stop", Does::Stop),
        ]
    };
    let one = |from, to, way| refused(steps(), vec![link(from, to, way)]);
    assert_eq!(
        one("a", "gone", Way::Next),
        Malformed::LinkToNowhere(id("gone"))
    );
    assert_eq!(
        one("gone", "a", Way::Next),
        Malformed::LinkToNowhere(id("gone"))
    );
    assert_eq!(one("a", "b", Way::Yes), Malformed::WrongWay(id("a")));
    assert_eq!(one("so", "b", Way::Next), Malformed::WrongWay(id("so")));
    assert_eq!(
        one("a", "start", Way::Next),
        Malformed::LeadsToTheStart(id("a"))
    );
    assert_eq!(
        one("stop", "a", Way::Next),
        Malformed::GoesOnAfterTheStop(id("stop"))
    );
    assert_eq!(one("a", "a", Way::Next), Malformed::Circle(id("a")));
    let twice = vec![link("a", "b", Way::Next), link("a", "b", Way::Next)];
    let (from, to) = (id("a"), id("b"));
    assert_eq!(
        refused(steps(), twice),
        Malformed::RepeatedLink { from, to }
    );
    let circle = vec![
        link("start", "a", Way::Next),
        link("a", "b", Way::Next),
        link("b", "so", Way::Next),
        link("so", "a", Way::No),
    ];
    assert_eq!(refused(steps(), circle), Malformed::Circle(id("a")));
    let both = vec![link("so", "a", Way::Yes), link("so", "a", Way::No)];
    assert!(made(steps(), both).is_ok());
}

#[test]
fn spec_workflow_004_at_and_past_each_limit() {
    let named = |name: String| Workflow::new(name, vec![step("start", Does::Start)], vec![]);
    assert!(named("é".repeat(MAX_NAME_CHARS)).is_ok());
    assert_eq!(
        named("é".repeat(MAX_NAME_CHARS + 1)),
        Err(Malformed::NameLength)
    );
    assert_eq!(named("  ".into()), Err(Malformed::NameLength));

    let many = |count: usize| {
        let more = (1..count).map(|at| script(&format!("s{at}")));
        std::iter::once(step("start", Does::Start))
            .chain(more)
            .collect::<Vec<_>>()
    };
    assert!(made(many(MAX_STEPS), vec![]).is_ok());
    assert_eq!(
        made(many(MAX_STEPS + 1), vec![]),
        Err(Malformed::TooManySteps)
    );

    let linked = |count: usize| {
        let pairs = (1..MAX_STEPS).flat_map(|from| (from + 1..MAX_STEPS).map(move |to| (from, to)));
        let named = pairs.map(|(from, to)| link(&format!("s{from}"), &format!("s{to}"), Way::Next));
        named.take(count).collect::<Vec<_>>()
    };
    assert!(made(many(MAX_STEPS), linked(MAX_LINKS)).is_ok());
    let past = made(many(MAX_STEPS), linked(MAX_LINKS + 1));
    assert_eq!(past, Err(Malformed::TooManyLinks));

    let one = |does| made(vec![step("start", Does::Start), step("a", does)], vec![]);
    let code = |length| Does::Script {
        code: "x".repeat(length),
    };
    let asked = |length| Does::Agent {
        asked: "x".repeat(length),
        session: None,
    };
    assert!(one(code(MAX_SCRIPT_BYTES)).is_ok() && one(asked(MAX_WORDS_BYTES)).is_ok());
    assert_eq!(
        one(code(MAX_SCRIPT_BYTES + 1)),
        Err(Malformed::ScriptTooLong(id("a")))
    );
    assert_eq!(
        one(asked(MAX_WORDS_BYTES + 1)),
        Err(Malformed::WordsTooLong(id("a")))
    );

    let long = Step {
        name: "x".repeat(MAX_NAME_CHARS + 1),
        ..script("a")
    };
    let steps = vec![step("start", Does::Start), long];
    assert_eq!(made(steps, vec![]), Err(Malformed::StepNameLength(id("a"))));

    assert!(StepId::new("x".repeat(MAX_ID_BYTES)).is_some());
    for bad in ["", "1a", "a-b", "a b", "é", &"x".repeat(MAX_ID_BYTES + 1)] {
        assert_eq!(StepId::new(bad), None, "{bad}");
    }
}

#[test]
fn spec_workflow_005_each_gap() {
    let start = || step("start", Does::Start);
    let found = |steps, links| gaps(&made(steps, links).expect("a workflow"));
    let gap = |step: &str, missing| Gap {
        step: id(step),
        missing,
    };
    let alone = found(vec![start()], vec![]);
    assert_eq!(alone, [gap("start", Missing::NothingAfterTheStart)]);

    let (words, code) = (String::from("it is so"), String::from(" \n"));
    let steps = vec![
        start(),
        script("lost"),
        script("after_lost"),
        step("work", Does::Script { code: code.clone() }),
        step(
            "agent",
            Does::Agent {
                asked: code.clone(),
                session: None,
            },
        ),
        step(
            "so",
            Does::If {
                words,
                code: code.clone(),
            },
        ),
        step("ask", Does::Ask { question: code }),
    ];
    let links = vec![
        link("lost", "after_lost", Way::Next),
        link("start", "work", Way::Next),
        link("work", "agent", Way::Next),
        link("agent", "so", Way::Next),
        link("so", "ask", Way::Yes),
    ];
    let expected = [
        gap("lost", Missing::NothingLeadsHere),
        gap("after_lost", Missing::NothingLeadsHere),
        gap("work", Missing::NoScript),
        gap("agent", Missing::NoWords),
        gap("so", Missing::NoScript),
        gap("so", Missing::NoLeadsNowhere),
        gap("ask", Missing::NoWords),
        gap("ask", Missing::YesLeadsNowhere),
        gap("ask", Missing::NoLeadsNowhere),
    ];
    assert_eq!(found(steps, links), expected);
}

#[test]
fn spec_workflow_005_nothing_missing() {
    let question = String::from("Send it?");
    let steps = vec![
        step("start", Does::Start),
        step("ask", Does::Ask { question }),
        script("send"),
        step("stop", Does::Stop),
    ];
    let links = vec![
        link("start", "ask", Way::Next),
        link("ask", "send", Way::Yes),
        link("ask", "stop", Way::No),
    ];
    assert_eq!(gaps(&made(steps, links).expect("a workflow")), []);
}

#[test]
fn spec_workflow_004_a_time_that_is_too_long_to_be_one_is_refused() {
    let starting = |cron: usize, zone: usize| {
        let made = made(vec![step("start", Does::Start)], vec![]).unwrap();
        let (cron, zone) = ("*".repeat(cron), "z".repeat(zone));
        made.starting(Some(Starts::Every { cron, zone }))
    };
    assert!(starting(MAX_CRON_BYTES, MAX_ZONE_BYTES).is_ok());
    for past in [
        starting(MAX_CRON_BYTES + 1, 1),
        starting(1, MAX_ZONE_BYTES + 1),
    ] {
        assert_eq!(past, Err(Malformed::StartsTooLong));
    }
}
