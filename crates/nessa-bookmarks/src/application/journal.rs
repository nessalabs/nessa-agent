use serde_json::{json, Value};

use crate::domain::{Before, Item, ItemId, Step, Stepped};

fn put(value: &mut Value, key: &str, text: Option<&str>) {
    if let Some(text) = text {
        value[key] = json!(text);
    }
}

fn with_item(value: &mut Value, item: &Item) {
    put(value, "name", Some(item.name()));
    put(value, "url", item.url());
}

fn with_place(value: &mut Value, folder: Option<&ItemId>, next: Option<&ItemId>) {
    put(value, "folder", folder.map(ItemId::as_str));
    put(value, "before", next.map(ItemId::as_str));
}

pub(super) fn step(step: &Step) -> Value {
    match step {
        Step::Add {
            id,
            item,
            folder,
            before,
        } => {
            let mut value = json!({ "kind": "add", "id": id.as_str() });
            with_item(&mut value, item);
            with_place(&mut value, folder.as_ref(), before.as_ref());
            value
        }
        Step::Rename { id, name } => {
            json!({ "kind": "rename", "id": id.as_str(), "name": name })
        }
        Step::Move { id, folder, before } => {
            let mut value = json!({ "kind": "move", "id": id.as_str() });
            with_place(&mut value, folder.as_ref(), before.as_ref());
            value
        }
        Step::Delete { id } => json!({ "kind": "delete", "id": id.as_str() }),
    }
}

fn was(before: &Before) -> Value {
    let mut value = json!({ "id": before.id.as_str() });
    with_item(&mut value, &before.item);
    with_place(&mut value, before.folder.as_ref(), before.next.as_ref());
    value
}

pub(super) fn done(steps: &[Stepped]) -> String {
    let steps = steps.iter().map(|done| {
        let before: Vec<_> = done.before.iter().map(was).collect();
        json!({ "step": step(&done.step), "was": before })
    });
    Value::Array(steps.collect()).to_string()
}
