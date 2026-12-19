//! The page's numbered elements, as one place says them.
//!
//! A read numbers the elements it lists, an act finds element N again by the
//! same numbering, and a card describes element N to the person. All three
//! run this text in the read world, so the agent's name for an element, the
//! person's name for it, and the node an act touches are one answer.

use std::collections::BTreeMap;

use crate::identity::DocumentToken;

pub(crate) const ELEMENTS: &str = r#"function nessaNodes(){
  var nodes=document.querySelectorAll("a,button,input,textarea,select,h1,h2,h3,[role]");
  var list=[];
  for(var n=0;n<nodes.length;n++){
    var node=nodes[n];
    if(node.closest&&node.closest("iframe"))continue;
    list.push(node);
  }
  return list;
}
function nessaTrim(text){return String(text||"").replace(/\s+/g," ").trim();}
function nessaSeen(node){
  var tag=String(node.tagName||"").toLowerCase();
  if(tag==="input"){
    var type=String(node.getAttribute("type")||"").toLowerCase();
    if(type==="submit"||type==="button"||type==="reset")return nessaTrim(node.value);
    return "";
  }
  if(tag==="textarea"||tag==="select")return "";
  return nessaTrim(node.innerText);
}
function nessaLabel(node){
  if(node.labels&&node.labels.length)return nessaTrim(node.labels[0].innerText);
  return "";
}
function nessaName(node){
  var name=nessaSeen(node)||nessaLabel(node)||nessaTrim(node.getAttribute("aria-label"))||nessaTrim(node.getAttribute("placeholder"))||nessaTrim(node.getAttribute("name"));
  return name.slice(0,200);
}
function nessaRole(node){return String(node.getAttribute("role")||node.tagName||"generic").slice(0,80);}
function nessaLabels(node){
  return [nessaLabel(node).slice(0,200),nessaTrim(node.getAttribute("aria-label")).slice(0,200)];
}
function nessaNodeId(node){
  var key="__nessaNodes";
  if(!Object.prototype.hasOwnProperty.call(globalThis,key)){
    Object.defineProperty(globalThis,key,{value:{ids:new WeakMap(),next:1}});
  }
  var held=globalThis[key];
  if(!held.ids.has(node)){held.ids.set(node,held.next);held.next+=1;}
  return String(held.ids.get(node));
}
function nessaPrint(node){
  return [String(node.tagName||""),nessaRole(node),nessaName(node)].concat(nessaLabels(node),[nessaNodeId(node)]).join("\u0001");
}
function nessaHidden(node){
  if(!node.getBoundingClientRect)return true;
  var box=node.getBoundingClientRect();
  if(box.width<=0||box.height<=0)return true;
  var style=getComputedStyle(node);
  if(style.visibility==="hidden"||style.display==="none")return true;
  for(var at=node;at&&at.nodeType===1;at=at.parentElement){
    if(Number(getComputedStyle(at).opacity)===0)return true;
  }
  return false;
}
"#;

const DESCRIBE: &str = r#"(function(){
var expected=__NESSA_EXPECTED__;
var key="__nessaDocument";
var current=Object.prototype.hasOwnProperty.call(globalThis,key)?globalThis[key]:null;
if(current!==expected){return {mismatch:true};}
__NESSA_ELEMENTS__
var wanted=__NESSA_WANTED__;
var list=nessaNodes();
var described=[];
for(var i=0;i<wanted.length;i++){
  var node=list[wanted[i]-1];
  if(!node){described.push({element:wanted[i],missing:true});continue;}
  var name=nessaName(node);
  var labelled=nessaLabels(node).filter(function(label){return label&&label!==name;})[0]||null;
  described.push({element:wanted[i],role:nessaRole(node),name:name,labelled:labelled,hidden:nessaHidden(node),print:nessaPrint(node)});
}
return {mismatch:false,elements:described};
})()"#;

/// The script that describes elements `wanted` on the document `expected`.
/// It never binds a token: a world that holds another, or none, answers
/// `mismatch`.
pub fn describe_world_script(expected: DocumentToken, wanted: &[u32]) -> String {
    let expected = serde_json::to_string(&expected.to_string()).expect("a document token is json");
    let wanted = serde_json::to_string(wanted).expect("element numbers are json");
    super::template::fill(
        DESCRIBE,
        &[
            ("__NESSA_ELEMENTS__", ELEMENTS),
            ("__NESSA_EXPECTED__", &expected),
            ("__NESSA_WANTED__", &wanted),
        ],
    )
}

/// One described element, as the page said it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DescribedElement {
    /// The element number, from 1, as the agent's last read numbered it.
    pub element: u32,
    /// Its role, or its tag where it names none.
    pub role: String,
    /// What it shows: its visible text, then its label, then its other names.
    pub name: String,
    /// Its accessible label, where that says something other than `name`.
    pub labelled: Option<String>,
    /// Whether it takes no space or is not drawn.
    pub hidden: bool,
    /// What an act compares to be sure it touches this element. Never sent
    /// past the host.
    pub print: String,
}

