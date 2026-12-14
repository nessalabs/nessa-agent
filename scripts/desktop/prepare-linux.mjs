// Build the Linux runtime resource the systemd gateway adapter stages and runs.
import { execFileSync, spawnSync } from "node:child_process"
import { resolve, join } from "node:path"
import { pathToFileURL } from "node:url"

import { NODE_VERSION, prepareBundledNode } from "./prepare-node.mjs"
import { assembleDesktopRuntime } from "./prepare-runtime.mjs"
import { hostTargetOfArch } from "./release-assets.mjs"
import { runtimeExecutables } from "./runtime-layout.mjs"

export const LINUX_RUNTIME_TARGET = "x86_64-unknown-linux-gnu"
const PROBE_TIMEOUT_MS = 5_000

function completedProbe(result, name) {
  if (result.error)
    throw new Error(`Could not execute runtime/${name}`, { cause: result.error })
  if (result.signal || typeof result.status !== "number")
    throw new Error(`runtime/${name} did not finish its bounded probe`)
  return result
}

function stagedName(executables, name) {
  if (!Array.isArray(executables) || !executables.includes(name))
    throw new Error(`runtime is missing ${name}`)
  return name
}

/** Verify the native entry points without starting a service. */
export function verifyLinuxRuntimeExecutables({ executables, out, probe = spawnSync }) {
  const options = { encoding: "utf8", timeout: PROBE_TIMEOUT_MS }
  const nodeName = stagedName(executables, "node")
  const node = completedProbe(
    probe(join(out, nodeName), ["--version"], options),
    nodeName,
  )
  if (node.status !== 0 || node.stdout.trim() !== `v${NODE_VERSION}`)
    throw new Error(`runtime/${nodeName} did not report v${NODE_VERSION}`)

  const gatewayName = stagedName(executables, "nessa")
  const gateway = completedProbe(
    probe(join(out, gatewayName), ["--help"], options),
    gatewayName,
  )
  if (gateway.status !== 0 || !gateway.stdout.startsWith("Nessa\n"))
    throw new Error(`runtime/${gatewayName} did not answer its help probe`)

  const mcpName = stagedName(executables, "nessa-mcp")
  const mcp = completedProbe(probe(join(out, mcpName), ["--help"], options), mcpName)
  if (mcp.status === 0 || !mcp.stderr.includes("expected --workspace PATH"))
    throw new Error(`runtime/${mcpName} did not answer its argument probe`)

  const helperName = stagedName(executables, "nessa-terminal-helper")
  const helper = completedProbe(probe(join(out, helperName), [], options), helperName)
  if (helper.status !== 2)
    throw new Error(
      `runtime/${helperName} did not answer its engine probe (exit ${helper.status})`,
    )
}

export function prepareLinuxRuntime({
  arch = process.arch,
  platform = process.platform,
  requestedTarget = process.env.TAURI_ENV_TARGET_TRIPLE,
  root = resolve(import.meta.dirname, "../.."),
  run = execFileSync,
  probe = spawnSync,
  prepareNode = prepareBundledNode,
  environment = process.env,
} = {}) {
  if (platform !== "linux")
    throw new Error("Bundled Linux runtime preparation requires Linux")
  const target = hostTargetOfArch(arch)
  if (!target) throw new Error("Bundled Linux runtime preparation requires x64 or arm64")
  if (requestedTarget && requestedTarget !== target)
    throw new Error(`Bundled Linux runtime preparation requires ${target}`)

  const out = join(root, "src-tauri/runtime")
  const executables = runtimeExecutables(platform)
  return assembleDesktopRuntime({
    root,
    out,
    executables,
    expectedHostTarget: target,
    requestedTarget,
    run,
    environment,
    prepareNode({ executable, out: runtime }) {
      return prepareNode({
        arch,
        cache: join(root, "target/desktop-downloads"),
        executable,
        out: runtime,
        platform,
      })
    },
    finalizeExecutables({ executables: names, out: runtime }) {
      verifyLinuxRuntimeExecutables({ executables: names, out: runtime, probe })
    },
  })
}

const invoked = process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href
if (invoked) prepareLinuxRuntime()
