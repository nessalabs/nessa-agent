import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { join } from "node:path"
import test from "node:test"
import { fileURLToPath } from "node:url"

import { resolveCommand } from "./diff-plan-support.mjs"
import {
  PRETTIER_TARGETS,
  buildFixPlan,
  buildFixSteps,
  classifyChangedFiles,
  isPrettierFile,
  parseArgs,
  resolveDiscoveredFiles,
} from "./just-fix.mjs"

const ROOT = fileURLToPath(new URL("..", import.meta.url))

test("parseArgs parses defaults, flags, and rejects unknown input", () => {
  assert.deepEqual(parseArgs([]), {
    check: false,
    plan: false,
    skipArch: false,
    all: false,
    json: false,
    help: false,
    base: null,
    files: null,
  })
  assert.deepEqual(parseArgs(["--check", "--skip-arch", "--base", "main"]), {
    check: true,
    plan: false,
    skipArch: true,
    all: false,
    json: false,
    help: false,
    base: "main",
    files: null,
  })
  assert.deepEqual(parseArgs(["--plan", "--json", "--files", "a.rs", "b.ts"]), {
    check: false,
    plan: true,
    skipArch: false,
    all: false,
    json: true,
    help: false,
    base: null,
    files: ["a.rs", "b.ts"],
  })
  assert.equal(parseArgs(["--help"]).help, true)
  assert.equal(parseArgs(["-h"]).help, true)
  assert.equal(parseArgs(["--all"]).all, true)
  assert.throws(() => parseArgs(["--bogus"]), /unknown argument/)
  assert.throws(() => parseArgs(["--base"]), /--base requires/)
})

test("isPrettierFile matches only files inside owned Prettier roots", () => {
  for (const file of [
    "src/app.ts",
    "src/app.tsx",
    "src/styles/main.css",
    "scripts/just-fix.mjs",
    "scripts/helper.js",
    "scripts/helper.cjs",
    "packages/nessa-client/package.json",
    "verification/eval/src/run.ts",
    "eslint.config.js",
    "prettier.config.js",
  ]) {
    assert.equal(isPrettierFile(file), true, `expected prettier match for ${file}`)
  }
  for (const file of [
    "crates/foo/bar.json",
    "docs/foo.json",
    "protocol/foo.json",
    "package.json",
    "src-tauri/tauri.conf.json",
    "crates/nessa-server/src/lib.rs",
    "CODING_STANDARDS.md",
    "Cargo.toml",
    "justfile",
  ]) {
    assert.equal(isPrettierFile(file), false, `unexpected prettier match for ${file}`)
  }
})

test("package.json format:check targets agree with PRETTIER_TARGETS", () => {
  const pkg = JSON.parse(readFileSync(join(ROOT, "package.json"), "utf8"))
  assert.equal(Object.hasOwn(pkg, "scripts"), true)
  assert.equal(Object.hasOwn(pkg.scripts, "format:check"), true)
  const tokens = pkg.scripts["format:check"].trim().split(/\s+/)
  assert.deepEqual(tokens.slice(0, 2), ["prettier", "--check"])
  assert.deepEqual(tokens.slice(2), PRETTIER_TARGETS)
})

test("resolveDiscoveredFiles skips git discovery when --all is set", () => {
  let called = false
  const discovered = resolveDiscoveredFiles(parseArgs(["--all"]), ROOT, () => {
    called = true
    throw new Error("no merge base with main or a build branch; pass --base <ref>")
  })
  assert.equal(called, false)
  assert.deepEqual(discovered, { base: "--all", files: [] })
})

test("classifyChangedFiles maps Rust crates and excludes missing prettier files", () => {
  const workspace = {
    members: [
      { name: "nessa-egress-core", dir: "crates/nessa-egress-core" },
      { name: "nessa-app", dir: "src-tauri" },
    ],
  }
  const existing = new Set(["scripts/just-fix.mjs", "src/index.css"])
  const classified = classifyChangedFiles(
    [
      "crates/nessa-egress-core/src/lib.rs",
      "crates/nessa-egress-core/src/other.rs",
      "src-tauri/src/lib.rs",
      "scripts/just-fix.mjs",
      "src/index.css",
      "src/deleted.ts",
      "CODING_STANDARDS.md",
    ],
    workspace,
    { fileExists: (file) => existing.has(file) },
  )

  assert.deepEqual(classified, {
    rustCrates: ["nessa-app", "nessa-egress-core"],
    prettierFiles: ["scripts/just-fix.mjs", "src/index.css"],
  })
})

