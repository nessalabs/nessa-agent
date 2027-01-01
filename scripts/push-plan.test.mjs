import assert from "node:assert/strict"
import { execFileSync, spawnSync } from "node:child_process"
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import test from "node:test"
import { fileURLToPath } from "node:url"

import { gatesCheckFailures, pushedFileProblems } from "./check-pushed-files.mjs"
import { memberDirectory, packageName, rustCommands } from "./check-rust-changed.mjs"
import { scriptTests } from "./check-scripts-changed.mjs"
import { OUTPUT_PATH, renderGates, SOURCE_PATH } from "./generate-gates.mjs"
import { ROWS, pushPlan } from "./push-plan.mjs"

const commands = (...paths) => pushPlan(paths).commands

test("no path ever selects a suite or the full local check", () => {
  const suites = new Set(["check", "frontend:check", "test", "build", "server:test"])
  for (const path of [
    "Cargo.toml",
    "Cargo.lock",
    "pnpm-lock.yaml",
    ".github/workflows/local-auth.yml",
    "docs/state/tla/Gateway.tla",
    "crates/nessa-gateway/src/lib.rs",
    "src/desktop/app.tsx",
    "unknown/file.bin",
  ]) {
    for (const command of commands(path))
      assert.ok(!suites.has(command), `${path}: ${command}`)
  }
})

test("every selected command is a package script", () => {
  const { scripts } = JSON.parse(readFileSync("package.json", "utf8"))
  for (const { command } of ROWS) assert.ok(scripts[command], command)
})

test("Markdown runs only the committed-file check", () => {
  const result = pushPlan(["README.md", "docs/guides/x.md"])
  assert.equal(result.tier, "docs")
  assert.deepEqual(result.commands, ["push:files"])
  assert.deepEqual(pushPlan([]).commands, [])
})

test("a path no row owns runs only the committed-file check", () => {
  assert.deepEqual(commands("docs/state/tla/Gateway.tla"), ["push:files"])
  assert.deepEqual(commands(".github/workflows/local-auth.yml"), ["push:files"])
})

test("a desktop change runs changed-file checks, the architecture contract and TypeScript", () => {
  assert.deepEqual(commands("src/desktop/app.tsx"), [
    "push:files",
    "frontend:changed",
    "architecture:check",
    "typecheck",
  ])
})

test("a crate change lints only that crate and checks the architecture", () => {
  assert.deepEqual(commands("crates/nessa-issues/src/lib.rs"), [
    "push:files",
    "architecture:check",
    "rust:changed",
  ])
})

test("protocol sources run the drift check and TypeScript", () => {
  assert.deepEqual(commands("protocol/manifest.json"), [
    "push:files",
    "protocol:check",
    "typecheck",
  ])
  assert.ok(commands("crates/nessa-protocol/src/lib.rs").includes("protocol:check"))
})

test("a changed script runs its own tests, and formatting and lint configs run in full", () => {
  assert.deepEqual(commands("scripts/pre-push.mjs"), [
    "push:files",
    "frontend:changed",
    "scripts:changed",
  ])
  assert.ok(commands("prettier.config.js").includes("format:check"))
  assert.ok(commands("scripts/eslint/rules/no-prose-comments.mjs").includes("lint"))
  assert.ok(commands("packages/nessa-client/src/index.ts").includes("client:typecheck"))
})

test("an evaluation story and the client it uses are checked with the evaluation types", () => {
  for (const path of [
    "verification/eval/desktop/small-window.ts",
    "verification/eval/desktop/coherence-helpers/screens/small-window.mjs",
    "packages/nessa-client/src/index.ts",
  ])
    assert.ok(commands(path).includes("eval:typecheck"), path)
  assert.ok(!commands("src/desktop/app.tsx").includes("eval:typecheck"))
})

test("the committed-file check names ignored files and conflict markers only", () => {
  assert.deepEqual(
    pushedFileProblems({
      ignored: ["docs/state/tla/x/states/1.st", ""],
      diffCheck:
        "src/a.ts:3: leftover conflict marker\nsrc/b.ts:9: trailing whitespace.\n",
    }),
    [
      "docs/state/tla/x/states/1.st: .gitignore says this is never committed",
      "src/a.ts:3: leftover conflict marker",
    ],
  )
  assert.deepEqual(pushedFileProblems({ ignored: [""], diffCheck: "" }), [])
})

