use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use nessa_agent_launch::spec::EgressProvider;
use nessa_model_egress::application::{
    same_model, EgressStoreError, KeyModelLists, KeyModels, ModelGateway, ModelKeys, ProviderKey,
};
use nessa_model_egress::infrastructure::fake::FakeGateway;

#[derive(Default)]
struct Keys(Mutex<Option<String>>);

#[async_trait]
impl ModelKeys for Keys {
    async fn key(
        &self,
        _: &str,
        group: &str,
        _: EgressProvider,
    ) -> Result<Option<ProviderKey>, EgressStoreError> {
        if group == "unreadable" {
            return Err(EgressStoreError::Unavailable("closed".into()));
        }
        Ok(self.0.lock().unwrap().clone().map(ProviderKey::new))
    }
}

fn listed(models: &[&str]) -> KeyModels {
    KeyModels::Listed(models.iter().map(|model| (*model).to_owned()).collect())
}

fn lists(key: Option<&str>) -> (Arc<Keys>, Arc<FakeGateway>, Arc<KeyModelLists>) {
    let keys = Arc::new(Keys(Mutex::new(key.map(str::to_owned))));
    let gateway = Arc::new(FakeGateway::new(EgressProvider::Openai));
    let providers = vec![gateway.clone() as Arc<dyn ModelGateway>];
    let lists = Arc::new(KeyModelLists::new(keys.clone(), providers));
    (keys, gateway, lists)
}

const OPENAI: EgressProvider = EgressProvider::Openai;

#[tokio::test(start_paused = true)]
async fn spec_macc_007_one_list_per_key() {
    let (_, gateway, lists) = lists(Some("sk-one"));
    gateway.list_models(listed(&["a"]));
    let (first, second) = tokio::join!(
        lists.of("org", "team", OPENAI),
        lists.of("org", "team", OPENAI)
    );
    assert_eq!((&*first, &*second), (&listed(&["a"]), &listed(&["a"])));
    assert_eq!(gateway.listings(), 1);

    gateway.list_models(listed(&["a", "b"]));
    tokio::time::advance(Duration::from_secs(14 * 60)).await;
    assert_eq!(*lists.of("org", "team", OPENAI).await, listed(&["a"]));
    tokio::time::advance(Duration::from_secs(61)).await;
    assert_eq!(*lists.of("org", "team", OPENAI).await, listed(&["a", "b"]));
    assert_eq!(gateway.listings(), 2);
}

#[tokio::test(start_paused = true)]
async fn spec_macc_007_a_replaced_key_is_asked_at_once() {
    let (keys, gateway, lists) = lists(Some("sk-one"));
    gateway.list_models(listed(&["a"]));
    assert_eq!(*lists.of("org", "team", OPENAI).await, listed(&["a"]));
    *keys.0.lock().unwrap() = Some("sk-two".into());
    gateway.list_models(listed(&["b"]));
    assert_eq!(*lists.of("org", "team", OPENAI).await, listed(&["b"]));
}

#[tokio::test(start_paused = true)]
async fn spec_macc_007_no_answer_is_asked_again_within_a_minute() {
    let (_, gateway, lists) = lists(Some("sk-one"));
    assert_eq!(*lists.of("org", "team", OPENAI).await, KeyModels::Unknown);
    gateway.list_models(listed(&["a"]));
    assert_eq!(*lists.of("org", "team", OPENAI).await, KeyModels::Unknown);
    tokio::time::advance(Duration::from_secs(61)).await;
    assert_eq!(*lists.of("org", "team", OPENAI).await, listed(&["a"]));
}

#[tokio::test]
async fn spec_macc_007_without_a_readable_key_nothing_is_asked() {
    let (_, gateway, lists) = lists(None);
    gateway.list_models(listed(&["a"]));
    assert_eq!(*lists.of("org", "team", OPENAI).await, KeyModels::Unknown);
    let anthropic = EgressProvider::Anthropic;
    assert_eq!(
        *lists.of("org", "team", anthropic).await,
        KeyModels::Unknown
    );
    assert_eq!(
        *lists.of("org", "unreadable", OPENAI).await,
        KeyModels::Unknown
    );
    assert_eq!(gateway.listings(), 0);
}

#[test]
fn spec_macc_007_a_dated_release_is_the_model_it_is_a_release_of() {
    assert!(same_model("gpt-5.5", "gpt-5.5"));
    assert!(same_model("gpt-5.5-2026-04-23", "gpt-5.5"));
    assert!(same_model("claude-opus-5-5-20261001", "claude-opus-5-5"));
    assert!(same_model("claude-haiku-4-5", "claude-haiku-4-5-20251001"));
    assert!(!same_model("gpt-5.5-mini", "gpt-5.5"));
    assert!(!same_model("claude-opus-5-5", "claude-opus-5"));
    assert!(!same_model("model-20251001", "model-20251002"));
}
