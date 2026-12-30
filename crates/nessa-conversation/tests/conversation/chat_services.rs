use super::*;
use crate::application::{ChatServices, CompanionWords, ConversationFuture};
use nessa_session_view::view::CompanionLends;
use std::sync::{
    atomic::{AtomicBool, AtomicUsize, Ordering},
    Arc,
};

#[derive(Default)]
struct OneServer {
    is_over: AtomicBool,
    still_runs: AtomicBool,
    asked: AtomicUsize,
}

impl ChatServices for OneServer {
    fn beside(&self, _: &ConversationId) -> Option<CompanionWords> {
        (!self.is_over.load(Ordering::SeqCst)).then(|| CompanionWords {
            at: Some("1".into()),
            title: "Services".into(),
            status: Some("1 running".into()),
            lends: CompanionLends::Everything,
        })
    }

    fn chat_goes<'a>(&'a self, _: &'a ConversationId) -> ConversationFuture<'a, ()> {
        Box::pin(async {
            self.asked.fetch_add(1, Ordering::SeqCst);
            if self.still_runs.load(Ordering::SeqCst) {
                return Err(ConversationError::MethodUnavailable);
            }
            self.is_over.store(true, Ordering::SeqCst);
            Ok(())
        })
    }
}

fn beside(
    root: &Path,
    services: Arc<OneServer>,
) -> (
    ConversationService,
    Arc<RecordStorage>,
    Arc<LocalConversationStore>,
) {
    let wiring = crate::application::ConversationWiring {
        chat_services: Some(services),
        ..Default::default()
    };
    fixture_with_wiring(root, Arc::new(ProviderFactory::default()), wiring)
}

async fn create(service: &ConversationService, target: &ConversationId) {
    let created = service.create(
        target.clone(),
        caller("create"),
        RequestedConversation::default(),
    );
    created.await.unwrap();
}

#[tokio::test]
async fn spec_services_004_still_running_holds_it() {
    let directory = tempfile::tempdir().unwrap();
    let services = Arc::new(OneServer::default());
    services.still_runs.store(true, Ordering::SeqCst);
    let (service, storage, metadata) = beside(&directory.path().join("data"), services.clone());
    let target = id();
    create(&service, &target).await;

    let held = service.delete(target.clone(), caller("delete")).await;
    let Err(ConversationError::DeletionIncomplete(failures)) = held else {
        panic!("a chat whose server still runs was deleted: {held:?}");
    };
    assert!(failures.services.is_some());

    services.still_runs.store(false, Ordering::SeqCst);
    let again = service.delete(target.clone(), caller("delete-again")).await;
    match again {
        Ok(_) => {}
        Err(ConversationError::DeletionIncomplete(failures)) => {
            assert!(failures.services.is_none(), "{failures:?}");
        }
        Err(error) => panic!("{error:?}"),
    }
    assert!(services.is_over.load(Ordering::SeqCst));
    assert!(services.asked.load(Ordering::SeqCst) >= 2);
    retire(service, storage, metadata).await;
}

#[tokio::test]
async fn spec_services_010_there_after_a_restart() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let services = Arc::new(OneServer::default());
    let target = id();
    let (service, storage, metadata) = beside(&root, services.clone());
    create(&service, &target).await;
    retire(service, storage, metadata).await;

    let (service, storage, metadata) = beside(&root, services.clone());
    let shown = service
        .read(target.clone(), caller("read"))
        .await
        .unwrap()
        .companions;
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].title, "Services");
    services.is_over.store(true, Ordering::SeqCst);
    let shown = service
        .read(target.clone(), caller("read-again"))
        .await
        .unwrap();
    assert!(shown.companions.is_empty());
    retire(service, storage, metadata).await;
}
