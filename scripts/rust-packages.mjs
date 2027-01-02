#!/usr/bin/env node
import { spawn } from "node:child_process"
import { existsSync, readFileSync, readdirSync, statSync } from "node:fs"
import { constants } from "node:os"
import { join } from "node:path"
import { fileURLToPath, pathToFileURL } from "node:url"

import { SDK_CRATES } from "./sdk-crates.mjs"

const ROOT = fileURLToPath(new URL("..", import.meta.url))

const elsewhere = (tests, why) => Object.freeze({ tests, why })
const LINUX = "node scripts/rust-packages.mjs linux cargo test CRATES"
const onLinux = elsewhere(
  LINUX,
  "Its tests need nothing of their own; once on Linux is enough.",
)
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
    "scripts/check-desktop.mjs",
    "The desktop app needs system libraries and features of its own.",
  ),
  "nessa-app-package": elsewhere("local-auth.yml", "Checked with all its features on."),
  "nessa-aws": elsewhere(
    "local-auth.yml",
    "On Linux only: here, and with Postgres in store-contract.yml.",
  ),
  "nessa-aws-setup": elsewhere("local-auth.yml", "Once on Linux, in a step of its own."),
  "nessa-cognito-aws": elsewhere(
    "local-auth.yml",
    "Once on Linux, in a step of its own.",
  ),
  "nessa-compute": elsewhere("local-auth.yml", "Once on Linux, in a step of its own."),
  "nessa-messages": elsewhere("local-auth.yml", "Once on Linux, in a step of its own."),
  "nessa-messages-helper": elsewhere(
    "local-auth.yml",
    "On Linux and on a Mac, in steps of its own.",
  ),
  "nessa-messages-apple": elsewhere(
    "local-auth.yml",
    "Once on Linux, in a step of its own.",
  ),
  "nessa-messages-store": elsewhere(
    "local-auth.yml",
    "Once on Linux, in a step of its own.",
  ),
  "nessa-simulators": elsewhere("local-auth.yml", "Once on Linux, in a step of its own."),
  "nessa-simulators-apple": elsewhere(
    "local-auth.yml",
    "Once on Linux, in a step of its own.",
  ),
  "nessa-deployment": elsewhere(
    "local-auth.yml",
    "On Linux only: here, and with Postgres in store-contract.yml.",
  ),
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
  "nessa-kms-aws": elsewhere(
    "local-auth.yml",
    "On Linux only: here, and with Postgres in store-contract.yml.",
  ),
  "nessa-lambda-client": elsewhere(
    "local-auth.yml",
    "Once on Linux, in a step of its own.",
  ),
  "nessa-data": elsewhere(
    "local-auth.yml",
    "Answers differ on each system, so its own step runs before the shared ones. Its eval features would unify into every shared crate.",
  ),
  "nessa-browser-session-store": elsewhere(
    "store-contract.yml",
    "Its store tests need a Postgres service.",
  ),
  "nessa-machine-keys": elsewhere(
    "store-contract.yml",
    "Its store tests need a Postgres service.",
  ),
  "nessa-mcp": elsewhere("local-auth.yml", "In steps of its own, on Linux and macOS."),
  "nessa-policy-table": elsewhere(
    "local-auth.yml",
    "Once on Linux, in a step of its own.",
  ),
  "nessa-postgres": elsewhere("store-contract.yml", "Its tests need a Postgres service."),
  "nessa-sandbox": elsewhere("local-auth.yml", "Once on Linux, in a step of its own."),
  "nessa-sandbox-runner": onLinux,
  "nessa-secrets": elsewhere(
    "local-auth.yml",
    "On Linux only: here, and with Postgres in store-contract.yml.",
  ),
  "nessa-apps-core": onLinux,
  "nessa-browser-contracts": onLinux,
  "nessa-browser-desk": onLinux,
  "nessa-browser-policy": onLinux,
  "nessa-browser-policy-core": onLinux,
  "nessa-changes": onLinux,
  "nessa-changes-git": onLinux,
  "nessa-desktop-notices": onLinux,
  "nessa-guard-core": onLinux,
  "nessa-panel-watch-core": onLinux,
  "nessa-permission-grant-core": onLinux,
  "nessa-github-provider": onLinux,
  "nessa-host-pattern": onLinux,
  "nessa-model-egress": onLinux,
  "nessa-placement": onLinux,
  "nessa-workflows": onLinux,
  "nessa-workflows-core": onLinux,
  "nessa-workflows-keel": onLinux,
  "nessa-terminal-helper": nowhere("A program with no tests of its own."),
})

