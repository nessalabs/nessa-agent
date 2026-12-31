use super::*;
use crate::application::{
    AskedStart, AskedVersion, ChosenStart, ConversationWiring, ExactVersion, PinnedStart,
    SavedStart, SavedStartProblem, SavedStarts,
};
use crate::domain::{ReplyStyle, StyleRole};
use nessa_agent_domain::model_metadata::value_objects::EffortLevel;
use nessa_auth_ports::domain::OrganizationId;
use std::sync::atomic::{AtomicU32, Ordering};

struct Shelf {
    in_use: AtomicU32,
    model: Mutex<Option<String>>,
    effort: Mutex<Option<EffortLevel>>,
}

#[async_trait::async_trait]
impl SavedStarts for Shelf {
    async fn choose(
        &self,
        organization: &OrganizationId,
        person: &PrincipalId,
        asked: &AskedStart,
    ) -> Result<ChosenStart, SavedStartProblem> {
        let mut skills = Vec::new();
        for skill in &asked.skills {
            if skill.name != "review" {
                return Err(SavedStartProblem::NotFound);
            }
            let version = skill.version;
            skills.push(ExactVersion {
                name: skill.name.clone(),
                version: version.unwrap_or_else(|| self.in_use.load(Ordering::SeqCst)),
            });
        }
        Ok(ChosenStart {
            start: SavedStart {
                organization: organization.as_str().into(),
                person: person.as_str().into(),
                agent: None,
                skills,
            },
            agent: None,
            model: self.model.lock().unwrap().clone(),
            effort: self.effort.lock().unwrap().clone(),
        })
    }

    async fn told(&self, start: &SavedStart) -> Result<String, SavedStartProblem> {
        Ok(format!("review {}", start.skills[0].version))
    }
}

fn shelf(version: u32) -> Arc<Shelf> {
    Arc::new(Shelf {
        in_use: AtomicU32::new(version),
        model: Mutex::default(),
        effort: Mutex::default(),
    })
}

fn with(shelf: &Arc<Shelf>, wiring: &mut ConversationWiring) {
    wiring.saved_starts = Some(shelf.clone());
}

fn starting(name: &str, version: Option<u32>) -> RequestedConversation {
    RequestedConversation {
        starts_with: Some(AskedStart {
            agent: None,
            skills: vec![AskedVersion {
                name: name.into(),
                version,
            }],
        }),
        ..RequestedConversation::default()
    }
}

fn told(fixture: &Fixture) -> Vec<Option<String>> {
    let briefs = std::mem::take(&mut *fixture.source.briefs.lock().unwrap());
    let texts = briefs.into_iter().map(|brief| brief.saved);
    texts.map(|saved| saved.map(|saved| saved.text)).collect()
}

#[tokio::test]
async fn spec_defs_012_a_chat_keeps_the_versions_it_started_with() {
    let shelf = shelf(1);
    let fixture = Fixture::with_wiring(|_, _, wiring| with(&shelf, wiring));
    let chat = new_id();
    let person = caller("person", "create");
    let made = fixture
        .service
        .create(chat.clone(), person, starting("review", None));
    made.await.unwrap();
    let first = told(&fixture);
    assert!(
        first.iter().all(|text| text.as_deref() == Some("review 1")),
        "{first:?}"
    );
    assert!(!first.is_empty());

    shelf.in_use.store(2, Ordering::SeqCst);
    fixture.service.shutdown().await.unwrap();
    let fixture = fixture.restarted_with_wiring(|_, _, wiring| with(&shelf, wiring));
    let kept = fixture.service.started_with(&chat).await.unwrap().unwrap();
    assert_eq!(kept.skills[0].version, 1);
    assert_eq!(kept.person, "person");
    fixture.says(&chat, "after").await;
    let later = told(&fixture);
    assert!(
        later.iter().all(|text| text.as_deref() == Some("review 1")),
        "{later:?}"
    );
    assert!(!later.is_empty());
}

