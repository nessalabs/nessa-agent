#!/usr/bin/env node
import { readFileSync } from "node:fs"
import path from "node:path"
import { pathToFileURL } from "node:url"

import {
  changedPaths,
  gitOutput,
  PNPM_SCRIPT_TOKEN,
  readStdin,
  runScripts,
} from "./diff-plan-support.mjs"
import { inertPath } from "./documentation-only.mjs"
import { productAreas } from "./product-protocol/areas.mjs"
import { SDK_CRATES } from "./sdk-crates.mjs"

export function parseCheckScript(script) {
  if (typeof script !== "string" || script.length === 0) return null
  const commands = []
  for (const part of script.split("&&")) {
    const trimmed = part.trim()
    if (!trimmed.startsWith("pnpm ")) return null
    const name = trimmed.slice("pnpm ".length)
    if (!PNPM_SCRIPT_TOKEN.test(name)) return null
    commands.push(name)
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
      "crates/nessa-gateway-messages/",
      "crates/nessa-gateway-simulators/",
      "crates/nessa-gateway-services/",
      "crates/nessa-gateway-databases/",
      "crates/nessa-gateway-readers/",
      "crates/nessa-gateway-apis/",
      "crates/nessa-gateway-machines/",
      "crates/nessa-gateway-project-files/",
      "crates/nessa-gateway-project-tools/",
      "crates/nessa-gateway-chat-work/",
      "crates/nessa-gateway-sessions/",
      "crates/nessa-gateway-timers/",
      "crates/nessa-gateway-definitions/",
      "crates/nessa-alarms/",
      "crates/nessa-view-timers/",
      "crates/nessa-view-timers-store/",
      "crates/nessa-gateway-work/",
      "crates/nessa-gateway-desk/",
      "crates/nessa-bookmarks-core/",
      "crates/nessa-definitions-core/",
      "crates/nessa-services-core/",
      "crates/nessa-databases-core/",
      "crates/nessa-databases-talk/",
      "crates/nessa-databases/",
      "crates/nessa-folder-reader/",
      "crates/nessa-apis-core/",
      "crates/nessa-apis-talk/",
      "crates/nessa-apis/",
      "crates/nessa-found-servers-talk/",
      "crates/nessa-found-servers/",
      "crates/nessa-services/",
      "crates/nessa-services-host/",
      "crates/nessa-bookmarks/",
      "crates/nessa-bookmarks-store/",
      "crates/nessa-reminders-core/",
      "crates/nessa-reminders/",
      "crates/nessa-reminders-store/",
      "crates/nessa-definitions/",
      "crates/nessa-definitions-store/",
      "crates/nessa-definitions-folders/",
      "crates/nessa-chat-definitions/",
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
      "crates/nessa-sync-client/",
      "crates/nessa-device-client/",
    ],
    commands: ["server:fmt:check", "server:clippy", "server:test"],
  },
  {
    prefixes: [
      "crates/nessa-local-storage/",
      "crates/nessa-auth-ports/",
      "crates/nessa-auth-pairing/",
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
    paths = (await readStdin(process.stdin)).split("\n")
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
