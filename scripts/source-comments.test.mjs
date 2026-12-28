import assert from "node:assert/strict"
import { execFileSync, spawnSync } from "node:child_process"
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { test } from "node:test"
import { fileURLToPath } from "node:url"

import {
  addedProse,
  commentRanges,
  isDoc,
  keepsDocumentation,
  moduleDeniesMissingDocs,
  strip,
  stripAddedProse,
} from "./source-comments.mjs"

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

test("a declaration module is read as a script", () => {
  assert.equal(
    stripped("/** a */\nexport declare const a: string\n", "scripts/a.d.mts"),
    "export declare const a: string\n",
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

test("a prose comment on an added line is found, and an SDK doc comment is not", () => {
  const source = "/// kept\nfn a() {}\n// new\nfn b() {}\n// old\n"
  assert.deepEqual(addedProse(source, "crates/nessa-sdk/src/a.rs", new Set([1, 3])), [3])
})

test("a doc comment outside the SDK is prose, including one merged with the account row", () => {
  const source =
    "    /// The row of `agent`'s account `id`, whoever owns it.\n    fn row() {}\n"
  const gateway = "crates/nessa-gateway-machines/src/agents/application/accounts.rs"
  assert.equal(keepsDocumentation(gateway, source), false)
  assert.deepEqual(addedProse(source, gateway, new Set([1])), [1])
  assert.deepEqual(
    addedProse(source, "crates/nessa-types/src/agents/launch.rs", new Set([1])),
    [],
  )
  assert.equal(
    keepsDocumentation(
      "crates/nessa-images/src/lib.rs",
      "#![deny(missing_docs)]\n/// kept\n",
    ),
    true,
  )
})

test("the client's documented surface keeps the explanations its docs gate requires", () => {
  const source =
    "export class C {\n  /** A chat's artifacts. */\n  readonly artifacts = 1\n}\n"
  const client = "packages/nessa-client/src/entrances/connected-client.ts"
  assert.equal(keepsDocumentation(client, source), true)
  assert.deepEqual(addedProse(source, client, new Set([2])), [])
  assert.deepEqual(
    addedProse(
      source,
      "packages/nessa-client/src/presentation/client-follows.ts",
      new Set([2]),
    ),
    [2],
  )
})

test("a shell, Packer, or Cedar comment on an added line is found, and a directive is not", () => {
  const shell = [
    "#!/bin/sh",
    "# shellcheck disable=SC2016",
    "# The server resolve must not enable pty-runtime's ghostty feature. That",
    "set -eu",
    "",
  ].join("\n")
  assert.deepEqual(
    addedProse(
      shell,
      "scripts/terminal/assert-server-omits-ghostty.sh",
      new Set([1, 2, 3]),
    ),
    [3],
  )
  const packer =
    "# Runs as root on the AMI build instance (sandbox.pkr.hcl). The scratch volume\n"
  assert.deepEqual(addedProse(packer, "deploy/aws/example.pkr.hcl", new Set([1])), [1])
  const cedar =
    "// Who may see, rename and choose an agent account. The owner and the role\npermit(\n"
  assert.deepEqual(
    addedProse(
      cedar,
      "crates/nessa-gateway-machines/src/agents/infrastructure/accounts/cedar/policies.cedar",
      new Set([1]),
    ),
    [1],
  )
  const packerBlock = [
    "/* Runs as root",
    "on the AMI build instance */",
    "user_data = <<EOF",
    "/* not a comment */",
    "EOF",
    'description = "/* kept */"',
    "",
  ].join("\n")
  assert.deepEqual(
    addedProse(packerBlock, "deploy/aws/example.pkr.hcl", new Set([1, 2, 4, 6])),
    [1, 2],
  )
  const shellInline = [
    'echo " # inside"',
    "count=${#count}",
    "cat <<EOF",
    "# payload",
    "EOF",
    "set -eu # The server resolve must not enable pty-runtime's ghostty feature.",
    "",
  ].join("\n")
  assert.deepEqual(
    addedProse(
      shellInline,
      "scripts/terminal/assert-server-omits-ghostty.sh",
      new Set([1, 2, 4, 6]),
    ),
    [6],
  )
  const cedarInline =
    'permit(principal, action, resource); // Who may see, rename and choose an agent account.\nprincipal == "// kept"\n'
  assert.deepEqual(
    addedProse(
      cedarInline,
      "crates/nessa-gateway-machines/src/agents/infrastructure/accounts/cedar/policies.cedar",
      new Set([1, 2]),
    ),
    [1],
  )
  const packerHeredoc = [
    "user_data = <<EOF",
    "# payload",
    "// payload",
    "EOF",
    "# Runs as root on the AMI build instance",
    "",
  ].join("\n")
  assert.deepEqual(
    addedProse(packerHeredoc, "deploy/aws/example.pkr.hcl", new Set([2, 3, 5])),
    [5],
  )
  const shellWord = [
    "cat <<'END-SCRIPT'",
    "# payload",
    "END-SCRIPT",
    "echo $((1<<2))",
    "# The server resolve must not enable pty-runtime's ghostty feature.",
    "",
  ].join("\n")
  assert.deepEqual(
    addedProse(
      shellWord,
      "scripts/terminal/assert-server-omits-ghostty.sh",
      new Set([2, 5]),
    ),
    [5],
  )
})

test("only a real missing_docs deny keeps a doc comment, including one on a parent foo.rs", () => {
  assert.equal(moduleDeniesMissingDocs('let s = "#![deny(missing_docs)]";\n'), false)
  assert.equal(moduleDeniesMissingDocs("// #![deny(missing_docs)]\n"), false)
  assert.equal(moduleDeniesMissingDocs("mod child {\n#![deny(missing_docs)]\n}\n"), false)
  assert.equal(moduleDeniesMissingDocs("#![deny(missing_docs, dead_code)]\n"), true)
  assert.equal(
    moduleDeniesMissingDocs("#![deny(clippy::missing_docs_in_private_items)]\n"),
    false,
  )
  const spelled = "// #![deny(missing_docs)]\n/// The row of `agent`'s account `id`.\n"
  const absent = "crates/not-a-real-crate/src/lib.rs"
  assert.equal(keepsDocumentation(absent, spelled), false)
  assert.deepEqual(addedProse(spelled, absent, new Set([1, 2])), [1, 2])
  assert.equal(
    keepsDocumentation(
      "crates/nessa-attachments/src/application/artifacts/child.rs",
      "/// child\n",
    ),
    true,
  )
  assert.equal(
    keepsDocumentation(
      "crates/nessa-gateway-cloud/src/external_events/application/extra.rs",
      "/// child\n",
    ),
    true,
  )
  assert.equal(
    keepsDocumentation(
      "crates/not-a-real-crate/src/child/mod.rs",
      "/// child\n",
      (file) => (file.endsWith("/lib.rs") ? "#![deny(missing_docs)]\n" : ""),
    ),
    true,
  )
  const child = "crates/not-a-real-crate/src/child.rs"
  const declared = () => "#[deny(missing_docs)]\n// note\npub(crate) mod child;\n"
  assert.equal(
    keepsDocumentation(child, "/// child\n", (file) =>
      file.endsWith("/lib.rs") ? declared() : "",
    ),
    true,
  )
  assert.equal(
    keepsDocumentation(child, "/// child\n", (file) =>
      file.endsWith("/lib.rs")
        ? "#[deny(missing_docs)]\nfn other() {}\nmod child;\n"
        : "",
    ),
    false,
  )
  const owned =
    "#[deny(missing_docs)]\n/// The row of an account.\nfn row() {}\n/// other\nfn other() {}\n"
  assert.deepEqual(
    addedProse(owned, "crates/not-a-real-crate/src/lib.rs", new Set([2, 4])),
    [4],
  )
  assert.equal(
    moduleDeniesMissingDocs('#![deny(dead_code, reason = "hello, missing_docs")]\n'),
    false,
  )
})

test("a bash here-string does not swallow comments that follow it", () => {
  const script = [
    'IFS=/ read -ra segments <<< "$name"',
    "# This prose comment follows a here-string.",
    'echo "${segments[0]}"',
    "",
  ].join("\n")
  assert.deepEqual(
    addedProse(script, "scripts/terminal/example.sh", new Set([1, 2, 3])),
    [2],
  )
})

test("outer deny(missing_docs) keeps doc comments inside struct and inline mod bodies, and fix --base agrees", () => {
  const source = [
    "#[deny(missing_docs)]",
    "/// Documented struct.",
    "pub struct Account {",
    "    /// Documented field.",
    "    pub id: u64,",
    "    // prose inside struct",
    "}",
    "#[deny(missing_docs)]",
    "pub mod inline {",
    "    /*! Inner block doc. */",
    "    /// Documented function.",
    "    pub fn run() {}",
    "    // prose inside inline mod",
    "}",
    "/// Unguarded doc.",
    "pub struct Other {",
    "    /// Unguarded field.",
    "    pub x: u64,",
    "}",
    "",
  ].join("\n")
  const file = "crates/not-a-real-crate/src/lib.rs"
  const all = new Set(Array.from({ length: 19 }, (_, idx) => idx + 1))
  assert.deepEqual(addedProse(source, file, all), [6, 13, 15, 17])
  assert.equal(
    stripAddedProse(source, file, all),
    [
      "#[deny(missing_docs)]",
      "/// Documented struct.",
      "pub struct Account {",
      "    /// Documented field.",
      "    pub id: u64,",
      "}",
      "#[deny(missing_docs)]",
      "pub mod inline {",
      "    /*! Inner block doc. */",
      "    /// Documented function.",
      "    pub fn run() {}",
      "}",
      "pub struct Other {",
      "    pub x: u64,",
      "}",
      "",
    ].join("\n"),
  )
})

test("isDoc recognizes /*! and rejects non-doc ////, /***, and /**/", () => {
  const check = (snippet) => isDoc(snippet, [0, snippet.length])
  assert.equal(check("/// doc"), true)
  assert.equal(check("//! inner"), true)
  assert.equal(check("/** block */"), true)
  assert.equal(check("/*! inner block */"), true)
  assert.equal(check("//// divider"), false)
  assert.equal(check("/*** divider ***/"), false)
  assert.equal(check("/**/"), false)
  assert.equal(check("// plain"), false)
  const sdk = [
    "/*! Kept inner block doc. */",
    "//// Not a doc comment.",
    "/*** Not a doc block. */",
    "/**/",
    "",
  ].join("\n")
  assert.deepEqual(
    addedProse(sdk, "crates/nessa-sdk/src/lib.rs", new Set([1, 2, 3, 4])),
    [2, 3, 4],
  )
})

test("a comment that was already there is not called added when lines come in around it, and a new one still is", () => {
  const repo = mkdtempSync(join(tmpdir(), "source-comments-"))
  const git = (...args) => execFileSync("git", args, { cwd: repo, encoding: "utf8" })
  const path = "crates/bounds/src/generated.rs"
  const doc = "/// Published bound from the schema."
  const bound = (name) => `const ${name}: u8 = 0;`
  const write = (lines) => writeFileSync(join(repo, path), `${lines.join("\n")}\n`)
  const check = () =>
    spawnSync(
      process.execPath,
      [
        fileURLToPath(new URL("./source-comments.mjs", import.meta.url)),
        "check",
        "--base",
        "HEAD",
      ],
      { cwd: repo, encoding: "utf8" },
    )
  try {
    mkdirSync(join(repo, "crates/bounds/src"), { recursive: true })
    git("init", "-q")
    write(["C0", "C1", "C2", "C3"].flatMap((name) => [doc, bound(name)]))
    git("add", "-A")
    git("-c", "user.name=t", "-c", "user.email=t@example.com", "commit", "-qm", "base")
    const after = [
      ...[doc, bound("C0"), doc, "}", "}", "}", bound("R0"), bound("N0")],
      ...[bound("N3"), doc, bound("R1"), doc, bound("C3")],
    ]
    write(after)
    const kept = check()
    assert.equal(kept.status, 0, kept.stderr)
    write([...after, "/// A comment nobody had written before.", bound("N4")])
    const added = check()
    assert.equal(added.status, 1)
    assert.match(added.stderr, new RegExp(`${path}:14$`, "m"))
  } finally {
    rmSync(repo, { recursive: true, force: true })
  }
})

test("a comment that moves to another file of its crate is not a new one, and a copy or a move to another crate is", () => {
  const repo = mkdtempSync(join(tmpdir(), "source-comments-"))
  const git = (...args) => execFileSync("git", args, { cwd: repo, encoding: "utf8" })
  const write = (path, lines) => writeFileSync(join(repo, path), `${lines.join("\n")}\n`)
  const check = () => {
    git("add", "-A")
    return spawnSync(
      process.execPath,
      [
        fileURLToPath(new URL("./source-comments.mjs", import.meta.url)),
        "check",
        "--base",
        "HEAD",
      ],
      { cwd: repo, encoding: "utf8" },
    )
  }
  const kept = Array.from({ length: 20 }, (_, index) => `const K${index}: u8 = 0;`)
  const moved = ["    /// Why this one waits.", "    fn waits() {}"]
  try {
    for (const crate of ["one", "two"])
      mkdirSync(join(repo, `crates/${crate}/src/part`), { recursive: true })
    git("init", "-q")
    write("crates/one/src/lib.rs", [...kept, "impl A {", ...moved, "}"])
    write("crates/two/src/lib.rs", kept)
    git("add", "-A")
    git("-c", "user.name=t", "-c", "user.email=t@example.com", "commit", "-qm", "base")
    write("crates/one/src/lib.rs", kept)
    write("crates/one/src/part/waiting.rs", [
      "impl A {",
      moved[0],
      "    pub(super) fn waits() {}",
      "}",
    ])
    const inTheCrate = check()
    assert.equal(inTheCrate.status, 0, inTheCrate.stderr)
    write("crates/one/src/part/copied.rs", ["impl B {", ...moved, "}"])
    const copied = check()
    assert.equal(copied.status, 1)
    assert.match(copied.stderr, /^crates\/one\/src\/part\/copied\.rs:2$/mu)
    rmSync(join(repo, "crates/one/src/part/copied.rs"))
    write("crates/one/src/part/waiting.rs", [
      "impl A {",
      moved[0],
      "    fn other() {}",
      "}",
    ])
    const onOtherCode = check()
    assert.equal(onOtherCode.status, 1)
    assert.match(onOtherCode.stderr, /^crates\/one\/src\/part\/waiting\.rs:2$/mu)
    write("crates/one/src/part/waiting.rs", [
      "impl A {",
      moved[0],
      "    /// And a line more.",
      moved[1],
      "}",
    ])
    const longer = check()
    assert.equal(longer.status, 1)
    assert.match(longer.stderr, /^crates\/one\/src\/part\/waiting\.rs:3$/mu)
    rmSync(join(repo, "crates/one/src/part/waiting.rs"))
    const field = "    /// Who is asked first."
    write("crates/one/src/lib.rs", [
      "struct A {",
      field,
      "    asked: part::state::Asked,",
      "}",
    ])
    git("add", "-A")
    git("-c", "user.name=t", "-c", "user.email=t@example.com", "commit", "-qm", "field")
    write("crates/one/src/lib.rs", kept)
    const state = "crates/one/src/part/state.rs"
    write(state, ["struct B {", field, "    asked: Asked,", "}"])
    const movedField = check()
    assert.equal(movedField.status, 0, movedField.stderr)
    write(state, ["struct B {", field, "    answered: Asked,", "}"])
    const otherField = check()
    assert.equal(otherField.status, 1)
    assert.match(otherField.stderr, /^crates\/one\/src\/part\/state\.rs:2$/mu)
    rmSync(join(repo, state))
    write("crates/two/src/part/waiting.rs", ["impl A {", ...moved, "}"])
    const elsewhere = check()
    assert.equal(elsewhere.status, 1)
    assert.match(elsewhere.stderr, /^crates\/two\/src\/part\/waiting\.rs:2$/mu)
  } finally {
    rmSync(repo, { recursive: true, force: true })
  }
})
