#!/usr/bin/env node
/**
 * Run the local checks that own the paths in a change, or the full local check.
 *
 * Required CI is not this script. `local-auth.yml` still runs every job unless
 * `scripts/documentation-only.mjs` says the change is Markdown. A narrow plan
 * here is only for a person or an agent waiting on a checkout. An empty list,
 * an unknown path, or a path this table does not own runs `pnpm check`.
 *
 * Markdown is inert only by asking `inertPath` in `documentation-only.mjs`.
 * That function is the owner of the extension rule.
 *
 *   git diff --name-only --no-renames base...head | node scripts/check-changed.mjs --plan
 *   node scripts/check-changed.mjs --plan src/panel/ui/app.tsx
 *   node scripts/check-changed.mjs --plan --git
 *   node scripts/check-changed.mjs --plan --push --git
 *   pnpm check:changed
 *
 * `--plan` prints one JSON object on stdout and runs nothing. Without it, the
 * plan is a line on stderr and the selected scripts inherit stdout. An empty
 * pipe is an empty list, which runs `pnpm check`. Paths are the arguments,
 * with or without `--`. A terminal with no arguments reads the git diff.
 * `--git` explicitly discovers changes even with non-interactive stdin; it
 * cannot be combined with paths. An empty pipe without it still runs the full check.
 */
import { spawnSync } from "node:child_process"
import { readFileSync } from "node:fs"
import path from "node:path"
import { pathToFileURL } from "node:url"
import { isDeepStrictEqual } from "node:util"

import { filesystemTestsFor } from "./check-frontend-inputs.mjs"
import { inertPath } from "./documentation-only.mjs"
import { productOutputs, protocolOutputs } from "./product-protocol/outputs.mjs"

/** One `pnpm <script>` token. The Windows command line is built from this alphabet. */
const PNPM_SCRIPT = /^pnpm ([A-Za-z0-9:_-]+)$/

/**
 * The `pnpm check` chain, in its order. `package.json` owns that sequence.
 * A union of groups keeps it. A crate-only change does not run the scripts
 * ahead of it.
 */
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
      "crates/nessa-conversation/",
      "crates/nessa-protocol/",
      "crates/nessa-projection/",
      "crates/nessa-types/",
      "crates/nessa-client-core/",
      "crates/nessa-device-client/",
    ],
    commands: ["server:fmt:check", "server:clippy", "server:test"],
  },
  {
    prefixes: ["crates/nessa-local-storage/", "crates/nessa-auth/"],
    commands: ["auth:fmt:check", "auth:clippy", "auth:test"],
  },
  { prefixes: ["crates/nessa-sdk/"], commands: ["sdk:check"] },
  { prefixes: ["crates/nessa-mcp/"], commands: ["mcp:check"] },
  { prefixes: ["crates/nessa-local-database/"], commands: ["database:check"] },
  { prefixes: ["crates/nessa-images/"], commands: ["images:check"] },
]

const PUSH_HOOK_FILES = [
  ".githooks/pre-push",
  "scripts/check-changed.mjs",
  "scripts/check-changed.test.mjs",
  "scripts/check-frontend-changed.mjs",
  "scripts/check-frontend-changed.test.mjs",
  "scripts/check-frontend-inputs.mjs",
  "scripts/documentation-only.mjs",
  "scripts/documentation-only.test.mjs",
  "scripts/install-git-hooks.mjs",
  "scripts/pre-push.mjs",
  "scripts/pre-push.test.mjs",
  "scripts/desktop/ci-harness.test.mjs",
]
const CLOUD_INPUTS = {
  prefixes: ["scripts/cloud/", "scripts/cloud-startup."],
  exact: ["scripts/desktop/install-linux-build-deps.sh", "scripts/ensure-nessa-ui.mjs"],
}
const UI_TOOLING_FILES = [
  "scripts/ensure-nessa-ui.mjs",
  "scripts/ensure-nessa-ui.test.mjs",
  "scripts/nessa-ui-paths.mjs",
  "scripts/nessa-ui-paths.test.mjs",
]
const PROTOCOL_TOOLING_FILES = [
  "scripts/check-product-protocol.mjs",
  "scripts/check-protocol.mjs",
  "scripts/generate-product-protocol.mjs",
  "scripts/generate-protocol-types.mjs",
  "scripts/product-protocol/outputs.mjs",
  "scripts/product-protocol/protocol-generation.test.mjs",
]

