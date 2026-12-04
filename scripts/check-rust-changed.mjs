#!/usr/bin/env node
/**
 * `rustfmt` and clippy for the workspace crates a branch changes, and nothing
 * that depends on them.
 *
 * Clippy compiles in check mode, without code generation or linking, so on a
 * checkout that has built before it costs seconds to a couple of minutes; the
 * tests, and the crates downstream of a change, are CI's. The desktop host
 * (`src-tauri`) is linted only where WebKitGTK is installed, the same
 * condition `scripts/check-desktop.mjs` asks.
 */
import { spawnSync } from "node:child_process"
import { existsSync, readFileSync } from "node:fs"
import { pathToFileURL } from "node:url"

import { changedPaths, gitBase, gitOutput } from "./check-changed.mjs"

const HOST = "src-tauri"

/** The member directory a path belongs to: `crates/<name>` or `src-tauri`. */
export function memberDirectory(path) {
  if (path.startsWith(`${HOST}/`)) return HOST
  const match = path.match(/^(crates\/[^/]+)\//)
  return match ? match[1] : null
}

/** The package name a member's `Cargo.toml` declares. */
export function packageName(manifest) {
  const section = manifest.split(/^\[/m).find((part) => part.startsWith("package]"))
  return section?.match(/^name\s*=\s*"([^"]+)"/m)?.[1] ?? null
}

/**
 * The cargo commands for the changed members that still exist. `hostLints`
 * says whether this machine can compile the desktop host.
 */
export function rustCommands(paths, { read, hostLints }) {
  const directories = [...new Set(paths.map(memberDirectory).filter(Boolean))].sort()
  const packages = directories
    .map((directory) => ({ directory, manifest: read(`${directory}/Cargo.toml`) }))
    .filter(({ manifest }) => manifest !== null)
    .map(({ directory, manifest }) => ({ directory, name: packageName(manifest) }))
    .filter(({ name }) => name !== null)
  if (packages.length === 0) return []
  const all = packages.flatMap(({ name }) => ["-p", name])
  const commands = [["fmt", ...all, "--", "--check"]]
  const crates = packages.filter(({ directory }) => directory !== HOST)
  if (crates.length > 0) {
    commands.push([
      "clippy",
      ...crates.flatMap(({ name }) => ["-p", name]),
      "--all-targets",
      "--",
      "-D",
      "warnings",
    ])
  }
  const host = packages.find(({ directory }) => directory === HOST)
  if (host && hostLints) {
    commands.push([
      "clippy",
      "-p",
      host.name,
      "--no-default-features",
      "--all-targets",
      "--",
      "-D",
      "warnings",
    ])
  }
  return commands
}

function canBuildTheHost() {
  if (process.platform !== "linux") return true
  const found = spawnSync("pkg-config", ["--exists", "webkit2gtk-4.1"])
  return !found.error && found.status === 0
}

const invoked = process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href
if (invoked) {
  const commands = rustCommands(changedPaths(gitOutput, gitBase(gitOutput)), {
    read: (file) => (existsSync(file) ? readFileSync(file, "utf8") : null),
    hostLints: canBuildTheHost(),
  })
  for (const args of commands) {
    process.stderr.write(`cargo ${args.join(" ")}\n`)
    const result = spawnSync("cargo", args, { stdio: "inherit" })
    if (result.error) throw result.error
    if (result.status !== 0) {
      process.exitCode = result.status ?? 1
      break
    }
  }
}
