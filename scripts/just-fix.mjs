#!/usr/bin/env node
import { spawnSync } from "node:child_process"
import { existsSync } from "node:fs"
import { extname, join } from "node:path"
import { fileURLToPath, pathToFileURL } from "node:url"

import { memberOf, readWorkspace } from "./ci-plan.mjs"
import { discoverChangedFiles, resolveCommand } from "./diff-plan-support.mjs"

export const PRETTIER_DIRS = ["src", "scripts", "packages", "verification"]
export const PRETTIER_FILES = ["eslint.config.js", "prettier.config.js"]
export const PRETTIER_TARGETS = [...PRETTIER_DIRS, ...PRETTIER_FILES]

const PRETTIER_EXTENSIONS = new Set([
  ".js",
  ".jsx",
  ".ts",
  ".tsx",
  ".mjs",
  ".cjs",
  ".mts",
  ".cts",
  ".json",
  ".css",
])

const USAGE =
  "usage: just fix [--check] [--plan] [--skip-arch] [--all] [--json] [--base <ref>] [--files <path>...]"

export function parseArgs(argv) {
  let check = false
  let plan = false
  let skipArch = false
  let all = false
  let json = false
  let help = false
  let base = null
  let files = null

  let i = 0
  while (i < argv.length) {
    const arg = argv[i]
    if (arg === "--check") {
      check = true
      i += 1
    } else if (arg === "--plan") {
      plan = true
      i += 1
    } else if (arg === "--skip-arch") {
      skipArch = true
      i += 1
    } else if (arg === "--all") {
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
    } else if (arg === "-h" || arg === "--help") {
      help = true
      i += 1
    } else {
      throw new Error(`unknown argument: ${arg}\n${USAGE}`)
    }
  }

  return { check, plan, skipArch, all, json, help, base, files }
}

export function isPrettierFile(filePath) {
  const normalized = filePath.replaceAll("\\", "/").replace(/^\.\//, "")
  if (PRETTIER_FILES.includes(normalized)) return true
  if (!PRETTIER_DIRS.some((dir) => normalized.startsWith(`${dir}/`))) return false
  return PRETTIER_EXTENSIONS.has(extname(normalized).toLowerCase())
}

export function classifyChangedFiles(
  changedFiles,
  workspace,
  { fileExists = () => true } = {},
) {
  const rustCrates = new Set()
  const prettierFiles = new Set()

  for (const file of changedFiles) {
    if (file.endsWith(".rs")) {
      const member = memberOf(workspace, file)
      if (member) rustCrates.add(member.name)
    }
    if (isPrettierFile(file) && fileExists(file)) {
      prettierFiles.add(file)
    }
  }

  return {
    rustCrates: [...rustCrates].sort(),
    prettierFiles: [...prettierFiles].sort(),
  }
}

export function buildFixPlan(
  changedFiles,
  root,
  {
    all = false,
    check = false,
    skipArch = false,
    workspace = null,
    fileExists = null,
  } = {},
) {
  const resolvedWorkspace = workspace ?? readWorkspace(root)
  const exists = fileExists ?? ((file) => existsSync(join(root, file)))
  const sortedFiles = [...new Set(changedFiles)].sort()
  const classified = classifyChangedFiles(sortedFiles, resolvedWorkspace, {
    fileExists: exists,
  })

  return {
    changedFiles: sortedFiles,
    all,
    check,
    skipArch,
    rustCrates: classified.rustCrates,
    prettierFiles: classified.prettierFiles,
  }
}

export function buildFixSteps(plan) {
  const steps = []

  if (plan.all) {
    steps.push({
      name: plan.check ? "rust-fmt (check all)" : "rust-fmt (all)",
      cmd: "cargo",
      args: plan.check ? ["fmt", "--all", "--", "--check"] : ["fmt", "--all"],
    })
  } else if (plan.rustCrates.length > 0) {
    const pkgArgs = plan.rustCrates.flatMap((pkg) => ["-p", pkg])
    steps.push({
      name: `rust-fmt (${plan.rustCrates.length} crate${plan.rustCrates.length === 1 ? "" : "s"})`,
      cmd: "cargo",
      args: plan.check ? ["fmt", ...pkgArgs, "--", "--check"] : ["fmt", ...pkgArgs],
    })
  }

  if (plan.all) {
    steps.push({
      name: plan.check ? "prettier (check all)" : "prettier (all)",
      cmd: "pnpm",
      args: [plan.check ? "format:check" : "format"],
    })
  } else if (plan.prettierFiles.length > 0) {
    steps.push({
      name: `prettier (${plan.prettierFiles.length} file${plan.prettierFiles.length === 1 ? "" : "s"})`,
      cmd: "pnpm",
      args: [
        "exec",
        "prettier",
        plan.check ? "--check" : "--write",
        ...plan.prettierFiles,
      ],
    })
  }

  steps.push({
    name: "source-comments",
    cmd: process.execPath,
    args: ["scripts/source-comments.mjs", "check"],
  })

  if (!plan.skipArch) {
    steps.push({
      name: "architecture",
      cmd: process.execPath,
      args: ["scripts/check-architecture.mjs"],
    })
  }

  return steps
}

function formatSeconds(ms) {
  return `${(ms / 1000).toFixed(2)}s`
}

export function resolveDiscoveredFiles(parsed, root, discover = discoverChangedFiles) {
  if (parsed.all) return { base: "--all", files: [] }
  if (parsed.files) return { base: "--files", files: parsed.files }
  return discover(root, parsed.base)
}

function printHumanPlan(plan, steps, base) {
  const mode = plan.check ? "check" : "fix"
  const lines = [
    `base: ${base} (${plan.changedFiles.length} changed file${plan.changedFiles.length === 1 ? "" : "s"})`,
    `mode: ${mode}${plan.all ? " (all)" : ""}`,
    `rust crates (${plan.rustCrates.length}): ${plan.rustCrates.length > 0 ? plan.rustCrates.join(", ") : "none"}`,
    `prettier files (${plan.prettierFiles.length}): ${plan.prettierFiles.length > 0 ? plan.prettierFiles.join(", ") : "none"}`,
    `skip-arch: ${plan.skipArch}`,
    `steps (${steps.length}):`,
    ...steps.map((step) => `  - [${step.name}] ${step.cmd} ${step.args.join(" ")}`),
  ]
  process.stdout.write(`${lines.join("\n")}\n`)
}

function runSteps(steps, root, { check = false } = {}) {
  const label = check ? "just fix --check" : "just fix"
  if (steps.length === 0) {
    process.stderr.write(`${label}: nothing to run\n`)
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
  process.stderr.write(`✓ ${label}: ${formatSeconds(totalMs)} (${breakdown})\n`)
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

  if (parsed.help) {
    process.stdout.write(`${USAGE}\n`)
    process.exit(0)
  }

  const discovered = resolveDiscoveredFiles(parsed, root)
  const plan = buildFixPlan(discovered.files, root, {
    all: parsed.all,
    check: parsed.check,
    skipArch: parsed.skipArch,
  })
  const steps = buildFixSteps(plan)

  if (parsed.plan || parsed.json) {
    if (parsed.json) {
      process.stdout.write(
        `${JSON.stringify({ base: discovered.base, plan, steps }, null, 2)}\n`,
      )
    } else {
      printHumanPlan(plan, steps, discovered.base)
    }
    process.exit(0)
  }

  process.exit(runSteps(steps, root, { check: parsed.check }))
}
