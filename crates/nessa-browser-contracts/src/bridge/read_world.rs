//! The isolated-world script that reads a page for an agent.
//!
//! The world is not the page's world. The script reads the top document's
//! text and a short element list. It does not read storage, and it does not
//! read the address: the host already has that from the webview.

use crate::identity::DocumentToken;

/// The isolated world a read runs in.
pub const READ_WORLD: &str = "nessa-read";

const SCRIPT: &str = r#"(function(){
var expected=__NESSA_EXPECTED__;
var minted=__NESSA_MINTED__;
var key="__nessaDocument";
var current=Object.prototype.hasOwnProperty.call(globalThis,key)?globalThis[key]:null;
if(expected!==null&&current!==expected){return {mismatch:true};}
var token=current;
if(token===null){token=minted;globalThis[key]=token;}
function bytesOf(text){
  var n=0;
  for(var i=0;i<text.length;i++){
    var code=text.charCodeAt(i);
    n+=code<128?1:code<2048?2:3;
  }
  return n;
}
function clip(text,maxBytes){
  var kept="",used=0;
  for(var i=0;i<text.length;i++){
    var code=text.charCodeAt(i);
    var size=code<128?1:code<2048?2:3;
    if(used+size>maxBytes){
      return {kept:kept,omitted:bytesOf(text.slice(i))};
    }
    used+=size;
    kept+=text.charAt(i);
  }
  return {kept:text,omitted:0};
}
var raw=(document.body&&document.body.innerText)||"";
var clipped=clip(raw,32768);
var nodes=document.querySelectorAll("a,button,input,textarea,select,h1,h2,h3,[role]");
var elements=[];
var elementsOmitted=0;
for(var n=0;n<nodes.length;n++){
  var node=nodes[n];
  if(node.closest&&node.closest("iframe"))continue;
  if(elements.length>=200){elementsOmitted++;continue;}
  var role=(node.getAttribute("role")||node.tagName||"generic").slice(0,80);
  var name=(node.getAttribute("aria-label")||node.innerText||node.getAttribute("name")||"").slice(0,200);
  elements.push({role:role,name:name});
}
return {mismatch:false,token:token,text:clipped.kept,textOmitted:clipped.omitted,elements:elements,elementsOmitted:elementsOmitted};
})()"#;

/// The script that binds `minted` when the world has no token, or refuses when
/// `expected` is set and the world's token is different.
pub fn read_world_script(expected: Option<DocumentToken>, minted: DocumentToken) -> String {
    let expected = match expected {
        Some(token) => serde_json::to_string(&token.to_string()).expect("a document token is json"),
        None => "null".to_owned(),
    };
    let minted = serde_json::to_string(&minted.to_string()).expect("a document token is json");
    SCRIPT
        .replace("__NESSA_EXPECTED__", &expected)
        .replace("__NESSA_MINTED__", &minted)
}

/// The script text, so a test can see that it does not reach storage or the address.
pub fn read_world_source() -> &'static str {
    SCRIPT
}
