import { spawnSync } from "node:child_process"
import { existsSync } from "node:fs"
import { dirname, isAbsolute, join, resolve } from "node:path"
import { fileURLToPath } from "node:url"

import { cargoTargetDirectory } from "../../cargo-target.mjs"

const DEFAULT_TIMEOUT_MS = 30_000
const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../../..")

function executableSuffix() {
  return process.platform === "win32" ? ".exe" : ""
}

export function resolveCargoExampleBinary({
  root = REPO_ROOT,
  example,
  profile = "debug",
  targetDir,
  resolveTargetDir = cargoTargetDirectory,
}) {
  const rawTarget = targetDir !== undefined ? targetDir : resolveTargetDir(root)
  const baseTarget = rawTarget
    ? isAbsolute(rawTarget)
      ? rawTarget
      : resolve(root, rawTarget)
    : join(root, "target")
  return join(baseTarget, profile, "examples", `${example}${executableSuffix()}`)
}

function formatStderr(stderr) {
  const trimmed = typeof stderr === "string" ? stderr.trim() : ""
  return trimmed.length > 0 ? `: ${trimmed}` : ""
}

function formatRequestLabel(request) {
  if (!request || typeof request !== "object") return "unknown"
  if (request.op === "step" && typeof request.action === "string") {
    return `step(${request.action})`
  }
  return typeof request.op === "string" ? request.op : "unknown"
}

function parseResponses(stdout, requests) {
  const rawLines = typeof stdout === "string" ? stdout.split(/\r?\n/) : []
  const lines = rawLines.filter((line) => line.trim().length > 0)
  if (lines.length < requests.length) {
    throw new Error(
      `Rust replay driver returned ${lines.length} response line(s) for ${requests.length} request(s)`,
    )
  }
  if (lines.length > requests.length + 1) {
    throw new Error(
      `Rust replay driver returned ${lines.length} response line(s) for ${requests.length} request(s)`,
    )
  }
  const observations = []
  for (let i = 0; i < lines.length; i += 1) {
    let parsed
    try {
      parsed = JSON.parse(lines[i])
    } catch (error) {
      const reason = error instanceof Error ? error.message : String(error)
      throw new Error(
        `Rust replay driver emitted invalid JSON on line ${i + 1}: ${reason}`,
      )
    }
    if (parsed === null || typeof parsed !== "object" || Array.isArray(parsed)) {
      throw new Error(`Rust replay driver emitted non-object JSON on line ${i + 1}`)
    }
    if (i < requests.length) {
      if (parsed.ok !== true) {
        const message =
          typeof parsed.error === "string" && parsed.error.length > 0
            ? parsed.error
            : "driver returned ok: false"
        throw new Error(
          `Rust replay driver rejected ${formatRequestLabel(requests[i])}: ${message}`,
        )
      }
      if (!Object.hasOwn(parsed, "obs")) {
        throw new Error(
          `Rust replay driver response for ${formatRequestLabel(requests[i])} is missing "obs"`,
        )
      }
      observations.push(parsed.obs)
    } else if (Object.hasOwn(parsed, "ok") && parsed.ok !== true) {
      const message =
        typeof parsed.error === "string" && parsed.error.length > 0
          ? parsed.error
          : "driver failed on close"
      throw new Error(`Rust replay driver failed on close: ${message}`)
    }
  }
  return observations
}

function isFilePathCommand(command) {
  return command.includes("/") || command.includes("\\")
}

