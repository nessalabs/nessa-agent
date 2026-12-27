#!/usr/bin/env node
import { execFileSync, spawnSync } from "node:child_process"
import { existsSync } from "node:fs"
import { join } from "node:path"
import { fileURLToPath, pathToFileURL } from "node:url"

import { gitBase } from "./check-changed.mjs"
import { scriptTests } from "./check-scripts-changed.mjs"
import { planChange, readWorkspace } from "./ci-plan.mjs"
import { buildSpecIndex, loadStateCatalog, planSpecForDiff } from "./spec-index.mjs"
import { boundPages, checkedCrates, provedCrates, scope } from "./spec-scope.mjs"
import { REPLAY_SOURCES } from "./state-docs/replays/manifest.mjs"
import { planTs } from "./ts-plan.mjs"

const SUBCOMMANDS = new Set([
  "changed",
  "plan",
  "unit",
  "spec",
  "ci",
  "kani",
  "models",
  "all",
  "help",
])

const USAGE = `usage: just test [changed|plan|unit|spec|ci|kani|models|all] [--base <ref>] [--files <path>...] [--feature <path>...] [--all] [--json]`

export function parseArgs(argv) {
  let command = "changed"
  let base = null
  let all = false
  let json = false
  let files = null
  let features = []

  let i = 0
  if (argv.length > 0 && !argv[0].startsWith("-")) {
    if (!SUBCOMMANDS.has(argv[0])) {
      throw new Error(`unknown subcommand: ${argv[0]}\n${USAGE}`)
    }
    command = argv[0]
    i = 1
  }

  while (i < argv.length) {
    const arg = argv[i]
    if (arg === "--all") {
      all = true
      i += 1
    } else if (arg === "--json") {
      json = true
      i += 1
    } else if (arg === "--base") {
      if (i + 1 >= argv.length) throw new Error(`--base requires a git ref\n${USAGE}`)
      base = argv[i + 1]
      i += 2
    } else if (arg === "--files") {
      files = []
      i += 1
      while (i < argv.length && !argv[i].startsWith("-")) {
        files.push(argv[i])
        i += 1
      }
    } else if (arg === "--feature") {
      i += 1
      if (i >= argv.length || argv[i].startsWith("-")) {
        throw new Error(`--feature requires a feature spec path\n${USAGE}`)
      }
      while (i < argv.length && !argv[i].startsWith("-")) {
        features.push(argv[i])
        i += 1
      }
    } else if (arg === "-h" || arg === "--help") {
      command = "help"
      i += 1
    } else {
      throw new Error(`unknown argument: ${arg}\n${USAGE}`)
    }
  }

  return { command, base, all, json, files, features }
}

function gitLines(root, args) {
  const out = execFileSync("git", ["-C", root, ...args], {
    encoding: "utf8",
    stdio: ["ignore", "pipe", "pipe"],
  })
  return out
    .split("\n")
    .map((line) => line.trim())
    .filter(Boolean)
}

function resolveBaseRef(root, requestedBase) {
  if (requestedBase) return requestedBase
  const git = (args) => {
    const result = spawnSync("git", ["-C", root, ...args], { encoding: "utf8" })
    return result.status === 0 ? result.stdout : null
  }
  const base = gitBase(git)
  if (base === null)
    throw new Error("no merge base with main or a build branch; pass --base <ref>")
  return base
}

export function discoverChangedFiles(root, requestedBase = null) {
  const base = resolveBaseRef(root, requestedBase)
  const paths = new Set()
  for (const line of gitLines(root, [
    "diff",
    "--name-only",
    "--no-renames",
    `${base}...HEAD`,
  ])) {
    paths.add(line)
  }
  for (const line of gitLines(root, ["diff", "--name-only", "--no-renames"])) {
    paths.add(line)
  }
  for (const line of gitLines(root, [
    "diff",
    "--cached",
    "--name-only",
    "--no-renames",
  ])) {
    paths.add(line)
  }
  for (const line of gitLines(root, ["ls-files", "--others", "--exclude-standard"])) {
    paths.add(line)
  }
  return { base, files: [...paths].sort() }
}

export function directRustCrates(changedFiles, workspace) {
  const crates = new Set()
  for (const file of changedFiles) {
    const member = workspace.members.find((m) => file.startsWith(`${m.dir}/`))
    if (member) crates.add(member.name)
  }
  return [...crates].sort()
}

function reachableWorkspaceCrates(startCrates, workspace) {
  const reached = new Set(startCrates)
  const queue = [...startCrates]
  while (queue.length > 0) {
    const current = queue.shift()
    const deps = workspace.dependents.get(current)
    if (!deps) continue
    for (const dep of deps) {
      if (!reached.has(dep)) {
        reached.add(dep)
        queue.push(dep)
      }
    }
  }
  return [...reached]
}

