import assert from "node:assert/strict"
import { test } from "node:test"

import { addedProse, commentRanges, strip } from "./source-comments.mjs"

const stripped = (text, path) => strip(text, commentRanges(text, path))

test("Rust comments go and strings, chars, raw strings and lifetimes stay", () => {
  const source = [
    "//! module",
    "use std::fmt; // trailing",
    "/// item",
    "fn f<'a>(x: &'a str) -> char {",
    '    let s = "not // a comment";',
    '    let r = r#"also /* not */ "x" "#;',
    "    let c = '\"';",
    "    let d = '\\'';",
    "    /* block /* nested */ */",
    "    // SAFETY: kept",
    "    'x'",
    "}",
    "",
  ].join("\n")
  assert.equal(
    stripped(source, "a.rs"),
    [
      "use std::fmt;",
      "fn f<'a>(x: &'a str) -> char {",
      '    let s = "not // a comment";',
      '    let r = r#"also /* not */ "x" "#;',
      "    let c = '\"';",
      "    let d = '\\'';",
      "    // SAFETY: kept",
      "    'x'",
      "}",
      "",
    ].join("\n"),
  )
})

test("CSS comments go and strings stay", () => {
  assert.equal(
    stripped('/* a */\n.x { content: "/* b */"; } /* c */\n', "a.css"),
    '.x { content: "/* b */"; }\n',
  )
})

test("script comments go through the ESLint rule's own reading", () => {
  assert.equal(
    stripped(
      '// a\nconst u = "https://x" // b\n/** c */\nconst t = `/* d */`\n',
      "src/a.ts",
    ),
    'const u = "https://x"\nconst t = `/* d */`\n',
  )
})

test("a JSX comment goes with its braces and an empty function body keeps its own", () => {
  assert.equal(
    stripped(
      "const a = (\n  <div>\n    {/* a */}\n    <b />\n  </div>\n)\nconst f = () => {/* b */}\n",
      "src/a.tsx",
    ),
    "const a = (\n  <div>\n    <b />\n  </div>\n)\nconst f = () => {}\n",
  )
})

test("only the lines asked for are stripped", () => {
  const source = "// old\nconst a = 1\n// new\n"
  assert.equal(
    strip(source, commentRanges(source, "src/a.ts"), (line) => line === 3),
    "// old\nconst a = 1\n",
  )
})

test("a prose comment on an added line is found, and a doc comment is not", () => {
  const source = "/// kept\nfn a() {}\n// new\nfn b() {}\n// old\n"
  assert.deepEqual(addedProse(source, "src/a.rs", new Set([1, 3])), [3])
})
