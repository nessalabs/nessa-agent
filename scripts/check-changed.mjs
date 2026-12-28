#!/usr/bin/env node
import { spawnSync } from "node:child_process"
import { readFileSync } from "node:fs"
import path from "node:path"
import { pathToFileURL } from "node:url"

import { inertPath } from "./documentation-only.mjs"
import { productAreas } from "./product-protocol/areas.mjs"
import { SDK_CRATES } from "./sdk-crates.mjs"

const PNPM_SCRIPT = /^pnpm ([A-Za-z0-9:_-]+)$/

export function parseCheckScript(script) {
  if (typeof script !== "string" || script.length === 0) return null
  const commands = []
  for (const part of script.split("&&")) {
    const match = part.trim().match(PNPM_SCRIPT)
    if (!match) return null
    commands.push(match[1])
  }
  return commands.length > 0 ? commands : null
}

const ORDER = parseCheckScript(
  JSON.parse(readFileSync(new URL("../package.json", import.meta.url), "utf8")).scripts
    .check,
)
if (!ORDER) throw new Error("package.json scripts.check is not a chain of pnpm scripts")

const GROUPS = [
  {
    prefixes: ["src/", "packages/", "verification/"],
    exact: [
      "eslint.config.js",
      "prettier.config.js",
      ".prettierignore",
      "vitest.config.ts",
      "tsconfig.json",
      "typedoc.client.json",
      "docs/generated/client-api.json",
    ],
    commands: ["frontend:check"],
  },
  {
    prefixes: ["scripts/agents/"],
    commands: ["agents:check"],
  },
  {
    prefixes: [
      "crates/nessa-server/",
      "crates/nessa-gateway/",
      "crates/nessa-gateway-frame-core/",
      "crates/nessa-gateway-frame/",
      "crates/nessa-gateway-cloud/",
      "crates/nessa-gateway-people/",
      "crates/nessa-gateway-live/",
      "crates/nessa-gateway-simulators/",
      "crates/nessa-gateway-machines/",
      "crates/nessa-gateway-sessions/",
      "crates/nessa-gateway-work/",
      "crates/nessa-gateway-desk/",
      "crates/nessa-gateway-follows/",
      "crates/nessa-github/",
      "crates/nessa-github-access/",
      "crates/nessa-github-https/",
      "crates/nessa-github-provider/",
      "crates/nessa-keychain/",
      "crates/nessa-conversation/",
      "crates/nessa-conversation-local/",
      "crates/nessa-conversation-stores/",
      "crates/nessa-protocol/",
      "crates/nessa-product-values/",
      "crates/nessa-product-codecs/",
      ...productAreas.map((area) => `crates/nessa-contract-${area}/`),
      "crates/nessa-session-view/",
      "crates/nessa-projection/",
      "crates/nessa-types/",
      "crates/nessa-client-core/",
      "crates/nessa-device-client/",
    ],
    commands: ["server:fmt:check", "server:clippy", "server:test"],
  },
  {
    prefixes: [
      "crates/nessa-local-storage/",
      "crates/nessa-auth-ports/",
      "crates/nessa-auth/",
      "crates/nessa-auth-adapters/",
    ],
    commands: ["auth:fmt:check", "auth:clippy", "auth:test"],
  },
  {
    prefixes: SDK_CRATES.map((name) => `crates/${name}/`),
    commands: ["sdk:check"],
  },
  { prefixes: ["crates/nessa-mcp/"], commands: ["mcp:check"] },
  { prefixes: ["crates/nessa-data/"], commands: ["database:check"] },
  { prefixes: ["crates/nessa-images/"], commands: ["images:check"] },
]

function full(reason) {
  return { tier: "full", commands: ["check"], reason }
}

function owns(changed, group) {
  return (
    group.exact?.includes(changed) ||
    group.prefixes?.some((item) => changed.startsWith(item))
  )
}

function normalizeCliPath(input) {
  if (input.includes("\n") || input.includes("\r") || input.includes("\0")) return null
  const normalized = path.posix.normalize(input.replaceAll("\\", "/"))
  if (
    normalized.length === 0 ||
    normalized === "." ||
    normalized === ".." ||
    normalized.startsWith("../") ||
    normalized.startsWith("/")
  )
    return null
  return normalized
}

export function orderCommands(selected, order = ORDER) {
  const commands = order.filter((command) => selected.has(command))
  if (commands.length !== selected.size) return null
  return commands
}

