//! The isolated-world script that acts on a page.
//!
//! The document-token check and the steps are one script, in the same world a
//! read uses. The script does not read storage or the address.

use crate::identity::DocumentToken;

use super::elements_world::ElementPrints;
use super::ActBatch;
use super::ActStep;

const ACT: &str = r#"(function(){
var until=__NESSA_UNTIL__;
if(Date.now()>=until){return {mismatch:false,steps:0,fault:"before"};}
var expected=__NESSA_EXPECTED__;
var key="__nessaDocument";
var current=Object.prototype.hasOwnProperty.call(globalThis,key)?globalThis[key]:null;
if(current!==expected){return {mismatch:true,steps:0};}
var steps=__NESSA_STEPS__;
var prints=__NESSA_PRINTS__;
__NESSA_ELEMENTS__
var list=nessaNodes();
for(var shown in prints){
  if(!Object.prototype.hasOwnProperty.call(prints,shown))continue;
  var seen=list[Number(shown)-1];
  if(!seen||nessaPrint(seen)!==prints[shown]){return {mismatch:false,steps:0,fault:"before",changed:true};}
}
var done=0;
function miss(){
  return {mismatch:false,steps:done,fault:done===0?"before":"after"};
}
for(var i=0;i<steps.length;i++){
  if(Date.now()>=until)return miss();
  var step=steps[i];
  var node=step.element?list[step.element-1]:null;
  if(step.kind==="click"){
    if(!node||typeof node.click!=="function")return miss();
    node.click();
  }else if(step.kind==="type"){
    if(!node)return miss();
    node.focus();
    node.value=step.text;
    node.dispatchEvent(new Event("input",{bubbles:true}));
  }else if(step.kind==="press"){
    var target=node||document.body||document.documentElement;
    if(!target)return miss();
    target.dispatchEvent(new KeyboardEvent("keydown",{key:step.key,bubbles:true}));
  }else if(step.kind==="scroll"){
    window.scrollBy(0,step.deltaY||0);
  }else if(step.kind==="select"){
    if(!node)return miss();
    node.value=step.value;
    node.dispatchEvent(new Event("change",{bubbles:true}));
  }else if(step.kind==="waitForLoad"){
    if(document.readyState==="loading")return miss();
  }else{
    return miss();
  }
  done++;
}
return {mismatch:false,steps:done};
})()"#;

const PLANT: &str = r#"(function(){
var expected=__NESSA_EXPECTED__;
var origin=__NESSA_ORIGIN__;
var path=__NESSA_PATH__;
var search=__NESSA_SEARCH__;
var hash=__NESSA_HASH__;
if(String(location.origin)!==origin||String(location.pathname)!==path||String(location.search)!==search||String(location.hash)!==hash){return {mismatch:true};}
var key="__nessaDocument";
var current=Object.prototype.hasOwnProperty.call(globalThis,key)?globalThis[key]:null;
if(current===null){globalThis[key]=expected;return {token:expected};}
if(current===expected){return {token:current};}
return {mismatch:true};
})()"#;

/// The script text, so a test can see that it does not reach storage or the address.
pub fn act_world_source() -> &'static str {
    ACT
}

/// One script: refuse unless the world holds `expected` and every element
/// in `prints` is still the one the person was shown, then run `batch`.
///
/// No step starts once the page's clock reads `until`, in milliseconds since
/// 1970. A page that was busy when the script arrived runs none of it late.
pub fn act_world_script(
    expected: DocumentToken,
    batch: &ActBatch,
    prints: &ElementPrints,
    until: u64,
) -> String {
    let expected = serde_json::to_string(&expected.to_string()).expect("a document token is json");
    let steps = serde_json::to_string(&step_values(batch)).expect("act steps are json");
    let prints = serde_json::to_string(prints).expect("prints are json");
    super::template::fill(
        ACT,
        &[
            ("__NESSA_ELEMENTS__", super::elements_world::ELEMENTS),
            ("__NESSA_EXPECTED__", &expected),
            ("__NESSA_STEPS__", &steps),
            ("__NESSA_PRINTS__", &prints),
            ("__NESSA_UNTIL__", &until.to_string()),
        ],
    )
}

/// Plant `expected` only on the committed page.
///
/// The script compares the origin, path, query, and fragment so a previous
/// document cannot take the new token. It does not return any of them.
pub fn plant_world_script(
    expected: DocumentToken,
    origin: &str,
    path: &str,
    search: &str,
    hash: &str,
) -> String {
    let expected = serde_json::to_string(&expected.to_string()).expect("a document token is json");
    let origin = serde_json::to_string(origin).expect("an origin is json");
    let path = serde_json::to_string(path).expect("a path is json");
    let search = serde_json::to_string(search).expect("a query is json");
    let hash = serde_json::to_string(hash).expect("a fragment is json");
    super::template::fill(
        PLANT,
        &[
            ("__NESSA_EXPECTED__", &expected),
            ("__NESSA_ORIGIN__", &origin),
            ("__NESSA_PATH__", &path),
            ("__NESSA_SEARCH__", &search),
            ("__NESSA_HASH__", &hash),
        ],
    )
}

