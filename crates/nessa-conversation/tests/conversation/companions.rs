use super::*;
use nessa_auth_ports::application::ports::PortFuture;
use nessa_auth_ports::application::session::AuthenticatedSession;

struct Someone;

impl SignedIn for Someone {
    fn session(&self) -> &AuthenticatedSession {
        unreachable!("only a use of a tool asks who signed in")
    }

    fn may_still_call(&self, _: &'static str) -> PortFuture<'_, bool> {
        Box::pin(async { Ok(true) })
    }
}

pub(in crate::application) fn someones() -> SetterSignIn {
    SetterSignIn(Arc::new(Someone))
}

fn chat(n: u8) -> ConversationId {
    ConversationId::new(&format!("00000000-0000-4000-8000-0000000000{n:02}")).unwrap()
}

fn companion(app: Option<&str>, view: &str, title: &str) -> KeptCompanion {
    KeptCompanion {
        companion: Companion {
            key: CompanionKey {
                owner: app.map_or(CompanionOwner::Nessa, |app| {
                    CompanionOwner::App(ExtensionAppId::new(app).unwrap())
                }),
                view: view.to_owned(),
            },
            words: CompanionWords {
                at: None,
                title: title.to_owned(),
                status: None,
                lends: CompanionLends::Everything,
            },
        },
        set_by: PrincipalId::new("app").unwrap(),
        signed_in: someones(),
        set_for: PrincipalId::new("person").unwrap(),
        organization: OrganizationId::new("org").unwrap(),
        last_use: None,
    }
}

fn titles(companions: &Companions, chat: &ConversationId) -> Vec<String> {
    let kept = companions.kept(chat).into_iter();
    kept.map(|one| one.companion.words.title).collect()
}

#[test]
fn spec_companion_001_set_again_keeps_the_place() {
    let companions = Companions::default();
    for (view, title, changed) in [
        ("a", "A", true),
        ("b", "B", true),
        ("a", "A2", true),
        ("a", "A2", false),
    ] {
        let set = companions.set(&chat(1), companion(None, view, title));
        assert_eq!(set, Ok(changed), "{title}");
    }
    assert_eq!(titles(&companions, &chat(1)), ["A2", "B"]);
    assert!(companions.kept(&chat(2)).is_empty());
}

#[test]
fn spec_lent_011_a_uses_number_is_the_time_or_one_more_than_the_last() {
    let companions = Companions::default();
    let phone = companion(None, "phone", "Phone");
    companions.set(&chat(1), phone.clone()).unwrap();
    for (now, number) in [(500, 500), (500, 501), (400, 502), (900, 900)] {
        let used = companions.used(&chat(1), &phone, "tap", Vec::new(), now);
        assert_eq!(used, Some(number));
        let last = companions.kept(&chat(1)).remove(0).last_use.unwrap();
        assert_eq!(last.number, number);
    }
}

#[test]
fn the_same_view_id_of_two_owners_is_two_companions() {
    let companions = Companions::default();
    companions
        .set(&chat(1), companion(None, "phone", "Nessa's"))
        .unwrap();
    let plugins = companion(Some("phones"), "phone", "Plugin's");
    companions.set(&chat(1), plugins.clone()).unwrap();
    assert!(companions.remove(&chat(1), &plugins.companion.key, None));
    assert!(!companions.remove(&chat(1), &plugins.companion.key, None));
    assert_eq!(titles(&companions, &chat(1)), ["Nessa's"]);
}

#[test]
fn spec_companion_004_ninth_refused_with_nothing_changed() {
    let companions = Companions::default();
    for n in 0..MAX_COMPANIONS {
        let view = format!("v{n}");
        let one = companion(None, &view, &view);
        assert!(!companions.has_no_room(&chat(1), &one.companion.key));
        companions.set(&chat(1), one).unwrap();
    }
    let ninth = companion(None, "ninth", "Ninth");
    assert!(companions.has_no_room(&chat(1), &ninth.companion.key));
    assert_eq!(companions.set(&chat(1), ninth), Err(CompanionsFull));
    assert_eq!(companions.kept(&chat(1)).len(), MAX_COMPANIONS);
    let again = companion(None, "v3", "renamed");
    assert!(!companions.has_no_room(&chat(1), &again.companion.key));
    assert_eq!(companions.set(&chat(1), again), Ok(true));
}

#[tokio::test]
async fn waking_tells_only_chats_that_have_a_companion() {
    let companions = Companions::default();
    let changes = LiveChanges::default();
    let (with, without) = (changes.subscribe(&chat(1)), changes.subscribe(&chat(2)));
    companions.set(&chat(1), companion(None, "a", "A")).unwrap();
    companions.wake(&changes);
    assert!(with.has_changed().unwrap());
    assert!(!without.has_changed().unwrap());
    companions.forget(&chat(1)).await;
    assert!(companions.is_empty());
}