/// What a describe answered: elements found, numbers missing, or a world
/// that holds another document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Described {
    /// The world holds another document, or none.
    Mismatch,
    /// The elements asked for.
    Elements {
        /// Those the page has.
        found: Vec<DescribedElement>,
        /// The numbers it has no element for.
        missing: Vec<u32>,
    },
}

/// Read a describe script's answer, clipped as the script clips it.
pub fn accept_described(raw: &str) -> Option<Described> {
    let value: serde_json::Value = serde_json::from_str(raw).ok()?;
    if value.get("mismatch").and_then(serde_json::Value::as_bool)? {
        return Some(Described::Mismatch);
    }
    let mut found = Vec::new();
    let mut missing = Vec::new();
    for item in value
        .get("elements")?
        .as_array()?
        .iter()
        .take(crate::caps::MAX_ACT_STEPS)
    {
        let element = u32::try_from(item.get("element")?.as_u64()?).ok()?;
        if item.get("missing").and_then(serde_json::Value::as_bool) == Some(true) {
            missing.push(element);
            continue;
        }
        let text = |key: &str, max: usize| {
            item.get(key)
                .and_then(serde_json::Value::as_str)
                .map(|text| text.chars().take(max).collect::<String>())
        };
        found.push(DescribedElement {
            element,
            role: text("role", 80).unwrap_or_default(),
            name: text("name", 200).unwrap_or_default(),
            labelled: text("labelled", 200).filter(|text| !text.is_empty()),
            hidden: item.get("hidden").and_then(serde_json::Value::as_bool) != Some(false),
            print: text("print", 1_024)?,
        });
    }
    Some(Described::Elements { found, missing })
}

/// The prints an act checks before it runs, by element number.
pub type ElementPrints = BTreeMap<u32, String>;

#[cfg(test)]
mod tests {
    #[test]
    fn spec_browser_039_any_label_that_differs_from_the_name_is_warned() {
        let script =
            super::describe_world_script(crate::identity::DocumentToken::from_number(7), &[1]);
        let labels = script.find("function nessaLabels").unwrap();
        assert!(script[labels..].contains("nessaLabel(node)"));
        assert!(script[labels..].contains("aria-label"));
        assert!(script
            .contains("nessaLabels(node).filter(function(label){return label&&label!==name;})"));
        assert!(
            script.contains(".concat(nessaLabels(node),[nessaNodeId(node)])"),
            "the act check sees a label change too"
        );
    }

    use super::*;

    #[test]
    fn spec_browser_039_a_transparent_ancestor_hides_the_element() {
        let script = describe_world_script(DocumentToken::from_number(7), &[1]);
        let hidden = script.find("function nessaHidden").unwrap();
        assert!(script[hidden..].contains("at=at.parentElement"));
        assert!(script[hidden..].contains("Number(getComputedStyle(at).opacity)===0"));
    }

    #[test]
    fn spec_browser_039_a_print_names_the_node_itself() {
        let script = describe_world_script(DocumentToken::from_number(7), &[1]);
        let id = script.find("function nessaNodeId").unwrap();
        assert!(script[id..].contains("new WeakMap()"));
        assert!(
            script[id..].contains("Object.prototype.hasOwnProperty.call(globalThis,key)"),
            "ids live in the world that holds the document, so they are scoped to it"
        );
    }

    #[test]
    fn spec_browser_039_describe_needs_the_document_and_never_binds_one() {
        let script = describe_world_script(DocumentToken::from_number(5), &[2, 3]);
        assert!(script.contains("if(current!==expected){return {mismatch:true};}"));
        assert!(
            !script.contains("globalThis[key]="),
            "describe never binds a token"
        );
        assert!(script.contains("doc:5"));
        assert!(script.contains("[2,3]"));
        assert!(!script.contains("cookie") && !script.contains("localStorage"));
    }

    #[test]
    fn spec_browser_039_an_answer_is_read_and_clipped() {
        let raw = r#"{"mismatch":false,"elements":[{"element":2,"role":"INPUT","name":"Description","labelled":null,"hidden":false,"print":"INPUT\u0001INPUT\u0001Description\u0001"},{"element":9,"missing":true}]}"#;
        let Some(Described::Elements { found, missing }) = accept_described(raw) else {
            panic!("an answer");
        };
        assert_eq!(missing, [9]);
        assert_eq!(found[0].name, "Description");
        assert!(!found[0].hidden);
        assert_eq!(found[0].labelled, None);
        assert_eq!(
            accept_described(r#"{"mismatch":true}"#),
            Some(Described::Mismatch)
        );
        assert_eq!(accept_described("not json"), None);
    }
}
