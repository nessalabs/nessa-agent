import assert from "node:assert/strict"
import test from "node:test"
import { crateIncludeFailures, crateIncludes, filesThatUse } from "./crate-includes.mjs"

const crates = ["crates/chat", "crates/chats", "crates/stores", "crates/other", "host"]
const from = "crates/chats/src/lib.rs"
const to = "crates/stores/src/shared.rs"
const path = '"../../stores/src/shared.rs"'
const line = `#[path = ${path}]\npub mod stores;\n`
const gated = `#[cfg(test)]\n${line}`
const one = { includes: [{ from, to }] }
const failuresOf = (sources, table, base) =>
  crateIncludeFailures(sources, table, crates, base)
const only = (failures, pattern) => {
  assert.equal(failures.length, 1, failures.join("\n"))
  assert.match(failures[0], pattern)
}

test("[BORDER-009] a file of another crate is found however it is taken in", () => {
  for (const [text, at = from, found = to] of [
    [line],
    [`#[path = r${path}]\nmod stores;\n`],
    [`#[path = r#${path}#]\nmod stores;\n`],
    [`#[cfg_attr(\n    test,\n    path = ${path}\n)]\nmod stores;\n`],
    [`mod inner {\n  #[path = "../../../stores/src/shared.rs"]\n  mod stores;\n}\n`],
    [
      `mod inner {\n  #[path = "../../../../stores/src/shared.rs"]\n  mod stores;\n}\n`,
      "crates/chats/src/work.rs",
    ],
    [
      `mod inner {\n  #[path = "../../../stores/src/shared.rs"]\n  mod stores;\n}\n`,
      "crates/chats/tests/a.rs",
    ],
    [
      `mod inner {\n  #[path = "../../../../stores/src/shared.rs"]\n  mod stores;\n}\n`,
      "crates/chats/src/bin/a.rs",
    ],
    [
      `mod work {\n  #[path = "../work/../../../stores/src/shared.rs"]\n  mod stores;\n}\n`,
    ],
    [`include!(concat!("../../", "stores/src/shared.rs"));\n`],
    [`include!(concat!(env!("CARGO_MANIFEST_DIR"), "/..", "/stores/src/shared.rs"));\n`],
    [`#[path = "../../chat/src/x.rs"]\nmod x;\n`, from, "crates/chat/src/x.rs"],
    [`include!(${path});\n`],
    [`include!(concat!(env!("CARGO_MANIFEST_DIR"), "/../stores/src/shared.rs"));\n`],
    [
      `#[path = "../../host/src/lib.rs"]\nmod host;\n`,
      "crates/chats/build.rs",
      "host/src/lib.rs",
    ],
    [`#[path = "../../crates/stores/src/shared.rs"]\nmod stores;\n`, "host/src/lib.rs"],
  ])
    assert.deepEqual(
      crateIncludes(
        [
          [at, text],
          [found, ""],
        ],
        crates,
      ).map((include) => include.to),
      [found],
      text,
    )
  for (const text of [
    '#[path = "../tests/support.rs"]\nmod support;\n',
    'mod tests {\n  #[path = "../../tests/support.rs"]\n  mod support;\n}\n',
    '#[path = "../../../verification/golden.rs"]\nmod golden;\n',
    'include!("tables.rs");\n',
    'include!(concat!(env!("OUT_DIR"), "/../stores/src/shared.rs"));\n',
    `#[path = "local.rs"]\nmod local;\nmod stores {\n  mod src;\n}\n`,
    `// include!(${path});\n`,
    `/*\n${line}*/\n`,
    `const TEXT: &str = r#"\n${line}"#;\n`,
  ])
    assert.deepEqual(crateIncludes([[from, text]], crates), [], text)
})

test("[BORDER-009] it is refused unless it is listed, once, and only for tests", () => {
  only(failuresOf([[from, gated]], { includes: [] }), /a file of another crate/)
  for (const text of [
    gated,
    gated.replaceAll("\n", "\r\n"),
    `mod before;\n#[cfg(test)]\n// words\n${line}`,
    `mod inner {\n  #[cfg(test)]\n  #[path = "../../../stores/src/shared.rs"]\n  mod stores;\n}\n`,
  ])
    assert.deepEqual(
      failuresOf(
        [
          [from, text],
          [to, ""],
        ],
        one,
      ),
      [],
      text,
    )
  for (const text of [
    line,
    `#[cfg(any(test, feature = "x"))]\n${line}`,
    `#[cfg(not(test))]\n${line}`,
    `#[cfg_attr(unix, path = ${path})]\nmod stores;\n`,
    `#[cfg(test)]\nmod inner;\n${line}`,
    `pub struct S {\n  #[cfg(test)]\n  a: u8,\n}\n${line}`,
    `mod tests {\n  #![cfg(test)]\n}\n${line}`,
    `${line}#[cfg(test)]\nmod tests {}\n`,
    `include!(${path});\n`,
    `#[cfg(test)]\ninclude!(${path});\n`,
  ])
    only(failuresOf([[from, text]], one), /no #\[cfg\(test\)\] on the line above/)
  only(failuresOf([[from, gated + gated]], one), /2 times, not once/)
  only(failuresOf([[from, ""]], one), /0 times, not once; take it off/)
  for (const [at, count] of [
    ["crates/chats/tests/a.rs", 0],
    ["crates/chats/benches/a.rs", 0],
    ["crates/chats/examples/a.rs", 1],
  ])
    assert.equal(
      failuresOf([[at, line]], { includes: [{ from: at, to }] }).length,
      count,
      at,
    )
})

test("[BORDER-010] the files that lean on it are counted, and the count only falls", () => {
  const modules = ["infrastructure", "stores"]
  const using = [
    "use crate::infrastructure::Store;",
    "use crate::{domain::{Id, stores}, stores::Store};",
    "use crate::{\n  // note\n  stores::Store};",
    "use crate::*;",
  ]
  const others = [
    "use crate::domain::{infrastructure};",
    "use crate::work::infrastructure::Box;",
    "// crate::stores::Store",
    'const NAME: &str = "crate::stores";',
  ]
  const sources = [
    [from, gated],
    ...[...using, ...others].map((text, at) => [`crates/chats/tests/${at}.rs`, text]),
    ["crates/other/tests/e.rs", using[0]],
  ]
  const table = (files, named = modules) => ({
    includes: [{ from, to, modules: named, files }],
  })
  assert.equal(filesThatUse(sources, table(4).includes[0], crates), 4)
  assert.deepEqual(failuresOf(sources, table(4)), [])
  assert.deepEqual(failuresOf(sources, table(4), table(5)), [])
  only(failuresOf(sources, table(5), table(5)), /4 files .* not 5/)
  only(failuresOf(sources, table(4), table(3)), /the base has 3/)
  only(failuresOf(sources, table(2, ["infrastructure"]), table(3)), /the base has 3/)
  for (const [entry, base] of [[{}, table(4)], [{ files: 9 }], [{ modules }]])
    only(failuresOf(sources, { includes: [{ from, to, ...entry }] }, base), /needs both/)
  assert.deepEqual(failuresOf(sources, table(4), table(4)), [])
  only(failuresOf([[from, gated]], table(0)), /nothing uses .* remove it/)
})