export function plan(paths, { git = false } = {}) {
  const changed = []
  let unknown
  for (const raw of paths) {
    const input = git ? raw : raw.trim()
    if (input.length === 0) continue
    const name = git ? input : normalizeCliPath(input)
    if (name === null) {
      unknown ??= JSON.stringify(input)
      continue
    }
    changed.push(name)
  }
  const substantive = changed.filter((path) => !inertPath(path))
  if (substantive.length === 0 && unknown === undefined) {
    if (changed.length === 0) return full("an empty file list is not a narrowed check")
    return {
      tier: "docs",
      commands: [],
      reason: "every path is Markdown; local compile checks cannot see them",
    }
  }
  const selected = new Set()
  for (const path of substantive) {
    const commands = GROUPS.find((group) => owns(path, group))?.commands
    if (commands === undefined || (git && /[\\\r\n]/.test(path))) {
      unknown ??= JSON.stringify(path)
    }
    for (const command of commands ?? []) selected.add(command)
  }
  if (unknown !== undefined) return full(`no narrow check owns ${unknown}`)
  const commands = orderCommands(selected)
  if (commands === null)
    return full("the narrow plan dropped a script; running the full local check")
  return {
    tier: "narrow",
    commands,
    reason:
      "narrowed to the package scripts that own these paths; required CI still runs every job",
  }
}

const BUILD_BRANCHES = "refs/remotes/origin/build"

export function gitBase(git) {
  const mergeBase = (branch) => git(["merge-base", "HEAD", branch])?.trim() || null
  const onBuildBranch = git(["symbolic-ref", "HEAD"])?.startsWith("refs/heads/build/")
  const builds = onBuildBranch
    ? ""
    : (git(["for-each-ref", "--format=%(refname)", BUILD_BRANCHES]) ?? "")
  const own = (base) => Number(git(["rev-list", "--count", `${base}..HEAD`]) ?? Infinity)
  const bases = [
    mergeBase("origin/main") ?? mergeBase("main"),
    ...builds.split("\n").filter(Boolean).map(mergeBase),
  ].filter((base) => base !== null)
  return bases.reduce(
    (nearest, base) => (nearest !== null && own(nearest) <= own(base) ? nearest : base),
    null,
  )
}

export function changedPaths(git, base = gitBase(git)) {
  if (!base) return []
  const diff = git(["diff", "--name-only", "--no-renames", "-z", base])
  const untracked = git(["ls-files", "--others", "--exclude-standard", "-z"])
  if (diff === null || untracked === null) return []
  return [...new Set([...diff.split("\0"), ...untracked.split("\0")].filter(Boolean))]
}

export function gitOutput(args) {
  const result = spawnSync("git", args, { encoding: "utf8" })
  if (result.status !== 0) return null
  return result.stdout
}

async function readStdin(stream) {
  let text = ""
  stream.setEncoding("utf8")
  for await (const chunk of stream) text += chunk
  return text.split("\n")
}

export function pnpmInvocation(command, platform = process.platform) {
  if (!PNPM_SCRIPT.test(`pnpm ${command}`)) {
    throw new Error(`pnpm script name is not one token: ${command}`)
  }
  if (platform === "win32") {
    return {
      file: process.env.comspec || process.env.ComSpec || "cmd.exe",
      args: ["/d", "/s", "/c", `"pnpm ${command}"`],
      options: { stdio: "inherit", windowsVerbatimArguments: true },
    }
  }
  return { file: "pnpm", args: [command], options: { stdio: "inherit" } }
}

export function runScripts(commands, spawn = spawnSync, platform = process.platform) {
  for (const command of commands) {
    const launch = pnpmInvocation(command, platform)
    const result = spawn(launch.file, launch.args, launch.options)
    if (result.error) throw result.error
    if ((result.status ?? 1) !== 0) return result.status ?? 1
  }
  return 0
}

const invoked = process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href
if (invoked) {
  const argv = process.argv.slice(2)
  const planOnly = argv[0] === "--plan"
  const options = planOnly ? argv.slice(1) : argv
  const supplied = options
  const rest = supplied[0] === "--" ? supplied.slice(1) : supplied
  let paths
  let git = false
  if (rest[0] === "--git") {
    if (rest.length !== 1) throw new Error("--git cannot be combined with paths")
    paths = changedPaths(gitOutput)
    git = true
  } else if (supplied[0] === "--") {
    paths = rest
  } else if (rest.length > 0) {
    paths = rest
  } else if (!process.stdin.isTTY) {
    paths = await readStdin(process.stdin)
  } else {
    paths = changedPaths(gitOutput)
    git = true
  }
  const result = plan(paths, { git })
  if (planOnly) {
    process.stdout.write(`${JSON.stringify(result)}\n`)
  } else {
    process.stderr.write(`${result.reason}\n`)
    if (result.commands.length > 0) process.exitCode = runScripts(result.commands)
  }
}