#[tokio::test]
async fn spec_defs_012_a_chat_that_asked_for_nothing_is_a_plain_one() {
    let shelf = shelf(1);
    let fixture = Fixture::with_wiring(|_, _, wiring| with(&shelf, wiring));
    let chat = new_id();
    let person = caller("person", "create");
    let plain = RequestedConversation::default();
    fixture
        .service
        .create(chat.clone(), person, plain)
        .await
        .unwrap();
    assert_eq!(fixture.service.started_with(&chat).await.unwrap(), None);
    assert!(told(&fixture).iter().all(Option::is_none));
}

#[tokio::test]
async fn spec_defs_013_what_the_caller_says_wins_over_the_agents_own_model() {
    let shelf = shelf(1);
    *shelf.model.lock().unwrap() = Some("claude-of-the-agent".into());
    let fixture = Fixture::with_wiring(|_, _, wiring| with(&shelf, wiring));
    for (asked, runs) in [
        (None, "claude-of-the-agent"),
        (Some("claude-of-the-caller"), "claude-of-the-caller"),
    ] {
        let wanted = RequestedConversation {
            model: asked.map(str::to_owned),
            ..starting("review", Some(1))
        };
        let person = caller("person", runs);
        fixture
            .service
            .create(new_id(), person, wanted)
            .await
            .unwrap();
        assert_eq!(fixture.asked().last().unwrap().1, runs);
    }
}

#[tokio::test]
async fn spec_defs_013_a_start_that_cannot_be_had_makes_no_chat() {
    let shelf = shelf(1);
    let fixture = Fixture::with_wiring(|_, _, wiring| with(&shelf, wiring));
    let refused = async |wanted| {
        let chat = new_id();
        let person = caller("person", "create");
        let made = fixture.service.create(chat.clone(), person, wanted).await;
        let read = fixture.service.read(chat, caller("person", "read")).await;
        assert!(matches!(read, Err(ConversationError::NotFound)));
        made.err()
    };
    let missing = refused(starting("nothing", None)).await;
    assert!(matches!(
        missing,
        Some(ConversationError::SavedStart(SavedStartProblem::NotFound))
    ));
    fixture
        .source
        .factory
        .uninstructed
        .store(true, Ordering::SeqCst);
    let untold = refused(starting("review", None)).await;
    assert!(matches!(
        untold,
        Some(ConversationError::SavedStart(SavedStartProblem::NotUsable))
    ));
}

#[tokio::test]
async fn spec_defs_013_an_effort_the_model_lacks_is_left_out_or_not_usable() {
    let shelf = shelf(1);
    *shelf.effort.lock().unwrap() = Some(EffortLevel::new("high".to_owned()).unwrap());
    let fixture = Fixture::with_wiring(|_, _, wiring| with(&shelf, wiring));
    let create = async |wanted| {
        let person = caller("person", "create");
        fixture.service.create(new_id(), person, wanted).await
    };
    let its_own = create(starting("review", None)).await;
    assert!(matches!(
        its_own,
        Err(ConversationError::SavedStart(SavedStartProblem::NotUsable))
    ));
    let callers = RequestedConversation {
        model: Some("claude-of-the-caller".into()),
        ..starting("review", None)
    };
    create(callers).await.unwrap();
}

#[tokio::test]
async fn spec_defs_013_a_start_that_was_not_finished_is_chosen_again() {
    let shelf = shelf(2);
    let mut styles = None;
    let fixture = Fixture::with_wiring(|_, _, wiring| {
        with(&shelf, wiring);
        styles.clone_from(&wiring.reply_styles);
    });
    let styles = styles.unwrap();
    let left = |saved| PinnedStart {
        role: StyleRole::Thread,
        style: ReplyStyle::Plain,
        job: None,
        steps: None,
        effort: None,
        saved: Some(saved),
    };
    let old = SavedStart {
        organization: "organization".into(),
        person: "person".into(),
        agent: None,
        skills: vec![ExactVersion {
            name: "review".into(),
            version: 1,
        }],
    };
    for (wanted, version) in [
        (starting("review", None), Some(2)),
        (RequestedConversation::default(), None),
    ] {
        let chat = new_id();
        styles.pin(&chat, left(old.clone())).await.unwrap();
        let person = caller("person", "create");
        let made = fixture.service.create(chat.clone(), person, wanted).await;
        made.unwrap();
        let kept = fixture.service.started_with(&chat).await.unwrap();
        assert_eq!(kept.map(|kept| kept.skills[0].version), version);
    }
}