test("buildFixSteps generates write steps for changed Rust and prettier files", () => {
  const plan = buildFixPlan(
    [
      "crates/nessa-egress-core/src/lib.rs",
      "scripts/just-fix.mjs",
      "CODING_STANDARDS.md",
    ],
    ROOT,
    { fileExists: () => true },
  )
  const steps = buildFixSteps(plan)

  assert.deepEqual(
    steps.map((step) => step.name),
    ["rust-fmt (1 crate)", "prettier (1 file)", "source-comments", "architecture"],
  )
  assert.deepEqual(steps[0], {
    name: "rust-fmt (1 crate)",
    cmd: "cargo",
    args: ["fmt", "-p", "nessa-egress-core"],
  })
  assert.deepEqual(steps[1], {
    name: "prettier (1 file)",
    cmd: "pnpm",
    args: ["exec", "prettier", "--write", "scripts/just-fix.mjs"],
  })
  assert.deepEqual(steps[2].args, ["scripts/source-comments.mjs", "check"])
  assert.deepEqual(steps[3].args, ["scripts/check-architecture.mjs"])
})

test("buildFixSteps honors --check and --skip-arch flags", () => {
  const plan = buildFixPlan(
    ["crates/nessa-egress-core/src/lib.rs", "scripts/just-fix.mjs"],
    ROOT,
    { check: true, skipArch: true, fileExists: () => true },
  )
  const steps = buildFixSteps(plan)

  assert.deepEqual(
    steps.map((step) => step.name),
    ["rust-fmt (1 crate)", "prettier (1 file)", "source-comments"],
  )
  assert.deepEqual(steps[0].args, ["fmt", "-p", "nessa-egress-core", "--", "--check"])
  assert.deepEqual(steps[1].args, ["exec", "prettier", "--check", "scripts/just-fix.mjs"])
})

test("buildFixSteps skips formatters on markdown-only diffs", () => {
  const plan = buildFixPlan(["AGENTS.md", "CODING_STANDARDS.md"], ROOT, {
    fileExists: () => true,
  })
  const steps = buildFixSteps(plan)

  assert.deepEqual(
    steps.map((step) => step.name),
    ["source-comments", "architecture"],
  )
})

test("buildFixSteps with --all formats the full workspace", () => {
  const fixPlan = buildFixPlan([], ROOT, { all: true, check: false })
  const fixSteps = buildFixSteps(fixPlan)
  assert.deepEqual(fixSteps[0], {
    name: "rust-fmt (all)",
    cmd: "cargo",
    args: ["fmt", "--all"],
  })
  assert.deepEqual(fixSteps[1], {
    name: "prettier (all)",
    cmd: "pnpm",
    args: ["format"],
  })

  const checkPlan = buildFixPlan([], ROOT, { all: true, check: true })
  const checkSteps = buildFixSteps(checkPlan)
  assert.deepEqual(checkSteps[0], {
    name: "rust-fmt (check all)",
    cmd: "cargo",
    args: ["fmt", "--all", "--", "--check"],
  })
  assert.deepEqual(checkSteps[1], {
    name: "prettier (check all)",
    cmd: "pnpm",
    args: ["format:check"],
  })
})

test("resolveCommand wraps pnpm in cmd.exe on Windows and runs directly elsewhere", () => {
  const win = resolveCommand("pnpm", ["exec", "prettier", "--check"], ROOT, "win32")
  assert.match(win.file.toLowerCase(), /cmd(\.exe)?$/)
  assert.deepEqual(win.args.slice(0, 3), ["/d", "/s", "/c"])
  assert.equal(win.args[3], '"pnpm exec prettier --check"')
  assert.equal(win.options.windowsVerbatimArguments, true)

  const unix = resolveCommand("pnpm", ["format:check"], ROOT, "linux")
  assert.equal(unix.file, "pnpm")
  assert.deepEqual(unix.args, ["format:check"])
  assert.equal(unix.options.windowsVerbatimArguments, undefined)
})