test("rust checks name the changed members by package, and the host only where it builds", () => {
  assert.equal(memberDirectory("crates/nessa-gateway/src/lib.rs"), "crates/nessa-gateway")
  assert.equal(memberDirectory("src-tauri/src/main.rs"), "src-tauri")
  assert.equal(memberDirectory("Cargo.toml"), null)
  assert.equal(
    packageName('[package]\nname = "nessa-app"\n[dependencies]\nname = "x"\n'),
    "nessa-app",
  )
  const read = (file) =>
    ({
      "crates/a/Cargo.toml": '[package]\nname = "nessa-a"\n',
      "src-tauri/Cargo.toml": '[package]\nname = "nessa-app"\n',
    })[file] ?? null
  const paths = ["crates/a/src/lib.rs", "crates/a/tests/x.rs", "crates/gone/src/lib.rs"]
  assert.deepEqual(rustCommands(paths, { read, hostLints: false }), [
    ["fmt", "-p", "nessa-a", "--", "--check"],
    ["clippy", "-p", "nessa-a", "--all-targets", "--", "-D", "warnings"],
  ])
  assert.deepEqual(rustCommands(["src-tauri/src/main.rs"], { read, hostLints: false }), [
    ["fmt", "-p", "nessa-app", "--", "--check"],
  ])
  assert.deepEqual(rustCommands(["src-tauri/src/main.rs"], { read, hostLints: true }), [
    ["fmt", "-p", "nessa-app", "--", "--check"],
    [
      "clippy",
      "-p",
      "nessa-app",
      "--no-default-features",
      "--all-targets",
      "--",
      "-D",
      "warnings",
    ],
  ])
  assert.deepEqual(rustCommands(["Cargo.lock"], { read, hostLints: true }), [])
})

test("script tests are the changed tests and the test beside each changed script", () => {
  const present = new Set([
    "scripts/pre-push.test.mjs",
    "scripts/agents/x.test.mjs",
    "verification/desktop/scripts/lib/y.test.mjs",
  ])
  assert.deepEqual(
    scriptTests(
      [
        "scripts/pre-push.mjs",
        "scripts/agents/x.test.mjs",
        "scripts/no-test.mjs",
        "scripts/deleted.test.mjs",
        "verification/desktop/scripts/lib/y.mjs",
        "src/a.test.mjs",
      ],
      (file) => present.has(file),
    ),
    [
      "scripts/agents/x.test.mjs",
      "scripts/pre-push.test.mjs",
      "verification/desktop/scripts/lib/y.test.mjs",
    ],
  )
})

test("a push whose changed paths cannot be discovered is refused, not read as empty", (t) => {
  const root = mkdtempSync(join(tmpdir(), "nessa-push-plan-"))
  t.after(() => rmSync(root, { recursive: true, force: true }))
  const env = { ...process.env }
  for (const name of execFileSync("git", ["rev-parse", "--local-env-vars"], {
    encoding: "utf8",
  })
    .split("\n")
    .filter(Boolean))
    delete env[name]
  const git = (...args) => execFileSync("git", args, { cwd: root, env, stdio: "pipe" })
  git("init", "--initial-branch=topic")
  git(
    "-c",
    "user.name=t",
    "-c",
    "user.email=t@localhost",
    "commit",
    "--allow-empty",
    "-m",
    "x",
  )
  const script = fileURLToPath(new URL("./push-plan.mjs", import.meta.url))
  const result = spawnSync(process.execPath, [script], {
    cwd: root,
    env,
    encoding: "utf8",
  })
  assert.equal(result.status, 1)
  assert.match(result.stderr, /no merge base/)
  assert.equal(result.stdout, "")
})

test("a docs-only change to CODING_STANDARDS.md checks generated gates freshness", (t) => {
  const root = mkdtempSync(join(tmpdir(), "nessa-gates-push-"))
  t.after(() => rmSync(root, { recursive: true, force: true }))

  const standards = "# Coding standards\n\n## Gates\n\n1. **One.**\n\n## Next\n"
  writeFileSync(join(root, SOURCE_PATH), standards, "utf8")
  mkdirSync(join(root, "docs"), { recursive: true })
  writeFileSync(join(root, OUTPUT_PATH), "stale\n", "utf8")

  assert.deepEqual(commands(SOURCE_PATH), ["push:files"])
  assert.deepEqual(gatesCheckFailures(["README.md"], root), [])

  const staleFailures = gatesCheckFailures([SOURCE_PATH], root)
  assert.equal(staleFailures.length, 1)
  assert.match(staleFailures[0], /docs\/gates\.generated\.md is out of date/)
  assert.deepEqual(
    pushedFileProblems({ ignored: [""], diffCheck: "", gatesFailures: staleFailures }),
    staleFailures,
  )

  writeFileSync(join(root, OUTPUT_PATH), renderGates(standards), "utf8")
  assert.deepEqual(gatesCheckFailures([SOURCE_PATH], root), [])
  assert.deepEqual(gatesCheckFailures([OUTPUT_PATH], root), [])
})