const PUSH_GROUPS = [
  {
    prefixes: CLOUD_INPUTS.prefixes,
    exact: [
      ...PUSH_HOOK_FILES,
      ...CLOUD_INPUTS.exact,
      ...UI_TOOLING_FILES,
      ...PROTOCOL_TOOLING_FILES,
      ".github/workflows/local-auth.yml",
    ],
    commands: ["frontend:changed"],
  },
  {
    prefixes: ["scripts/eslint/"],
    exact: ["eslint.config.js"],
    commands: ["frontend:changed", "lint", "lint:rules"],
  },
  {
    exact: ["prettier.config.js", ".prettierignore"],
    commands: ["frontend:changed", "format:check"],
  },
  {
    exact: ["tsconfig.json", "vite.config.ts", "vitest.config.ts"],
    commands: ["frontend:changed", "typecheck", "test"],
  },
  {
    exact: ["typedoc.client.json", "docs/generated/client-api.json"],
    commands: ["frontend:changed", "client:docs:check"],
  },
  {
    prefixes: ["verification/desktop/fixtures/"],
    commands: ["frontend:changed", "typecheck"],
  },
  {
    prefixes: ["verification/desktop/"],
    commands: ["frontend:changed"],
  },
  {
    prefixes: ["packages/github-webhooks/"],
    commands: ["frontend:changed"],
  },
  {
    prefixes: ["packages/nessa-client/"],
    commands: ["frontend:changed", "client:typecheck", "typecheck"],
  },
  {
    prefixes: ["src/", "verification/conversation/"],
    commands: ["frontend:changed", "typecheck"],
  },
  {
    prefixes: ["packages/", "verification/"],
    commands: ["frontend:changed"],
  },
]

const PUSH_OWNERS = [
  {
    prefixes: [".github/workflows/", ".github/harnesses/local-auth/"],
    exact: [
      "package.json",
      ...PUSH_HOOK_FILES,
      "scripts/desktop/check-linux-linger.sh",
      "scripts/desktop/check-systemd-user-service.sh",
      "scripts/desktop/check-windows-task-scheduler.ps1",
      "scripts/desktop/install-linux-build-deps.sh",
      "scripts/desktop/release-assets.mjs",
      ...PROTOCOL_TOOLING_FILES,
      "src-tauri/tauri.conf.json",
    ],
    commands: ["scripts:push:test"],
  },
  {
    ...CLOUD_INPUTS,
    commands: ["scripts:cloud:test"],
  },
  {
    exact: [
      ...UI_TOOLING_FILES,
      "scripts/nessa-ui-paths.d.mts",
      "scripts/write-nessa-ui-paths.mjs",
      "nessa-ui-revision",
      "tsconfig.json",
    ],
    commands: ["scripts:ui-tooling:test"],
  },
  {
    prefixes: [
      "verification/desktop/",
      "src/desktop/",
      "packages/nessa-client/",
      "crates/nessa-sdk/data/",
      "crates/nessa-conversation/src/infrastructure/schema_upgrades/",
      "scripts/conversation-smoke/",
      "scripts/mcp-test-server/",
      "scripts/subagent-contracts/",
    ],
    exact: [
      "crates/nessa-conversation/src/infrastructure/schema.sql",
      "src/host/startup-timing.json",
    ],
    commands: ["verify:desktop:test"],
  },
  {
    exact: [
      ...Object.values(protocolOutputs).map(({ path }) => path),
      ...Object.values(productOutputs),
      ...PROTOCOL_TOOLING_FILES,
    ],
    commands: ["protocol:check"],
  },
  {
    prefixes: ["packages/github-webhooks/"],
    commands: ["test:github-webhooks"],
  },
]

const PUSH_ORDER = ORDER.flatMap((command) =>
  command === "frontend:check"
    ? [
        "frontend:changed",
        "format:check",
        "lint",
        "lint:rules",
        "scripts:push:test",
        "scripts:cloud:test",
        "scripts:ui-tooling:test",
        "verify:desktop:test",
        "protocol:check",
        "client:docs:check",
        "client:typecheck",
        "typecheck",
        "test",
        "test:github-webhooks",
      ]
    : [command],
)

const PUSH_MANIFEST_SCRIPTS = [
  "frontend:changed",
  ...PUSH_OWNERS.flatMap((owner) => owner.commands),
]

