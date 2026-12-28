import assert from "node:assert/strict"
import { execFileSync } from "node:child_process"
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import test from "node:test"
import { fileURLToPath } from "node:url"

import { checkSpecScenarios } from "./check-spec-scenarios.mjs"
import {
  buildSteps,
  buildTestPlan,
  cargoStepEnv,
  discoverChangedFiles,
  parseArgs,
  resolveCommand,
} from "./just-test.mjs"

const ROOT = fileURLToPath(new URL("..", import.meta.url))

test("parseArgs defaults to changed and parses flags", () => {
  assert.deepEqual(parseArgs([]), {
    command: "changed",
    base: null,
    all: false,
    json: false,
    files: null,
    features: [],
  })
  assert.deepEqual(parseArgs(["plan", "--json", "--base", "main"]), {
    command: "plan",
    base: "main",
    all: false,
    json: true,
    files: null,
    features: [],
  })
  assert.deepEqual(parseArgs(["unit", "--files", "a.rs", "b.ts"]), {
    command: "unit",
    base: null,
    all: false,
    json: false,
    files: ["a.rs", "b.ts"],
    features: [],
  })
  assert.deepEqual(
    parseArgs(["spec", "--feature", "design/features/agents/handover.md"]),
    {
      command: "spec",
      base: null,
      all: false,
      json: false,
      files: null,
      features: ["design/features/agents/handover.md"],
    },
  )
  assert.throws(() => parseArgs(["bogus"]), /unknown subcommand/)
  assert.throws(() => parseArgs(["plan", "--base"]), /--base requires/)
  assert.throws(() => parseArgs(["spec", "--feature"]), /--feature requires/)
})

test("buildTestPlan marks markdown-only diffs as docsOnly", () => {
  const plan = buildTestPlan(["AGENTS.md", "CODING_STANDARDS.md"], ROOT)
  assert.equal(plan.docsOnly, true)
  assert.deepEqual(plan.rust.packages, [])
  assert.equal(plan.ts.mode, "related")
  assert.deepEqual(plan.ts.relatedFiles, [])
  assert.deepEqual(plan.scriptTests, [])
  assert.deepEqual(plan.spec.kaniCrates, [])
  assert.equal(plan.spec.models, false)

  assert.deepEqual(buildSteps("unit", plan), [])
  const ciSteps = buildSteps("ci", plan).map((s) => s.name)
  assert.deepEqual(ciSteps, ["architecture", "docs-only-test"])
})

test("buildTestPlan scopes a single core crate to its reverse dependents and Kani crate", () => {
  const plan = buildTestPlan(["crates/nessa-egress-core/src/lib.rs"], ROOT)
  assert.equal(plan.docsOnly, false)
  assert.ok(plan.rust.packages.includes("nessa-egress-core"))
  assert.ok(plan.spec.kaniCrates.includes("nessa-egress-core"))
  assert.equal(plan.ts.mode, "related")
  assert.deepEqual(plan.ts.relatedFiles, [])

  const unitSteps = buildSteps("unit", plan)
  assert.equal(unitSteps.length, 1)
  assert.deepEqual(unitSteps[0].args, ["test", "-p", "nessa-egress-core"])

  const changedSteps = buildSteps("changed", plan)
  assert.ok(changedSteps[0].args.includes("nessa-egress-core"))
  assert.ok(changedSteps[0].args.length > unitSteps[0].args.length)

  const kaniSteps = buildSteps("kani", plan)
  assert.equal(kaniSteps.length, 1)
  assert.deepEqual(kaniSteps[0].args, ["kani", "-p", "nessa-egress-core"])
})

test("buildTestPlan includes affected workspace crates outside RUST_TEST_PACKAGES", () => {
  const imagesPlan = buildTestPlan(["crates/nessa-images/src/lib.rs"], ROOT)
  assert.ok(imagesPlan.rust.directPackages.includes("nessa-images"))
  assert.ok(imagesPlan.rust.packages.includes("nessa-images"))

  const tauriPlan = buildTestPlan(["src-tauri/src/lib.rs"], ROOT)
  assert.deepEqual(tauriPlan.rust.directPackages, ["nessa-app"])
  assert.ok(tauriPlan.rust.packages.includes("nessa-app"))
  const tauriUnit = buildSteps("unit", tauriPlan)
  assert.equal(tauriUnit.length, 1)
  assert.deepEqual(tauriUnit[0].args, ["test", "-p", "nessa-app"])
})

