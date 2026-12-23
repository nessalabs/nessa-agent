#!/usr/bin/env node
import { spawnSync } from "node:child_process"
import { existsSync, readFileSync, readdirSync } from "node:fs"
import { join } from "node:path"
import { fileURLToPath, pathToFileURL } from "node:url"

import { SDK_CRATES } from "./sdk-crates.mjs"

const ROOT = fileURLToPath(new URL("..", import.meta.url))

const elsewhere = (tests, why) => Object.freeze({ tests, why })
const nowhere = (why) => Object.freeze({ tests: null, why })

export const NOT_SHARED = Object.freeze({
  "nessa-agent-credentials": elsewhere(
    "local-auth.yml",
    "Pure and small: linted and tested before the long build, on Linux only.",
  ),
  "nessa-agent-launch": elsewhere(
    "agent-launch.yml",
    "Tested beside the pinned agents, in a workflow of its own.",
  ),
  "nessa-app": elsewhere(
    "release.yml",
    "The desktop app needs system libraries and its own features. Elsewhere it is compiled, and only its updater key test runs.",
  ),
  "nessa-app-package": elsewhere("local-auth.yml", "Checked with all its features on."),
  "nessa-aws": elsewhere("local-auth.yml", "Once on Linux, in a step of its own."),
  "nessa-aws-setup": elsewhere("local-auth.yml", "Once on Linux, in a step of its own."),
  "nessa-cognito-aws": elsewhere(
    "local-auth.yml",
    "Once on Linux, in a step of its own.",
  ),
  "nessa-deployment": elsewhere("local-auth.yml", "Once on Linux, in a step of its own."),
  "nessa-enterprise": elsewhere(
    "local-auth.yml",
    "Its store tests need the Postgres service of their job.",
  ),
  "nessa-eval-control": elsewhere(
    "local-auth.yml",
    "Its tests need eval features that would unify into every shared crate.",
  ),
  "nessa-gateway-endpoint": elsewhere(
    "local-auth.yml",
    "Answers differ on each system, so its own step runs before the shared ones.",
  ),
  "nessa-images": elsewhere("local-auth.yml", "Once on Linux, in a step of its own."),
  "nessa-kms-aws": elsewhere("local-auth.yml", "Once on Linux, in a step of its own."),
  "nessa-local-database": elsewhere(
    "local-auth.yml",
    "Answers differ on each system, so its own step runs before the shared ones.",
  ),
  "nessa-mcp": elsewhere("local-auth.yml", "Once on Linux, in a step of its own."),
  "nessa-policy-table": elsewhere(
    "local-auth.yml",
    "Once on Linux, in a step of its own.",
  ),
  "nessa-postgres": elsewhere("store-contract.yml", "Its tests need a Postgres service."),
  "nessa-sandbox": elsewhere("local-auth.yml", "Once on Linux, in a step of its own."),
  "nessa-sandbox-runner": elsewhere(
    "sandbox-image.yml",
    "Its tests need root inside the sandbox image.",
  ),
  "nessa-secrets": elsewhere("local-auth.yml", "Once on Linux, in a step of its own."),
  "nessa-sql": elsewhere(
    "local-auth.yml",
    "Its tests need eval features that would unify into every shared crate.",
  ),
  "nessa-apps-core": nowhere("Only compiled, as a dependency of nessa-server."),
  "nessa-browser-contracts": nowhere("Only compiled, as a dependency of nessa-server."),
  "nessa-browser-policy": nowhere("Only compiled, as a dependency of nessa-app."),
  "nessa-browser-policy-core": nowhere("Only compiled, as a dependency of nessa-app."),
  "nessa-changes": nowhere("Only compiled, as a dependency of nessa-server."),
  "nessa-desktop-notices": nowhere("Only compiled, as a dependency of nessa-app."),
  "nessa-github-provider": nowhere("Only compiled, as a dependency of nessa-server."),
  "nessa-host-pattern": nowhere("Only compiled, as a dependency of nessa-app."),
  "nessa-model-egress": nowhere("Only compiled, as a dependency of nessa-server."),
  "nessa-placement": nowhere("Only compiled, as a dependency of nessa-postgres."),
  "nessa-terminal-helper": nowhere("A program with no tests of its own."),
})

const AUTH_CRATES = ["nessa-local-storage", "nessa-auth"]

export function workspaceMembers(root = ROOT) {
  const manifest = readFileSync(join(root, "Cargo.toml"), "utf8")
  const table =
    manifest.match(/^\[workspace\]\s*$([\s\S]*?)(?=^\[|(?![\s\S]))/m)?.[1] ?? ""
  if (/^\s*exclude\s*=/m.test(table))
    throw new Error("rust-packages.mjs does not read `exclude` in the root Cargo.toml")
  const listed = table.match(/^\s*members\s*=\s*\[([\s\S]*?)\]/m)
  if (!listed) throw new Error("the root Cargo.toml has no workspace members")
  const entries = [...listed[1].matchAll(/"([^"]+)"/g)].map((item) => item[1])
  return entries.flatMap((entry) => folders(root, entry)).sort()
}

function folders(root, entry) {
  const parent = entry.match(/^([^*?[]+)\/\*$/)?.[1]
  if (parent)
    return readdirSync(join(root, parent))
      .map((name) => `${parent}/${name}`)
      .filter((dir) => existsSync(join(root, dir, "Cargo.toml")))
  if (/[*?[]/.test(entry))
    throw new Error(`rust-packages.mjs reads "folder/*" members only, not "${entry}"`)
  return [entry.replace(/\/+$/, "")]
}

export function workspacePackages(root = ROOT) {
  return workspaceMembers(root).map((dir) => {
    const manifest = readFileSync(join(root, dir, "Cargo.toml"), "utf8")
    const name = manifest.match(/^\[package\][^[]*?^\s*name\s*=\s*"([^"]+)"/ms)?.[1]
    if (!name) throw new Error(`${dir}/Cargo.toml has no package name`)
    return name
  })
}

export function packageGroups(packages) {
  const tested = packages.filter((name) => !Object.hasOwn(NOT_SHARED, name)).sort()
  const own = new Set([...AUTH_CRATES, ...SDK_CRATES])
  return {
    tested,
    auth: [...AUTH_CRATES],
    sdk: [...SDK_CRATES],
    server: tested.filter((name) => !own.has(name)),
  }
}

export function packageArguments(names) {
  return names.map((name) => `-p ${name}`).join(" ")
}

export function withPackages(command, names) {
  if (command.filter((word) => word === "CRATES").length !== 1)
    throw new Error("the command must hold the word CRATES once")
  return command.flatMap((word) =>
    word === "CRATES" ? names.flatMap((name) => ["-p", name]) : [word],
  )
}

function main([group, ...command]) {
  const groups = packageGroups(workspacePackages())
  if (!group || !Object.hasOwn(groups, group))
    throw new Error(
      `usage: rust-packages.mjs ${Object.keys(groups).join("|")} [command]
Prints the group as -p arguments, or runs the command with CRATES replaced by them.`,
    )
  if (command.length === 0) {
    process.stdout.write(`${packageArguments(groups[group])}\n`)
    return 0
  }
  const [program, ...args] = withPackages(command, groups[group])
  const ran = spawnSync(program === "node" ? process.execPath : program, args, {
    stdio: "inherit",
  })
  if (ran.error) throw ran.error
  return ran.status ?? 1
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    process.exitCode = main(process.argv.slice(2))
  } catch (error) {
    console.error(error.message)
    process.exitCode = 1
  }
}
