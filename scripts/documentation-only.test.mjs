import assert from "node:assert/strict"
import { execFileSync } from "node:child_process"
import { readFileSync } from "node:fs"
import { posix } from "node:path"
import test from "node:test"

import { READ_BY_RUST, documentationOnly } from "./documentation-only.mjs"

test("a change confined to Markdown skips the compile-heavy jobs", () => {
  assert.equal(documentationOnly(["README.md"]), true)
  assert.equal(documentationOnly(["docs/ARCHITECTURE.md", "AGENTS.md"]), true)
  assert.equal(documentationOnly(["crates/nessa-sdk/docs/claude-acp.md"]), true)
})

test("every Markdown file a Rust source names is code, and no other", () => {
  const cwd = new URL("..", import.meta.url)
  const listed = (pattern) =>
    execFileSync("git", ["ls-files", pattern], { cwd, encoding: "utf8" })
      .split("\n")
      .filter((path) => path.length > 0)
  const sources = listed("*.rs").map((path) => [
    path,
    readFileSync(new URL(`../${path}`, import.meta.url), "utf8"),
  ])
  const quoted = sources.flatMap(([, text]) =>
    [...text.matchAll(/\/[^"\n]*\.md(?=")/g)].map(([file]) => file),
  )
  const embedded = sources.flatMap(([path, text]) =>
    [...text.matchAll(/include_str!\s*\(\s*"([^"]*\.md)"/g)].map(([, file]) =>
      posix.join(posix.dirname(path), file),
    ),
  )
  const named = listed("*.md").filter(
    (path) =>
      embedded.includes(path) ||
      (path.includes("/") && quoted.some((file) => file.endsWith(`/${path}`))),
  )
  assert.deepEqual(named.toSorted(), [...READ_BY_RUST].toSorted())
  for (const path of READ_BY_RUST) assert.equal(documentationOnly([path]), false, path)
})

test("a non-Markdown file under docs/ still runs everything", () => {
  assert.equal(documentationOnly(["docs/generated/client-api.json"]), false)
  assert.equal(
    documentationOnly(["docs/README.md", "docs/generated/client-api.json"]),
    false,
  )
})

test("one source file among the prose runs everything", () => {
  assert.equal(documentationOnly(["README.md", "crates/nessa-sdk/src/lib.rs"]), false)
  assert.equal(
    documentationOnly(["README.md", ".github/workflows/local-auth.yml"]),
    false,
  )
  assert.equal(documentationOnly(["README.md", "Cargo.lock"]), false)
  assert.equal(documentationOnly(["README.md", "scripts/documentation-only.mjs"]), false)
})

test("a path that merely contains .md is not Markdown", () => {
  assert.equal(documentationOnly(["src/md.ts"]), false)
  assert.equal(documentationOnly(["scripts/render.md.mjs"]), false)
  assert.equal(documentationOnly(["crates/nessa-sdk/src/markdown.rs"]), false)
})

test("an empty or blank change list runs everything", () => {
  assert.equal(documentationOnly([]), false)
  assert.equal(documentationOnly([""]), false)
  assert.equal(documentationOnly(["", "  ", "\t"]), false)
})

test("blank lines around real paths are ignored, not counted", () => {
  assert.equal(documentationOnly(["README.md", "", "docs/README.md", ""]), true)
  assert.equal(documentationOnly(["", "src/main.tsx", ""]), false)
})

test("the command prints exactly the word a workflow expects", () => {
  const script = new URL("documentation-only.mjs", import.meta.url)
  const run = (input) =>
    execFileSync("node", [script.pathname], { input, encoding: "utf8" })
  assert.equal(run("README.md\ndocs/README.md\n"), "true")
  assert.equal(run("README.md\nsrc/main.tsx\n"), "false")
  assert.equal(run(""), "false")
})