export function createRustBridge({
  command,
  args = [],
  cwd = REPO_ROOT,
  env,
  timeoutMs = DEFAULT_TIMEOUT_MS,
  build,
  autoBuild = false,
}) {
  const isLazyCommand = typeof command === "function"
  if (!isLazyCommand && (typeof command !== "string" || command.length === 0)) {
    throw new Error("createRustBridge requires a non-empty command")
  }

  let resolvedCommand = isLazyCommand ? null : command
  let builtOnce = false

  function resolveCommand() {
    if (resolvedCommand !== null) return resolvedCommand
    const next = command()
    if (typeof next !== "string" || next.length === 0) {
      throw new Error("createRustBridge requires a non-empty command")
    }
    resolvedCommand = next
    return resolvedCommand
  }

  function ensureBinary() {
    const binary = resolveCommand()
    if (!isFilePathCommand(binary) || existsSync(binary)) return binary
    const hint = build?.hint ? ` (build with: ${build.hint})` : ""
    if (!autoBuild || !build) {
      throw new Error(`Rust replay driver binary not found at ${binary}${hint}`)
    }
    if (builtOnce) {
      throw new Error(
        `Rust replay driver binary still missing at ${binary} after build${hint}`,
      )
    }
    builtOnce = true
    const buildResult = spawnSync(build.command, build.args ?? [], {
      cwd: build.cwd ?? cwd,
      env: env ? { ...process.env, ...env } : process.env,
      encoding: "utf8",
      timeout: build.timeoutMs ?? 120_000,
      maxBuffer: 16 * 1024 * 1024,
    })
    if (buildResult.error) {
      throw new Error(
        `Failed to build Rust replay driver${hint}: ${buildResult.error.message}`,
      )
    }
    if (buildResult.status !== 0) {
      throw new Error(
        `Rust replay driver build failed with exit code ${buildResult.status}${hint}${formatStderr(buildResult.stderr)}`,
      )
    }
    if (!existsSync(binary)) {
      throw new Error(
        `Rust replay driver build succeeded but binary was not found at ${binary}${hint}`,
      )
    }
    return binary
  }

  function run(requests) {
    if (!Array.isArray(requests) || requests.length === 0) {
      throw new Error("Rust replay bridge requires at least one request")
    }
    const binary = ensureBinary()
    const payload = `${[...requests, { op: "close" }]
      .map((entry) => JSON.stringify(entry))
      .join("\n")}\n`
    const result = spawnSync(binary, args, {
      cwd,
      env: env ? { ...process.env, ...env } : process.env,
      input: payload,
      encoding: "utf8",
      timeout: timeoutMs,
      maxBuffer: 16 * 1024 * 1024,
    })
    if (result.error) {
      const hint = build?.hint ? ` (build with: ${build.hint})` : ""
      if (result.error.code === "ENOENT") {
        throw new Error(`Rust replay driver not found: ${binary}${hint}`)
      }
      if (result.error.code === "ETIMEDOUT") {
        throw new Error(`Rust replay driver timed out after ${timeoutMs}ms: ${binary}`)
      }
      throw new Error(
        `Failed to spawn Rust replay driver (${binary}): ${result.error.message}`,
      )
    }
    if (result.signal) {
      throw new Error(
        `Rust replay driver crashed with signal ${result.signal}${formatStderr(result.stderr)}`,
      )
    }
    if (result.status !== 0) {
      throw new Error(
        `Rust replay driver exited with code ${result.status}${formatStderr(result.stderr)}`,
      )
    }
    return parseResponses(result.stdout, requests)
  }

  function init(state) {
    const request = { op: "init", state }
    const observations = run([request])
    return {
      history: [request],
      obs: observations[0],
    }
  }

  function step(impl, action, prev, next) {
    if (!impl || !Array.isArray(impl.history) || impl.history.length === 0) {
      throw new Error("Rust replay step requires an initialized bridge state")
    }
    const request = { op: "step", action, prev, next }
    const history = [...impl.history, request]
    const observations = run(history)
    return {
      action,
      state: {
        history,
        obs: observations[observations.length - 1],
      },
    }
  }

  function observe(impl) {
    if (!impl || typeof impl !== "object" || !Object.hasOwn(impl, "obs")) {
      throw new Error("Rust replay observe requires an initialized bridge state")
    }
    return impl.obs
  }

  return {
    get command() {
      return resolveCommand()
    },
    args,
    run,
    init,
    step,
    observe,
  }
}

export function createCargoExampleBridge({
  root = REPO_ROOT,
  packageName,
  example,
  profile = "debug",
  autoBuild = true,
  timeoutMs = DEFAULT_TIMEOUT_MS,
  targetDir,
  resolveTargetDir,
}) {
  let cachedBinary = null
  const resolveBinary = () => {
    if (cachedBinary === null) {
      cachedBinary = resolveCargoExampleBinary({
        root,
        example,
        profile,
        ...(targetDir !== undefined ? { targetDir } : {}),
        ...(resolveTargetDir !== undefined ? { resolveTargetDir } : {}),
      })
    }
    return cachedBinary
  }
  const cargoArgs = [
    "build",
    "--quiet",
    "-p",
    packageName,
    "--example",
    example,
    ...(profile === "release" ? ["--release"] : []),
  ]
  const hint = `cargo ${cargoArgs.join(" ")}`
  return createRustBridge({
    command: resolveBinary,
    cwd: root,
    timeoutMs,
    autoBuild,
    build: {
      command: "cargo",
      args: cargoArgs,
      cwd: root,
      hint,
    },
  })
}

export function createRustReplayAdapter({
  id,
  name,
  spec,
  config,
  sources,
  defaultSeed,
  defaultTraces,
  mustReplay,
  bridge,
  inferAction,
  expect,
  observe,
  negativeControls = [],
}) {
  const baseObserve = observe ?? ((impl) => bridge.observe(impl))
  return {
    id,
    name,
    spec,
    config,
    sources,
    defaultSeed,
    ...(defaultTraces !== undefined ? { defaultTraces } : {}),
    ...(mustReplay !== undefined ? { mustReplay } : {}),
    init: (tla) => bridge.init(tla),
    step: (prev, next, impl) => {
      const action = inferAction(prev, next)
      return bridge.step(impl, action, prev, next)
    },
    observe: baseObserve,
    expect,
    negativeControls,
  }
}