export function pushManifestChanges(before, after) {
  if (before === null) return null
  const previous = JSON.parse(before)
  const next = JSON.parse(after)
  const commands = PUSH_MANIFEST_SCRIPTS.filter(
    (script) => !isDeepStrictEqual(previous.scripts?.[script], next.scripts?.[script]),
  )
  for (const manifest of [previous, next]) {
    if (!manifest.scripts) continue
    for (const script of PUSH_MANIFEST_SCRIPTS) delete manifest.scripts[script]
  }
  return { commands, narrow: commands.length > 0 && isDeepStrictEqual(previous, next) }
}

function full(reason, required = new Set()) {
  const direct = orderCommands(required, PUSH_ORDER)
  if (!direct) throw new Error("A direct push check has no declared order")
  return { tier: "full", commands: [...direct, "check"], reason }
}

function owns(changed, group) {
  return (
    group.exact?.includes(changed) ||
    group.prefixes?.some((item) => changed.startsWith(item))
  )
}

/**
 * Git paths are slash-separated. A `--` argument is not, so collapse `.` and
 * `..` before the prefix table sees them. A path that still leaves the
 * repository is unowned.
 */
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

/** Selected scripts in `order`, or null when one of them is not in that list. */
export function orderCommands(selected, order = ORDER) {
  const commands = order.filter((command) => selected.has(command))
  if (commands.length !== selected.size) return null
  return commands
}

/**
 * @param {string[]} paths
 * @returns {{ tier: "docs" | "narrow" | "full", commands: string[], reason: string }}
 */
export function plan(paths, { push = false, git = false, manifest = null } = {}) {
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
  const required = new Set(push ? manifest?.commands : undefined)
  const groups = push ? [...PUSH_GROUPS, ...GROUPS] : GROUPS
  for (const path of substantive) {
    if (push) {
      for (const owner of PUSH_OWNERS) {
        if (owns(path, owner)) for (const command of owner.commands) required.add(command)
      }
    }
    const commands =
      push && manifest?.narrow && path === "package.json"
        ? ["frontend:changed"]
        : groups.find((group) => owns(path, group))?.commands
    if (commands === undefined || (git && /[\\\r\n]/.test(path))) {
      unknown ??= JSON.stringify(path)
    }
    for (const command of commands ?? []) selected.add(command)
  }
  if (unknown !== undefined) return full(`no narrow check owns ${unknown}`, required)
  for (const command of required) selected.add(command)
  if (push && filesystemTestsFor(substantive).length > 0) selected.add("frontend:changed")
  const commands = orderCommands(selected, push ? PUSH_ORDER : ORDER)
  if (commands === null)
    return full(
      "the narrow plan dropped a script; running the full local check",
      required,
    )
  return {
    tier: "narrow",
    commands,
    reason:
      "narrowed to the package scripts that own these paths; required CI still runs every job",
  }
}

export function gitBase(git) {
  const bases = ["origin/main", "main"]
  for (const candidate of bases) {
    const found = git(["merge-base", "HEAD", candidate])?.trim()
    if (found) return found
  }
  return null
}

/** Working tree against merge-base with origin/main, plus untracked files. */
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

/**
 * How to start one package script.
 *
 * On Windows, pnpm is a `.cmd` shim. `spawnSync` without a command interpreter
 * does not launch that file, so this path uses `cmd.exe` the way Node's
 * `shell` option does: `/d /s /c` and one quoted command. Other platforms
 * spawn `pnpm` directly. The script name has to match `PNPM_SCRIPT`, which is
 * the same token `parseCheckScript` accepts, so the command line has no shell
 * metacharacters.
 */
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
  const push = options[0] === "--push"
  const supplied = push ? options.slice(1) : options
  const rest = supplied[0] === "--" ? supplied.slice(1) : supplied
  if (push && (rest.length !== 1 || rest[0] !== "--git"))
    throw new Error("--push requires --git")
  let paths
  let git = false
  let manifest = null
  if (rest[0] === "--git") {
    if (rest.length !== 1) throw new Error("--git cannot be combined with paths")
    const base = gitBase(gitOutput)
    paths = changedPaths(gitOutput, base)
    git = true
    if (push && paths.includes("package.json")) {
      manifest = pushManifestChanges(
        gitOutput(["show", `${base}:package.json`]),
        readFileSync("package.json", "utf8"),
      )
    }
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
  const result = plan(paths, { push, git, manifest })
  if (planOnly) {
    process.stdout.write(`${JSON.stringify(result)}\n`)
  } else {
    process.stderr.write(`${result.reason}\n`)
    if (result.commands.length > 0) process.exitCode = runScripts(result.commands)
  }
}
