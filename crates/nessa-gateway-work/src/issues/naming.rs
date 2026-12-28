use nessa_gateway_frame::{AdmittedAs, Caller, Refused};
use nessa_issues::domain::{Actor, AskedFor};
use nessa_product_values::SharedRefusal;
use serde::Serialize;

pub(super) fn author(caller: &Caller) -> Actor {
    match caller.admitted_as() {
        AdmittedAs::App { app, person, .. } => Actor::App {
            app: app.clone(),
            person: person.clone(),
        },
        AdmittedAs::Owner
        | AdmittedAs::Grant { .. }
        | AdmittedAs::Share { .. }
        | AdmittedAs::Visitor { .. } => Actor::Person(caller.principal().clone()),
    }
}

pub(super) fn asked_for<E>(asked: &impl Serialize) -> Result<AskedFor, Refused<E>> {
    serde_json::to_vec(asked)
        .map(|canonical| AskedFor::of(&canonical))
        .map_err(|_| Refused::Shared(SharedRefusal::Unavailable))
}
