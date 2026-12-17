import assert from "node:assert/strict"
import { cpSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { dirname, join } from "node:path"
import test from "node:test"
import { fileURLToPath } from "node:url"

import { check, descriptors, forbiddenRuns, tokens } from "./check-agent-sources.mjs"

const ROOT = fileURLToPath(new URL("..", import.meta.url))
const VENDORS = "crates/nessa-types/src/agents/vendors"

function planted(files) {
  const root = mkdtempSync(join(tmpdir(), "agent-sources-"))
  cpSync(join(ROOT, VENDORS), join(root, VENDORS), { recursive: true })
  for (const [path, text] of Object.entries(files)) {
    mkdirSync(dirname(join(root, path)), { recursive: true })
    writeFileSync(join(root, path), text)
  }
  return root
}

function agentName() {
  return descriptors(ROOT)[0].name
}

function credentialVariable() {
  for (const descriptor of descriptors(ROOT)) {
    const variable = descriptor.values.find((value) =>
      /^[A-Z][A-Z0-9]*(_[A-Z0-9]+)+$/.test(value),
    )
    if (variable) return variable
  }
  throw new Error("no descriptor names a variable")
}

test("spec_agent_001_shared_code_clean", () => {
  assert.deepEqual(check(ROOT), [])
})

test("spec_agent_001_planted_literal_fails", () => {
  const root = planted({
    "crates/shared/src/lib.rs": `pub fn pick() -> &'static str {\n    "${agentName()}"\n}\n`,
  })
  try {
    const found = check(root, ["crates"])
    assert.equal(found.length, 1)
    assert.equal(found[0].line, 2)
  } finally {
    rmSync(root, { recursive: true, force: true })
  }
})

test("spec_agent_001_planted_variable_fails", () => {
  const variable = credentialVariable()
  const root = planted({
    "src/shared/read.ts": `export const key = process.env.${variable}\n`,
  })
  try {
    assert.ok(check(root, ["src"]).some((finding) => finding.value === variable))
  } finally {
    rmSync(root, { recursive: true, force: true })
  }
})

test("an identifier that names an agent fails as well as a string", () => {
  const name = agentName()
  const type = name[0].toUpperCase() + name.slice(1) + "Settings"
  const root = planted({ "crates/shared/src/lib.rs": `pub struct ${type};\n` })
  try {
    assert.equal(check(root, ["crates"]).length, 1)
  } finally {
    rmSync(root, { recursive: true, force: true })
  }
})

test("vendor folders, test modules and comments are not shared code", () => {
  const name = agentName()
  const root = planted({
    "crates/shared/src/vendors/one.rs": `pub const NAME: &str = "${name}";\n`,
    "crates/shared/src/lib.rs": `// ${name}\npub fn f() {}\n#[cfg(test)]\nmod tests {\n    const N: &str = "${name}";\n}\n`,
    "crates/shared/tests/case.rs": `const N: &str = "${name}";\n`,
  })
  try {
    assert.deepEqual(check(root, ["crates"]), [])
  } finally {
    rmSync(root, { recursive: true, force: true })
  }
})

test("Lightbox state files draw sample agents and are not shared code", () => {
  const name = agentName()
  const root = planted({
    "src/shared/card.states.tsx": `export const One = card("${name}")\n`,
  })
  try {
    assert.deepEqual(check(root, ["src"]), [])
  } finally {
    rmSync(root, { recursive: true, force: true })
  }
})

test("a value is matched as a whole run of tokens", () => {
  assert.deepEqual(tokens("ANTHROPIC_API_KEY"), ["anthropic", "api", "key"])
  const runs = forbiddenRuns([{ name: "one", values: ["one", "ONE_API_KEY"] }])
  assert.ok(runs.some((run) => run.run.join(" ") === "one api key"))
  assert.ok(!runs.some((run) => run.run.join(" ") === "api"))
})

test("a model provider's own variables are not agent identity", () => {
  const runs = forbiddenRuns([
    { name: "one", values: ["one", "AWS_PROFILE", "ONE_TOKEN"] },
  ])
  assert.ok(!runs.some((run) => run.run[0] === "aws"))
  assert.ok(runs.some((run) => run.run.join(" ") === "one token"))
})

test("a model provider's name is shared however it is spelled", () => {
  const runs = forbiddenRuns([{ name: "one", values: ["one", "openai", "OpenAI"] }])
  assert.ok(!runs.some((run) => run.run.join("") === "openai"))
})

test("every allowance names a stored spelling still in its file", async () => {
  const { readFileSync } = await import("node:fs")
  const { allowed } = await import("./check-agent-sources.mjs")
  for (const allowance of allowed(ROOT)) {
    assert.match(allowance.reason, /^Stored spelling/)
    assert.ok(
      readFileSync(join(ROOT, allowance.path), "utf8").includes(allowance.line),
      allowance.path,
    )
  }
})