export function buildTestPlan(
  changedFiles,
  root,
  { all = false, features = [], catalog = null } = {},
) {
  const workspace = readWorkspace(root)
  const rustInput = changedFiles.map((filename) => ({ filename }))
  const rustPlan = planChange(rustInput, workspace, {
    event: all ? "push" : "pull_request",
  })
  const tsPlan = planTs(changedFiles, { all })
  const proved = provedCrates(root)

  const directCrates = all
    ? workspace.members.map((m) => m.name).sort()
    : directRustCrates(changedFiles, workspace)
  const allAffectedRust = all
    ? [...new Set([...rustPlan.rustPackages, ...directCrates])]
    : [
        ...new Set([
          ...rustPlan.rustPackages,
          ...(rustPlan.reached ?? []),
          ...reachableWorkspaceCrates(directCrates, workspace),
        ]),
      ].sort()

  const baseSpecPlan = all
    ? { models: true, evidence: true, probes: "--registered", kaniCrates: proved }
    : scope(
        changedFiles,
        checkedCrates(root),
        boundPages(root),
        REPLAY_SOURCES,
        proved,
        allAffectedRust,
      )

  const specIndex = buildSpecIndex(root, { catalog })
  const diffSpec = all
    ? {
        features: [...specIndex.featuresByFile.keys()].sort(),
        ruleIds: [],
        rulePrefixes: [],
        rustCrates: [...specIndex.rustRuleIdsByCrate.keys()].sort(),
        tsTestFiles: [...specIndex.tsRuleIdsByFile.keys()].sort(),
        kaniCrates: specIndex.kaniCrates,
        modelPages: [],
        replayModels: specIndex.replays.map((r) => r.id).sort(),
        allModels: true,
      }
    : planSpecForDiff(changedFiles, specIndex, {
        affectedRustCrates: allAffectedRust,
        featurePaths: features,
      })

  const specPlan = {
    ...baseSpecPlan,
    kaniCrates: [...new Set([...baseSpecPlan.kaniCrates, ...diffSpec.kaniCrates])].sort(),
    features: diffSpec.features,
    ruleIds: diffSpec.ruleIds,
    rulePrefixes: diffSpec.rulePrefixes,
    rustCrates: diffSpec.rustCrates,
    tsTestFiles: diffSpec.tsTestFiles,
    modelPages: diffSpec.modelPages,
    replayModels: diffSpec.replayModels,
    allModels: all || diffSpec.allModels,
  }

  const nodeScriptTests = all
    ? []
    : scriptTests(changedFiles, (p) => existsSync(join(root, p)))

  const docsOnly =
    !all &&
    !rustPlan.code &&
    allAffectedRust.length === 0 &&
    tsPlan.mode === "related" &&
    tsPlan.relatedFiles.length === 0 &&
    !tsPlan.runWebhooks &&
    !tsPlan.runClient &&
    nodeScriptTests.length === 0 &&
    !specPlan.models &&
    !specPlan.evidence &&
    specPlan.kaniCrates.length === 0 &&
    specPlan.features.length === 0

  const archScriptsChanged =
    all || changedFiles.some((file) => file.startsWith("scripts/architecture/"))

  return {
    changedFiles,
    docsOnly,
    archScriptsChanged,
    scriptTests: nodeScriptTests,
    rust: {
      code: rustPlan.code || allAffectedRust.length > 0,
      clippy: rustPlan.rust || allAffectedRust.length > 0,
      directPackages: directCrates,
      packages: allAffectedRust,
      platformTests: rustPlan.platformTests,
      reasons: rustPlan.reasons,
    },
    ts: tsPlan,
    spec: specPlan,
  }
}

function hasNextest() {
  const probe = spawnSync("cargo", ["nextest", "--version"], { stdio: "ignore" })
  return probe.status === 0
}

function hasNessaDocs(root) {
  if (process.env.NESSA_DOCS_ROOT) return true
  return existsSync(join(root, "..", "nessa-docs"))
}

