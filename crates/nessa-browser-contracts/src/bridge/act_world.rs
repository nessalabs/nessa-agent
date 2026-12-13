//! The isolated-world script that acts on a page.
//!
//! The document-token check and the steps are one script, in the same world a
//! read uses. The script does not read storage or the address.

use crate::identity::DocumentToken;

use super::ActBatch;
use super::ActStep;

const ACT: &str = r#"(function(){
var expected=__NESSA_EXPECTED__;
var key="__nessaDocument";
var current=Object.prototype.hasOwnProperty.call(globalThis,key)?globalThis[key]:null;
if(current!==expected){return {mismatch:true,steps:0};}
var steps=__NESSA_STEPS__;
var nodes=document.querySelectorAll("a,button,input,textarea,select,h1,h2,h3,[role]");
var list=[];
for(var n=0;n<nodes.length;n++){
  var node=nodes[n];
  if(node.closest&&node.closest("iframe"))continue;
  list.push(node);
}
var done=0;
function miss(){
  return {mismatch:false,steps:done,fault:done===0?"before":"after"};
}
for(var i=0;i<steps.length;i++){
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

/// One script: refuse unless the world holds `expected`, then run `batch`.
pub fn act_world_script(expected: DocumentToken, batch: &ActBatch) -> String {
    let expected = serde_json::to_string(&expected.to_string()).expect("a document token is json");
    let steps = serde_json::to_string(&step_values(batch)).expect("act steps are json");
    ACT.replace("__NESSA_EXPECTED__", &expected)
        .replace("__NESSA_STEPS__", &steps)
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
    PLANT
        .replace("__NESSA_EXPECTED__", &expected)
        .replace("__NESSA_ORIGIN__", &origin)
        .replace("__NESSA_PATH__", &path)
        .replace("__NESSA_SEARCH__", &search)
        .replace("__NESSA_HASH__", &hash)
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

    #[test]
    fn the_act_script_checks_the_token_before_it_clicks_and_skips_storage() {
        let batch = ActBatch::try_new(vec![ActStep::click(1).unwrap()], false).unwrap();
        let script = act_world_script(DocumentToken::from_number(4), &batch);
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
}