const AUTH_CRATES = [
  "nessa-local-storage",
  "nessa-auth-ports",
  "nessa-auth-pairing",
  "nessa-auth",
  "nessa-auth-adapters",
]

export function workspaceMembers(root = ROOT) {
  const manifest = readFileSync(join(root, "Cargo.toml"), "utf8")
  const table =
    manifest.match(/^\[workspace\]\s*$([\s\S]*?)(?=^\[|(?![\s\S]))/m)?.[1] ?? ""
  const members = listed(table, "members")
  if (members === null) throw new Error("the root Cargo.toml has no workspace members")
  if (members.length === 0)
    throw new Error("the workspace members must be plain strings in double quotes")
  const excluded = (listed(table, "exclude") ?? []).map((entry) =>
    entry.replace(/\/+$/, ""),
  )
  const both = excluded.find((entry) => members.includes(entry) || /[*?[]/.test(entry))
  if (both)
    throw new Error(`the workspace exclude must name other folders, not "${both}"`)
  return members
    .flatMap((entry) => folders(root, entry))
    .filter((dir) => !excluded.some((out) => `${dir}/`.startsWith(`${out}/`)))
    .sort()
}

function listed(table, key) {
  const list = table.match(new RegExp(`^\\s*${key}\\s*=\\s*\\[([\\s\\S]*?)\\]`, "m"))?.[1]
  if (list === undefined) return null
  if (/[^\s,]/.test(list.replace(/"[^"]+"/g, "")))
    throw new Error(`the workspace ${key} must be plain strings in double quotes`)
  return [...list.matchAll(/"([^"]+)"/g)].map((item) => item[1])
}

function folders(root, entry) {
  const parent = entry.match(/^([^*?[]+)\/\*$/)?.[1]
  if (parent)
    return readdirSync(join(root, parent))
      .map((name) => `${parent}/${name}`)
      .filter((dir) => statSync(join(root, dir)).isDirectory())
  if (/[*?[]/.test(entry))
    throw new Error(`rust-packages.mjs reads "folder/*" members only, not "${entry}"`)
  return [entry.replace(/\/+$/, "")]
}

export function workspacePackages(root = ROOT) {
  return workspaceMembers(root).map((dir) => {
    if (!existsSync(join(root, dir, "Cargo.toml")))
      throw new Error(`${dir} has no Cargo.toml: delete the folder if its crate is gone`)
    const manifest = readFileSync(join(root, dir, "Cargo.toml"), "utf8")
    const name = manifest.match(/^\[package\][^[]*?^\s*name\s*=\s*"([^"]+)"/ms)?.[1]
    if (!name) throw new Error(`${dir}/Cargo.toml has no package name`)
    return name
  })
}

const ownStep = (name) => (Object.hasOwn(NOT_SHARED, name) ? NOT_SHARED[name] : undefined)

export function packageGroups(packages) {
  const tested = packages.filter((name) => !Object.hasOwn(NOT_SHARED, name)).sort()
  const own = new Set([...AUTH_CRATES, ...SDK_CRATES])
  if (tested.length === 0) throw new Error("no crate is left for the shared steps")
  return {
    tested,
    auth: [...AUTH_CRATES],
    sdk: [...SDK_CRATES],
    linux: packages.filter((name) => ownStep(name)?.tests === LINUX).sort(),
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

function run(program, args) {
  const child = spawn(program, args, { stdio: "inherit" })
  for (const signal of ["SIGINT", "SIGTERM"]) process.on(signal, () => child.kill(signal))
  return new Promise((resolve, reject) => {
    child.on("error", reject)
    child.on("exit", (code, signal) => resolve(code ?? 128 + constants.signals[signal]))
  })
}

async function main([group, ...command]) {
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
  return run(program === "node" ? process.execPath : program, args)
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href)
  main(process.argv.slice(2)).then(
    (code) => {
      process.exitCode = code
    },
    (error) => {
      console.error(error.message)
      process.exitCode = 1
    },
  )