export function buildSteps(
  command,
  plan,
  { useNextest = false, docsAvailable = true } = {},
) {
  const steps = []

  const addRustTests = (packages) => {
    if (packages.length > 0) {
      const pkgArgs = packages.flatMap((pkg) => ["-p", pkg])
      steps.push({
        name: `rust-test (${packages.length} crate${packages.length === 1 ? "" : "s"})`,
        cmd: "cargo",
        args: useNextest ? ["nextest", "run", ...pkgArgs] : ["test", ...pkgArgs],
      })
    }
  }

  const addTsUnit = () => {
    if (plan.ts.mode === "all") {
      steps.push({ name: "ts-test (all)", cmd: "pnpm", args: ["test"] })
      return
    }
    if (plan.ts.relatedFiles.length > 0) {
      steps.push({
        name: `ts-vitest (${plan.ts.relatedFiles.length} files)`,
        cmd: "pnpm",
        args: [
          "exec",
          "vitest",
          "related",
          "--run",
          "--passWithNoTests",
          "--config",
          "vitest.config.ts",
          ...plan.ts.relatedFiles,
        ],
      })
    }
    if (plan.ts.runWebhooks) {
      steps.push({ name: "ts-webhooks", cmd: "pnpm", args: ["test:github-webhooks"] })
    }
    if (plan.ts.runClient) {
      steps.push({ name: "ts-client", cmd: "pnpm", args: ["client:test"] })
    }
  }

  const addScriptTests = () => {
    if (plan.scriptTests.length > 0) {
      steps.push({
        name: `script-tests (${plan.scriptTests.length} file${plan.scriptTests.length === 1 ? "" : "s"})`,
        cmd: process.execPath,
        args: ["--test", ...plan.scriptTests],
      })
    }
  }

  const addKani = () => {
    for (const crate of plan.spec.kaniCrates) {
      steps.push({
        name: `kani (${crate})`,
        cmd: "cargo",
        args: ["kani", "-p", crate],
      })
    }
  }

  const addModels = ({ strictDocs = true } = {}) => {
    const runAllModels = Boolean(plan.spec.allModels)
    const pages = plan.spec.modelPages ?? []
    const replayModels = plan.spec.replayModels ?? []
    const shouldCheckModels = runAllModels || plan.spec.models || pages.length > 0
    const shouldCheckReplays = runAllModels || replayModels.length > 0

    if (shouldCheckModels) {
      if (strictDocs || docsAvailable) {
        const pageArgs = runAllModels ? [] : pages.map((page) => `--page=${page}`)
        steps.push({
          name:
            pageArgs.length > 0
              ? `state-models (${pageArgs.length} page${pageArgs.length === 1 ? "" : "s"})`
              : "state-models (all)",
          cmd: process.execPath,
          args: ["scripts/state-docs/check.mjs", "--models", ...pageArgs],
        })
      }
      const probeArgs =
        runAllModels || pages.length === 0
          ? ["--registered"]
          : pages.map((page) => `--page=${page}`)
      steps.push({
        name:
          runAllModels || pages.length === 0
            ? "state-probes (registered)"
            : `state-probes (${pages.length} page${pages.length === 1 ? "" : "s"})`,
        cmd: process.execPath,
        args: ["scripts/state-docs/probe-models.mjs", ...probeArgs],
      })
    }

    if (shouldCheckReplays) {
      const modelArgs = runAllModels
        ? []
        : replayModels.map((model) => `--model=${model}`)
      steps.push({
        name:
          modelArgs.length > 0
            ? `state-replays (${modelArgs.length} model${modelArgs.length === 1 ? "" : "s"})`
            : "state-replays (all)",
        cmd: process.execPath,
        args: ["scripts/state-docs/replay-models.mjs", ...modelArgs],
      })
    }
  }

  if (command === "all") {
    steps.push({ name: "pnpm-check", cmd: "pnpm", args: ["check"] })
    return steps
  }

  if (command === "unit") {
    const unitPackages =
      plan.rust.directPackages.length > 0 ? plan.rust.directPackages : plan.rust.packages
    addRustTests(unitPackages)
    addTsUnit()
    addScriptTests()
    return steps
  }

  if (command === "spec") {
    const specCrates = plan.spec.rustCrates ?? []
    const prefixes = (plan.spec.rulePrefixes ?? []).map((p) => p.toLowerCase())
    if (specCrates.length > 0) {
      const pkgArgs = specCrates.flatMap((pkg) => ["-p", pkg])
      if (useNextest) {
        const filterExpr =
          prefixes.length > 0
            ? `test(/(^|::)(spec|prop)_(${prefixes.join("|")})_/)`
            : "test(/(^|::)(spec|prop)_/)"
        steps.push({
          name: `spec-rust (${specCrates.length} crate${specCrates.length === 1 ? "" : "s"})`,
          cmd: "cargo",
          args: ["nextest", "run", ...pkgArgs, "-E", filterExpr],
        })
      } else {
        const filters =
          prefixes.length > 0 ? prefixes.map((p) => `_${p}_`) : ["spec_", "prop_"]
        steps.push({
          name: `spec-rust (${specCrates.length} crate${specCrates.length === 1 ? "" : "s"})`,
          cmd: "cargo",
          args: ["test", ...pkgArgs, "--", ...filters],
        })
      }
    }
    const specTsFiles = plan.spec.tsTestFiles ?? []
    const vitestFiles = specTsFiles.filter(
      (file) => file.startsWith("src/") || file.startsWith("packages/"),
    )
    const nodeTestFiles = specTsFiles.filter(
      (file) => !file.startsWith("src/") && !file.startsWith("packages/"),
    )
    if (vitestFiles.length > 0) {
      steps.push({
        name: `spec-ts (${vitestFiles.length} file${vitestFiles.length === 1 ? "" : "s"})`,
        cmd: "pnpm",
        args: [
          "exec",
          "vitest",
          "run",
          "--passWithNoTests",
          "--config",
          "vitest.config.ts",
          ...vitestFiles,
        ],
      })
    }
    if (nodeTestFiles.length > 0) {
      steps.push({
        name: `spec-node (${nodeTestFiles.length} file${nodeTestFiles.length === 1 ? "" : "s"})`,
        cmd: process.execPath,
        args: ["--test", ...nodeTestFiles],
      })
    }
    addKani()
    addModels({ strictDocs: false })
    return steps
  }

  if (command === "kani") {
    addKani()
    return steps
  }

  if (command === "models") {
    addModels({ strictDocs: true })
    return steps
  }

  if (command === "changed") {
    addRustTests(plan.rust.packages)
    addTsUnit()
    addScriptTests()
    addKani()
    addModels({ strictDocs: false })
    return steps
  }

  if (command === "ci") {
    if (plan.archScriptsChanged) {
      steps.push({ name: "architecture", cmd: "pnpm", args: ["architecture"] })
    } else {
      steps.push({
        name: "architecture",
        cmd: "node",
        args: ["scripts/check-architecture.mjs"],
      })
    }
    if (plan.docsOnly) {
      steps.push({
        name: "docs-only-test",
        cmd: "node",
        args: ["--test", "scripts/documentation-only.test.mjs"],
      })
      return steps
    }
    steps.push({ name: "format-check", cmd: "pnpm", args: ["format:check"] })
    steps.push({ name: "lint", cmd: "pnpm", args: ["lint"] })
    addRustTests(plan.rust.packages)
    if (plan.rust.clippy && plan.rust.packages.length > 0) {
      const pkgArgs = plan.rust.packages.flatMap((pkg) => ["-p", pkg])
      steps.push({
        name: "rust-fmt",
        cmd: "cargo",
        args: ["fmt", "--all", "--", "--check"],
      })
      steps.push({
        name: `rust-clippy (${plan.rust.packages.length} crates)`,
        cmd: "cargo",
        args: ["clippy", ...pkgArgs, "--all-targets", "--", "-D", "warnings"],
      })
    }
    addTsUnit()
    addScriptTests()
    addKani()
    addModels({ strictDocs: true })
    return steps
  }

  return steps
}