test("buildTestPlan schedules affected Node script tests", () => {
  const plan = buildTestPlan(["scripts/just-test.mjs"], ROOT)
  assert.deepEqual(plan.scriptTests, ["scripts/just-test.test.mjs"])

  for (const mode of ["unit", "changed", "ci"]) {
    const steps = buildSteps(mode, plan)
    const scriptStep = steps.find((s) => s.name.startsWith("script-tests"))
    assert.ok(scriptStep, `expected script-tests step in ${mode}`)
    assert.deepEqual(scriptStep.args, ["--test", "scripts/just-test.test.mjs"])
  }
})

test("buildTestPlan scopes a single TS model file to vitest related only", () => {
  const plan = buildTestPlan(["src/desktop/model/check-reachable.ts"], ROOT)
  assert.equal(plan.docsOnly, false)
  assert.deepEqual(plan.rust.packages, [])
  assert.equal(plan.ts.mode, "related")
  assert.ok(plan.ts.relatedFiles.includes("src/desktop/model/check-reachable.ts"))
  assert.deepEqual(plan.spec.kaniCrates, [])

  const unitSteps = buildSteps("unit", plan)
  assert.equal(unitSteps.length, 1)
  assert.equal(unitSteps[0].cmd, "pnpm")
  assert.ok(unitSteps[0].args.includes("vitest"))
  assert.ok(unitSteps[0].args.includes("related"))
})

test("resolveCommand wraps pnpm in cmd.exe on Windows and runs directly elsewhere", () => {
  const win = resolveCommand("pnpm", ["exec", "vitest", "related"], ROOT, "win32")
  assert.match(win.file.toLowerCase(), /cmd(\.exe)?$/)
  assert.deepEqual(win.args.slice(0, 3), ["/d", "/s", "/c"])
  assert.equal(win.args[3], '"pnpm exec vitest related"')
  assert.equal(win.options.windowsVerbatimArguments, true)

  const unix = resolveCommand("pnpm", ["test"], ROOT, "linux")
  assert.equal(unix.file, "pnpm")
  assert.deepEqual(unix.args, ["test"])
  assert.equal(unix.options.windowsVerbatimArguments, undefined)
})

test("buildSteps for all delegates to pnpm check", () => {
  const plan = buildTestPlan(["AGENTS.md"], ROOT, { all: true })
  const steps = buildSteps("all", plan)
  assert.deepEqual(steps, [{ name: "pnpm-check", cmd: "pnpm", args: ["check"] }])
})

