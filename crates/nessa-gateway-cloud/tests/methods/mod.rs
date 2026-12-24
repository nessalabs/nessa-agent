mod account;
mod computer;
mod docs;
mod front;
mod page_builders;
mod publish;
mod usage;
mod webhooks;

use nessa_contract_cloud::methods::names;
use serde_json::json;

#[tokio::test]
async fn each_of_the_67_methods_refuses_a_param_it_does_not_name() {
    let front = front::Front::default();
    assert_eq!(names::ALL.len(), 67);
    let person = front::signed_in("person");
    for method in names::ALL {
        let refused = front.answers(&person, method, json!({"undeclared": true}));
        assert_eq!(
            refused.await["error"],
            json!({"code": "invalid_request", "applied": "no"}),
            "{method}"
        );
    }
}