function formatSeconds(ms) {
  return `${(ms / 1000).toFixed(2)}s`
}

function quoteWinArg(arg) {
  if (/^[A-Za-z0-9._/:@+-]+$/.test(arg)) return arg
  return `"${arg.replace(/"/g, '\\"')}"`
}

export function resolveCommand(cmd, args, root, platform = process.platform) {
  if (platform === "win32" && cmd === "pnpm") {
    const commandLine = ["pnpm", ...args.map(quoteWinArg)].join(" ")
    return {
      file: process.env.comspec || process.env.ComSpec || "cmd.exe",
      args: ["/d", "/s", "/c", `"${commandLine}"`],
      options: { cwd: root, stdio: "inherit", windowsVerbatimArguments: true },
    }
  }
  return { file: cmd, args, options: { cwd: root, stdio: "inherit" } }
}

function printHumanPlan(plan, base) {
  const modelSummary = plan.spec.allModels
    ? "all (--registered)"
    : (plan.spec.modelPages?.length ?? 0) > 0
      ? `${plan.spec.modelPages.length} page(s): ${plan.spec.modelPages.join(", ")}`
      : "none"
  const replaySummary = plan.spec.allModels
    ? "all"
    : (plan.spec.replayModels?.length ?? 0) > 0
      ? `${plan.spec.replayModels.length} model(s): ${plan.spec.replayModels.join(", ")}`
      : "none"
  const lines = [
    `base: ${base} (${plan.changedFiles.length} changed file${plan.changedFiles.length === 1 ? "" : "s"})`,
    `docs-only: ${plan.docsOnly}`,
    `rust crates (${plan.rust.packages.length}): ${plan.rust.packages.length > 0 ? plan.rust.packages.join(", ") : "none"}`,
    `ts mode: ${plan.ts.mode}${plan.ts.relatedFiles.length > 0 ? ` (${plan.ts.relatedFiles.length} files)` : ""}${plan.ts.runWebhooks ? " +webhooks" : ""}${plan.ts.runClient ? " +client" : ""}`,
    `script tests (${plan.scriptTests.length}): ${plan.scriptTests.length > 0 ? plan.scriptTests.join(", ") : "none"}`,
    `spec features (${plan.spec.features?.length ?? 0}): ${plan.spec.features?.length > 0 ? plan.spec.features.join(", ") : "none"}`,
    `spec rust crates (${plan.spec.rustCrates?.length ?? 0}): ${plan.spec.rustCrates?.length > 0 ? plan.spec.rustCrates.join(", ") : "none"}`,
    `spec ts files (${plan.spec.tsTestFiles?.length ?? 0}): ${plan.spec.tsTestFiles?.length > 0 ? plan.spec.tsTestFiles.join(", ") : "none"}`,
    `kani crates (${plan.spec.kaniCrates.length}): ${plan.spec.kaniCrates.length > 0 ? plan.spec.kaniCrates.join(", ") : "none"}`,
    `state models: ${modelSummary}`,
    `state replays: ${replaySummary}`,
  ]
  process.stdout.write(`${lines.join("\n")}\n`)
}