function repository(t) {
  const root = mkdtempSync(join(tmpdir(), "just-test-base-"))
  t.after(() => rmSync(root, { recursive: true, force: true }))
  const env = { ...process.env, GIT_CONFIG_GLOBAL: "/dev/null", GIT_CONFIG_NOSYSTEM: "1" }
  for (const name of Object.keys(env))
    if (/^GIT_(DIR|WORK_TREE|INDEX_FILE|PREFIX|COMMON_DIR)$/u.test(name)) delete env[name]
  const git = (...args) =>
    execFileSync("git", ["-C", root, ...args], { encoding: "utf8", env }).trim()
  const commit = (file) => {
    writeFileSync(join(root, file), file)
    git("add", file)
    git("-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "-m", file)
    return git("rev-parse", "HEAD")
  }
  git("init", "-q", "-b", "main")
  return { root, git, commit }
}

test("changed files start at the nearest of main and the build branches", (t) => {
  const { root, git, commit } = repository(t)
  const main = commit("main.txt")
  git("update-ref", "refs/remotes/origin/main", main)
  git("checkout", "-q", "-b", "claude/piece")
  const build = commit("build.txt")
  git("update-ref", "refs/remotes/origin/build/wave", build)
  commit("piece.txt")
  assert.deepEqual(discoverChangedFiles(root), { base: build, files: ["piece.txt"] })

  git("checkout", "-q", "-b", "build/wave")
  assert.deepEqual(discoverChangedFiles(root), {
    base: main,
    files: ["build.txt", "piece.txt"],
  })
})

test("committed changes without a merge base are refused, not skipped", (t) => {
  const { root, git, commit } = repository(t)
  git("update-ref", "refs/remotes/origin/main", commit("main.txt"))
  git("checkout", "-q", "--orphan", "other")
  commit("other.txt")
  git("branch", "-D", "main")
  assert.throws(() => discoverChangedFiles(root), /no merge base .*--base/)
})

test("an explicit missing base ref throws instead of returning an empty file list", (t) => {
  const { root, commit } = repository(t)
  commit("main.txt")
  assert.throws(() => discoverChangedFiles(root, "missing-ref"), /git diff .*failed/)
})

test("buildSteps uses cargo nextest run in unit mode when useNextest is true", () => {
  const plan = buildTestPlan(["crates/nessa-egress-core/src/lib.rs"], ROOT)
  const steps = buildSteps("unit", plan, { useNextest: true })
  assert.equal(steps.length, 1)
  assert.equal(steps[0].cmd, "cargo")
  assert.deepEqual(steps[0].args, ["nextest", "run", "-p", "nessa-egress-core"])
})

test("buildSteps generates spec steps with and without rule prefixes and nextest", () => {
  const basePlan = {
    rust: { directPackages: [], packages: [] },
    ts: { mode: "related", relatedFiles: [], runWebhooks: false, runClient: false },
    scriptTests: [],
    spec: {
      rustCrates: ["nessa-agent-engine"],
      rulePrefixes: ["HAND", "TURN"],
      tsTestFiles: ["src/conversation/model/turn.test.ts", "scripts/spec-scope.test.mjs"],
      kaniCrates: ["nessa-agent-core"],
      modelPages: ["agent-lifecycle"],
      replayModels: ["handover"],
      models: false,
      allModels: false,
    },
  }

  const cargoPrefixed = buildSteps("spec", basePlan, { useNextest: false })
  assert.deepEqual(cargoPrefixed[0], {
    name: "spec-rust (1 crate)",
    cmd: "cargo",
    args: ["test", "-p", "nessa-agent-engine", "--", "_hand_", "_turn_"],
  })
  assert.deepEqual(cargoPrefixed[1], {
    name: "spec-ts (1 file)",
    cmd: "pnpm",
    args: [
      "exec",
      "vitest",
      "run",
      "--passWithNoTests",
      "--config",
      "vitest.config.ts",
      "src/conversation/model/turn.test.ts",
    ],
  })
  assert.deepEqual(cargoPrefixed[2], {
    name: "spec-node (1 file)",
    cmd: process.execPath,
    args: ["--test", "scripts/spec-scope.test.mjs"],
  })
  assert.deepEqual(cargoPrefixed[3], {
    name: "kani (nessa-agent-core)",
    cmd: "cargo",
    args: ["kani", "-p", "nessa-agent-core"],
  })
  assert.deepEqual(cargoPrefixed[4], {
    name: "state-models (1 page)",
    cmd: process.execPath,
    args: ["scripts/state-docs/check.mjs", "--models", "--page=agent-lifecycle"],
  })
  assert.deepEqual(cargoPrefixed[5], {
    name: "state-probes (1 page)",
    cmd: process.execPath,
    args: ["scripts/state-docs/probe-models.mjs", "--page=agent-lifecycle"],
  })
  assert.deepEqual(cargoPrefixed[6], {
    name: "state-replays (1 model)",
    cmd: process.execPath,
    args: ["scripts/state-docs/replay-models.mjs", "--model=handover"],
  })

  const nextestPrefixed = buildSteps("spec", basePlan, { useNextest: true })
  assert.deepEqual(nextestPrefixed[0], {
    name: "spec-rust (1 crate)",
    cmd: "cargo",
    args: [
      "nextest",
      "run",
      "-p",
      "nessa-agent-engine",
      "-E",
      "test(/(^|::)(spec|prop)_(hand|turn)_/)",
    ],
  })

  const unprefixedPlan = {
    ...basePlan,
    spec: {
      ...basePlan.spec,
      rulePrefixes: [],
      tsTestFiles: [],
      kaniCrates: [],
      modelPages: [],
      replayModels: [],
    },
  }

  const cargoUnprefixed = buildSteps("spec", unprefixedPlan, { useNextest: false })
  assert.deepEqual(cargoUnprefixed, [
    {
      name: "spec-rust (1 crate)",
      cmd: "cargo",
      args: ["test", "-p", "nessa-agent-engine", "--", "spec_", "prop_"],
    },
  ])

  const nextestUnprefixed = buildSteps("spec", unprefixedPlan, { useNextest: true })
  assert.deepEqual(nextestUnprefixed, [
    {
      name: "spec-rust (1 crate)",
      cmd: "cargo",
      args: [
        "nextest",
        "run",
        "-p",
        "nessa-agent-engine",
        "-E",
        "test(/(^|::)(spec|prop)_/)",
      ],
    },
  ])
})

test("cargoStepEnv enables sccache for cargo steps unless RUSTC_WRAPPER is already set or running kani", () => {
  const base = { PATH: "/usr/bin" }
  assert.deepEqual(cargoStepEnv("cargo", ["test", "-p", "nessa-timer"], base, true), {
    PATH: "/usr/bin",
    RUSTC_WRAPPER: "sccache",
    CARGO_INCREMENTAL: "0",
  })
  assert.equal(
    cargoStepEnv("cargo", ["test", "-p", "nessa-timer"], base, false),
    undefined,
  )
  assert.equal(
    cargoStepEnv(
      "cargo",
      ["test", "-p", "nessa-timer"],
      { ...base, RUSTC_WRAPPER: "" },
      true,
    ),
    undefined,
  )
  assert.equal(
    cargoStepEnv(
      "cargo",
      ["clippy", "-p", "nessa-timer"],
      { ...base, RUSTC_WRAPPER: "/custom/wrapper" },
      true,
    ),
    undefined,
  )
  assert.equal(
    cargoStepEnv("cargo", ["kani", "-p", "nessa-egress-core"], base, true),
    undefined,
  )
  assert.equal(cargoStepEnv("pnpm", ["test"], base, true), undefined)
})

test("checkSpecScenarios verifies Rust, TS, and story scenarios and catches slug typos", () => {
  const dir = mkdtempSync(join(tmpdir(), "spec-scenarios-"))
  try {
    mkdirSync(join(dir, "design/features/demo"), { recursive: true })
    mkdirSync(join(dir, "crates/demo/tests"), { recursive: true })
    mkdirSync(join(dir, "src/demo"), { recursive: true })
    mkdirSync(join(dir, "scripts"), { recursive: true })
    mkdirSync(join(dir, "verification/eval/turns/stories"), { recursive: true })

    writeFileSync(
      join(dir, "design/features/demo/alpha.md"),
      [
        "# Alpha",
        "- **ALPHA-001**: Rust rule.",
        "  Required scenarios: rust-works, typo-slug",
        "- **ALPHA-002**: TS, script, and story rule.",
        "  Required scenarios: ts-works, script-works, story-works",
      ].join("\n"),
    )
    writeFileSync(
      join(dir, "crates/demo/tests/alpha.rs"),
      "#[test]\nfn spec_alpha_001_rust_works() {}\n",
    )
    writeFileSync(
      join(dir, "src/demo/alpha.test.ts"),
      'test("[ALPHA-002|test|ts-works] works", () => {})\n',
    )
    writeFileSync(
      join(dir, "scripts/alpha.test.mjs"),
      'test("[ALPHA-002|test|script-works] works", () => {})\n',
    )
    writeFileSync(
      join(dir, "verification/eval/turns/stories/alpha.ts"),
      'export default story({ rule: "ALPHA-002", scenario: "story-works" }, async () => {})\n',
    )

    const result = checkSpecScenarios(dir, ["design/features/demo/alpha.md"])
    assert.equal(result.checked, 5)
    assert.deepEqual(result.missing, [
      {
        file: "design/features/demo/alpha.md",
        ruleId: "ALPHA-001",
        slug: "typo-slug",
        expectedRust: "spec_alpha_001_typo_slug",
      },
    ])
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }

  const bread = checkSpecScenarios(ROOT, [
    "design/features/desktop/browser-bridge-reads.md",
    "design/features/gateway/data-crate.md",
  ])
  assert.ok(bread.checked > 0)
  assert.deepEqual(bread.missing, [])
})

test("buildSteps schedules spec-scenarios first when feature files changed", () => {
  const plan = buildTestPlan(["design/features/desktop/browser-bridge-reads.md"], ROOT)
  const steps = buildSteps("spec", plan, { useNextest: false })
  assert.deepEqual(steps[0], {
    name: "spec-scenarios (1 file)",
    cmd: process.execPath,
    args: [
      "scripts/check-spec-scenarios.mjs",
      "design/features/desktop/browser-bridge-reads.md",
    ],
  })
})
