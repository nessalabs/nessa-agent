use std::time::Duration;

use nessa_timer::clock;
use serde::Serialize;
use serde_json::Value;
use tokio::sync::mpsc::{channel, Receiver};
use wry::WebView;

use nessa_browser_desk::read_world;

const MOST_KEPT: usize = 64;
const LONGEST_MARK: usize = 64;
const LONGEST_ANSWER: usize = 32 * 1024;
const LONGEST_COMPONENT: usize = 4 * 1024;
const ELEMENT_WAIT: Duration = Duration::from_millis(1_000);
const COMPONENT_WAIT: Duration = Duration::from_millis(350);

#[derive(Debug, PartialEq, Serialize)]
pub struct Pointed {
    element: Value,
    component: Option<Value>,
}

pub(super) struct Asked {
    element: Receiver<String>,
    component: Receiver<String>,
}

pub(super) fn page_script() -> &'static str {
    include_str!("../browser-point.js")
}

fn ask_script(on: bool, keep: &[String], taken: Option<&str>) -> Result<String, String> {
    let mut marks = keep.iter().map(String::as_str).chain(taken);
    if keep.len() > MOST_KEPT || marks.any(|mark| mark.len() > LONGEST_MARK) {
        return Err("Too many picked elements".to_owned());
    }
    let keep = serde_json::to_string(keep).map_err(|error| error.to_string())?;
    let taken = serde_json::to_string(&taken).map_err(|error| error.to_string())?;
    Ok(format!(
        "globalThis.nessaPoint?.({on}, {keep}, {taken}) ?? null"
    ))
}

pub(super) fn ask(
    view: &WebView,
    on: bool,
    keep: &[String],
    taken: Option<&str>,
) -> Result<Option<Asked>, String> {
    let script = ask_script(on, keep, taken)?;
    let (told_component, component) = channel(1);
    if on {
        view.evaluate_script_with_callback(include_str!("../browser-component.js"), move |raw| {
            let _ = told_component.try_send(raw);
        })
        .map_err(|error| error.to_string())?;
    }
    let (told_element, element) = channel(1);
    view.evaluate_script_in_world_with_callback(read_world(), &script, move |raw| {
        let _ = told_element.try_send(raw);
    })
    .map_err(|error| error.to_string())?;
    Ok(on.then_some(Asked { element, component }))
}

pub(super) async fn answer(mut asked: Asked) -> Option<Pointed> {
    let element = clock::timeout(ELEMENT_WAIT, asked.element.recv())
        .await
        .ok()?
        .and_then(|raw| object(&raw, LONGEST_ANSWER))?;
    let component = clock::timeout(COMPONENT_WAIT, asked.component.recv())
        .await
        .ok()
        .flatten()
        .and_then(|raw| object(&raw, LONGEST_COMPONENT));
    Some(Pointed { element, component })
}

fn object(raw: &str, longest: usize) -> Option<Value> {
    if raw.len() > longest {
        return None;
    }
    serde_json::from_str::<Value>(raw)
        .ok()
        .filter(Value::is_object)
}

#[cfg(test)]
mod tests {
    use super::{answer, ask_script, channel, Asked, Pointed, LONGEST_ANSWER, MOST_KEPT};
    use serde_json::json;

    fn asked(element: Option<&str>, component: Option<&str>) -> Asked {
        let (tell_element, element_heard) = channel(1);
        let (tell_component, component_heard) = channel(1);
        if let Some(raw) = element {
            tell_element.try_send(raw.to_owned()).unwrap();
        }
        if let Some(raw) = component {
            tell_component.try_send(raw.to_owned()).unwrap();
        }
        Asked {
            element: element_heard,
            component: component_heard,
        }
    }

    #[test]
    fn spec_pagepoint_002_marks_reach_the_page_as_text_and_never_as_code() {
        let script = ask_script(
            true,
            &["1-1".to_owned(), "\"]); alert(1".to_owned()],
            Some("1-2\""),
        )
        .unwrap();
        assert_eq!(
            script,
            "globalThis.nessaPoint?.(true, [\"1-1\",\"\\\"]); alert(1\"], \"1-2\\\"\") ?? null"
        );
        assert!(ask_script(true, &vec!["1".to_owned(); MOST_KEPT + 1], None).is_err());
        assert!(ask_script(true, &["x".repeat(65)], None).is_err());
        assert!(ask_script(true, &[], Some(&"x".repeat(65))).is_err());
    }

    #[tokio::test]
    async fn spec_pagepoint_002_only_an_object_within_bounds_is_an_answer() {
        assert_eq!(answer(asked(Some("null"), None)).await, None);
        assert_eq!(answer(asked(Some("\"text\""), None)).await, None);
        let long = json!({ "html": "x".repeat(LONGEST_ANSWER) }).to_string();
        assert_eq!(answer(asked(Some(&long), None)).await, None);
        assert_eq!(
            answer(asked(Some("{\"id\":\"1\"}"), Some("null"))).await,
            Some(Pointed {
                element: json!({ "id": "1" }),
                component: None,
            })
        );
        assert_eq!(
            answer(asked(Some("{\"id\":\"1\"}"), Some("{\"names\":[\"App\"]}"))).await,
            Some(Pointed {
                element: json!({ "id": "1" }),
                component: Some(json!({ "names": ["App"] })),
            })
        );
    }
}