function runSteps(command, steps, root) {
  if (steps.length === 0) {
    process.stderr.write(
      `just test ${command}: nothing affected in diff (pass --all to run everything)\n`,
    )
    return 0
  }

  const results = []
  const totalStart = process.hrtime.bigint()

  for (const step of steps) {
    process.stderr.write(`→ [${step.name}] ${step.cmd} ${step.args.join(" ")}\n`)
    const start = process.hrtime.bigint()
    const launch = resolveCommand(step.cmd, step.args, root)
    const res = spawnSync(launch.file, launch.args, launch.options)
    const elapsedMs = Number(process.hrtime.bigint() - start) / 1e6
    results.push({ name: step.name, elapsedMs, status: res.status ?? 1 })
    if (res.error) {
      process.stderr.write(
        `✗ [${step.name}] failed to spawn ${step.cmd}: ${res.error.message}\n`,
      )
      return 1
    }
    if ((res.status ?? 1) !== 0) {
      process.stderr.write(
        `✗ [${step.name}] exited with ${res.status} in ${formatSeconds(elapsedMs)}\n`,
      )
      return res.status ?? 1
    }
  }

  const totalMs = Number(process.hrtime.bigint() - totalStart) / 1e6
  const breakdown = results
    .map((r) => `${r.name}: ${formatSeconds(r.elapsedMs)}`)
    .join(", ")
  process.stderr.write(
    `✓ just test ${command}: ${formatSeconds(totalMs)} (${breakdown})\n`,
  )
  return 0
}

const invoked = process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href
if (invoked) {
  const root = fileURLToPath(new URL("..", import.meta.url))
  let parsed
  try {
    parsed = parseArgs(process.argv.slice(2))
  } catch (error) {
    process.stderr.write(`${error.message}\n`)
    process.exit(2)
  }

  if (parsed.command === "help") {
    process.stdout.write(`${USAGE}\n`)
    process.exit(0)
  }

  const discovered = parsed.files
    ? { base: "--files", files: parsed.files }
    : parsed.features.length > 0 && parsed.command === "spec"
      ? { base: "--feature", files: parsed.features }
      : discoverChangedFiles(root, parsed.base)
  const catalog = await loadStateCatalog(root)
  const plan = buildTestPlan(discovered.files, root, {
    all: parsed.all,
    features: parsed.features,
    catalog,
  })

  if (parsed.command === "plan") {
    if (parsed.json) {
      process.stdout.write(
        `${JSON.stringify({ base: discovered.base, ...plan }, null, 2)}\n`,
      )
    } else {
      printHumanPlan(plan, discovered.base)
    }
    process.exit(0)
  }

  const steps = buildSteps(parsed.command, plan, {
    useNextest: hasNextest(),
    docsAvailable: hasNessaDocs(root),
  })
  if (parsed.json) {
    process.stdout.write(
      `${JSON.stringify({ command: parsed.command, steps }, null, 2)}\n`,
    )
    process.exit(0)
  }
  process.exit(runSteps(parsed.command, steps, root))
}
