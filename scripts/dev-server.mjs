#!/usr/bin/env node
import { execFileSync, spawnSync } from "node:child_process"
import { realpathSync } from "node:fs"
import { dirname, join, resolve } from "node:path"
import { fileURLToPath } from "node:url"

export const GHOSTTY_PREPARE_COMMAND = "scripts/terminal/ghostty.sh"

const rootDirectory = resolve(dirname(fileURLToPath(import.meta.url)), "..")

export function resolvePreparedGhostty(
  root,
  environment = process.env,
  platform = process.platform,
  probe = spawnSync,
) {
  if (platform === "win32") return { status: "unsupported" }

  const result = probe("bash", [join(root, GHOSTTY_PREPARE_COMMAND), "--check"], {
    cwd: root,
    env: environment,
    encoding: "utf8",
  })
  const source = result.stdout?.trim()
  if (result.status === 0 && source) return { status: "ready", source }
  return {
    status: "missing",
    reason:
      result.stderr?.trim() ||
      result.error?.message ||
      "Ghostty terminal library is not prepared for this checkout",
  }
}

export function formatGhosttyNotice(resolution) {
  return [
    `→ terminals disabled: ${resolution.reason}`,
    `  run ${GHOSTTY_PREPARE_COMMAND} to prepare Ghostty and enable terminals`,
  ].join("\n")
}

export function buildDevGateway({
  root = rootDirectory,
  environment = process.env,
  platform = process.platform,
  run = execFileSync,
  probe = spawnSync,
  report = (line) => process.stderr.write(`${line}\n`),
} = {}) {
  const resolution = resolvePreparedGhostty(root, environment, platform, probe)
  if (resolution.status === "ready") {
    report("→ building nessa-terminal-helper with Ghostty engine")
    run("cargo", ["build", "-p", "nessa-terminal-helper", "--features", "engine"], {
      cwd: root,
      stdio: "inherit",
      env: { ...environment, PTY_RUNTIME_GHOSTTY_SOURCE: resolution.source },
    })
    run(
      "cargo",
      ["build", "-p", "nessa-server", "--features", "nessa-server/terminals"],
      {
        cwd: root,
        stdio: "inherit",
        env: environment,
      },
    )
    return { terminals: true, resolution }
  }

  if (resolution.status === "missing") report(formatGhosttyNotice(resolution))
  run("cargo", ["build", "-p", "nessa-server"], {
    cwd: root,
    stdio: "inherit",
    env: environment,
  })
  return { terminals: false, resolution }
}

export function runDevGateway({
  root = rootDirectory,
  args = [],
  environment = process.env,
  platform = process.platform,
  run = execFileSync,
  spawn = spawnSync,
  probe = spawnSync,
  report = (line) => process.stderr.write(`${line}\n`),
} = {}) {
  const resolution = resolvePreparedGhostty(root, environment, platform, probe)
  const serverArgs = ["run", "-p", "nessa-server"]
  if (resolution.status === "ready") {
    run("cargo", ["build", "-p", "nessa-terminal-helper", "--features", "engine"], {
      cwd: root,
      stdio: "inherit",
      env: { ...environment, PTY_RUNTIME_GHOSTTY_SOURCE: resolution.source },
    })
    serverArgs.push("--features", "nessa-server/terminals")
  } else if (resolution.status === "missing") {
    report(formatGhosttyNotice(resolution))
  }

  serverArgs.push("--", "server", "--provision-local", ...args)
  const result = spawn("cargo", serverArgs, {
    cwd: root,
    stdio: "inherit",
    env: environment,
  })
  if (result.error) throw result.error
  if (result.signal) return 1
  return result.status ?? 1
}

const invoked =
  process.argv[1] &&
  realpathSync(process.argv[1]) === realpathSync(fileURLToPath(import.meta.url))
if (invoked) process.exit(runDevGateway({ args: process.argv.slice(2) }))