fn step_values(batch: &ActBatch) -> Vec<serde_json::Value> {
    batch
        .steps()
        .iter()
        .map(|step| match step {
            ActStep::Click { element } => serde_json::json!({"kind": "click", "element": element}),
            ActStep::Type { element, text } => {
                serde_json::json!({"kind": "type", "element": element, "text": text})
            }
            ActStep::Press { key } => serde_json::json!({"kind": "press", "key": key}),
            ActStep::Scroll { delta_y } => {
                serde_json::json!({"kind": "scroll", "deltaY": delta_y.get()})
            }
            ActStep::Select { element, value } => {
                serde_json::json!({"kind": "select", "element": element, "value": value})
            }
            ActStep::WaitForLoad => serde_json::json!({"kind": "waitForLoad"}),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bridge::ActStep;

    const UNTIL: u64 = 1_800_000_000_000;

    #[test]
    fn the_act_script_checks_the_token_before_it_clicks_and_skips_storage() {
        let batch = ActBatch::try_new(vec![ActStep::click(1).unwrap()], false).unwrap();
        let script = act_world_script(
            DocumentToken::from_number(4),
            &batch,
            &ElementPrints::new(),
            UNTIL,
        );
        let check = script.find("current!==expected").unwrap();
        let click = script.find("node.click").unwrap();
        assert!(check < click);
        let source = act_world_source();
        assert!(!source.contains("cookie"));
        assert!(!source.contains("localStorage"));
        assert!(!source.contains("sessionStorage"));
        assert!(!source.contains("location"));
        assert!(script.contains("doc:4"));
    }

    #[test]
    fn spec_browser_024_a_busy_page_runs_no_step_once_the_time_has_passed() {
        let batch = ActBatch::try_new(vec![ActStep::click(1).unwrap()], false).unwrap();
        let script = act_world_script(
            DocumentToken::from_number(4),
            &batch,
            &ElementPrints::new(),
            UNTIL,
        );
        assert!(script.contains("var until=1800000000000;"));
        let checks: Vec<_> = script
            .match_indices("Date.now()>=until")
            .map(|(at, _)| at)
            .collect();
        let document = script.find("current!==expected").unwrap();
        let steps = script.find("for(var i=0;i<steps.length").unwrap();
        let click = script.find("node.click").unwrap();
        assert!(matches!(
            checks[..],
            [first, each] if first < document && steps < each && each < click
        ));
    }

    #[test]
    fn spec_browser_039_an_act_checks_the_shown_elements_before_any_step() {
        let batch = ActBatch::try_new(vec![ActStep::click(3).unwrap()], false).unwrap();
        let prints = ElementPrints::from([(3, "BUTTON\u{1}BUTTON\u{1}Submit\u{1}".to_owned())]);
        let script = act_world_script(DocumentToken::from_number(4), &batch, &prints, UNTIL);
        let checked = script.find("nessaPrint(seen)!==prints[shown]").unwrap();
        let click = script.find("node.click").unwrap();
        assert!(checked < click, "the print is checked before any step runs");
        assert!(script.contains("changed:true"));
        assert!(script.contains("Submit"));
    }

    #[test]
    fn the_plant_script_waits_for_the_committed_path_and_does_not_return_it() {
        let script = plant_world_script(
            DocumentToken::from_number(2),
            "https://wiki.example",
            "/docs",
            "?token=secret",
            "#part",
        );
        let check = script.find("location.search").unwrap();
        let plant = script.find("globalThis[key]=expected").unwrap();
        assert!(check < plant);
        assert!(!script.contains("return {token:expected,"));
        assert!(script.contains("https://wiki.example"));
        assert!(script.contains("/docs"));
    }

    #[test]
    fn spec_browser_039_a_typed_value_that_spells_a_placeholder_is_typed_as_is() {
        let spelled = "__NESSA_PRINTS__ __NESSA_STEPS__ __NESSA_EXPECTED__ __NESSA_ELEMENTS__";
        let batch =
            ActBatch::try_new(vec![ActStep::type_text(2, spelled).unwrap()], false).unwrap();
        for prints in [
            ElementPrints::new(),
            ElementPrints::from([(2, "INPUT\u{1}\u{1}Name\u{1}".to_owned())]),
        ] {
            let script = act_world_script(DocumentToken::from_number(4), &batch, &prints, UNTIL);
            let typed = serde_json::to_string(spelled).unwrap();
            assert!(
                script.contains(&typed),
                "the typed value reaches the page unchanged"
            );
            assert!(
                script.contains("var prints={"),
                "the prints placeholder is filled once"
            );
        }
    }

    #[test]
    fn a_path_that_spells_a_placeholder_is_compared_as_is() {
        let script = plant_world_script(
            DocumentToken::from_number(2),
            "https://wiki.example",
            "/__NESSA_HASH__",
            "?q=__NESSA_ORIGIN__",
            "#part",
        );
        assert!(script.contains("var path=\"/__NESSA_HASH__\";"));
        assert!(script.contains("var search=\"?q=__NESSA_ORIGIN__\";"));
        assert!(script.contains("var hash=\"#part\";"));
    }
}
