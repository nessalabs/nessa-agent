/**
 * The stand-in cloud the stress check's `cloudbox` step makes Cloud Boxes
 * in (#1427): a directory the gateway is given as `NESSA_CLOUD_BOX_HOST`
 * (debug builds only), laid out as `LocalBoxHost` in
 * `crates/nessa-conversation/src/workspaces/infrastructure/local_box_host.rs`
 * reads it. Each box is a directory whose commands run on this machine, so
 * the box runs the real installer and bootstrap helper, a real second
 * gateway and the tunnel stand-in.
 */
import { execFileSync } from "node:child_process"
import { createHash } from "node:crypto"
import {
  chmodSync,
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  readlinkSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs"
import { join } from "node:path"
import { pathToFileURL } from "node:url"

import { repoRoot } from "../../../../scripts/mcp-test-server/local-gateway.mjs"

/** The stage every box's gateway runs in, as the check's own gateway does. */
const BOX_STAGE = "ci"

/**
 * Lay the stand-in cloud out in `directory`: a release new boxes install, as
 * a published one would be (a `.tar.zst` bundle holding this checkout's
 * `nessa`, and the tunnel stand-in, each named by its sha256). The gateway
 * puts the real helper and installer in each box. Returns its root, for
 * `NESSA_CLOUD_BOX_HOST`.
 */
export function prepareCloudBoxHost(directory, { cloudflared }) {
  const root = join(directory, "cloud-box-host")
  const runtime = join(root, "release", "runtime")
  mkdirSync(runtime, { recursive: true })
  symlinkSync(join(repoRoot, "target/debug/nessa"), join(runtime, "nessa"))
  const bundle = join(root, "release", "nessa-host.tar.zst")
  execFileSync("tar", ["--zstd", "-cf", bundle, "-C", runtime, "."])
  writeFileSync(
    join(root, "release.json"),
    JSON.stringify({
      version: "0.0.0-stress",
      bundleUrl: pathToFileURL(bundle).href,
      bundleSha256: sha256(bundle),
      cloudflaredUrl: pathToFileURL(cloudflared).href,
      cloudflaredSha256: sha256(cloudflared),
    }),
  )
  writeFileSync(join(root, "env"), `NESSA_STAGE=${BOX_STAGE}\n`)
  return root
}

function sha256(file) {
  return createHash("sha256").update(readFileSync(file)).digest("hex")
}

/**
 * What the image leaves in every new box's home: the box gateway's
 * `config.json`, running `agents` (an `agents` block as the check's own
 * gateway is configured, without its MCP servers), so the box keeps
 * conversations and serves terminals.
 */
export function seedBoxConfig(root, agents) {
  const namespace = join(root, "home", ".nessa-box", "gateway", BOX_STAGE)
  mkdirSync(namespace, { recursive: true, mode: 0o700 })
  for (const each of [
    join(root, "home", ".nessa-box"),
    join(root, "home", ".nessa-box", "gateway"),
    namespace,
  ])
    chmodSync(each, 0o700)
  const config = join(namespace, "config.json")
  writeFileSync(config, JSON.stringify({ agents: { ...agents, mcpServers: [] } }), {
    mode: 0o600,
  })
  chmodSync(config, 0o600)
}

/** The lines the stand-in logged: `create <vm>`, `create <vm> lost`, `connect`, `stop`, `remove`. */
export function boxEvents(root) {
  try {
    return readFileSync(join(root, "events.log"), "utf8").split("\n").filter(Boolean)
  } catch {
    return []
  }
}

/** The boxes that exist now, by their VM name (`box-<boxId>`). */
export function boxVms(root) {
  const vms = join(root, "vms")
  return existsSync(vms) ? readdirSync(vms) : []
}

/** Ask the stand-in to lose its next create's answer, after making the VM. */
export function loseNextCreate(root) {
  writeFileSync(join(root, "lose-next-create"), "")
}

/**
 * From now on the stand-in serves each box's gateway at an address of its
 * own, as Boat's hosted ports do: the box's gateway port, the same across
 * its sleeps and wakes.
 */
export function publishBoxes(root) {
  writeFileSync(join(root, "publishes"), "")
}

/**
 * From now on a stop answers at once and takes effect a few seconds later,
 * as a cloud's stop does: what a wake asked for meanwhile has to wait for.
 */
export function slowStops(root) {
  writeFileSync(join(root, "slow-stops"), "")
}

/** Stops take effect as they are asked for again. */
export function quickStops(root) {
  rmSync(join(root, "slow-stops"), { force: true })
}

/** Stop the stand-in cloud publishing ports, as a cloud without hosting would. */
export function stopPublishing(root) {
  rmSync(join(root, "publishes"), { force: true })
}

/** The loopback address the stand-in serves `vm`'s gateway at, once it publishes. */
export function publishedAddress(root, vm) {
  const env = readFileSync(join(root, "vms", vm, "box.env"), "utf8")
  const port = /^NESSA_PORT=(\d+)$/m.exec(env)?.[1]
  return port ? `ws://127.0.0.1:${port}` : null
}

/**
 * End the box's app tunnel, as a tunnel process that died or a box stopped
 * and started outside Nessa would: its address is gone, and the next one
 * the helper starts is a new one.
 */
export function endBoxTunnel(root, vm) {
  const file = join(root, "vms", vm, ".nessa-box", "app-tunnel.pid")
  let pid
  try {
    pid = Number(readFileSync(file, "utf8").trim())
  } catch {
    // No tunnel was started, or it already ended.
    return false
  }
  if (!Number.isInteger(pid) || pid <= 1) return false
  try {
    // It runs in a session of its own: end its whole group.
    process.kill(-pid, "SIGTERM")
    return true
  } catch {
    return false
  }
}

/** The desktop credential the box's gateway provisioned for itself. */
export function boxCredential(root, vm) {
  return readFileSync(
    join(
      root,
      "vms",
      vm,
      ".nessa-box",
      "gateway",
      BOX_STAGE,
      "auth",
      "surfaces",
      "nessa-panel.token",
    ),
    "utf8",
  ).trim()
}

/**
 * The tree the box's installer switched in (`versions/<version>-<sha8>`),
 * or null when nothing complete was.
 */
export function boxRuntime(root, vm) {
  const box = join(root, "vms", vm, ".nessa-box")
  try {
    return existsSync(join(box, "runtime", ".complete"))
      ? readlinkSync(join(box, "runtime"))
      : null
  } catch {
    return null
  }
}

/** Whether the box's gateway process the helper started is still running. */
export function boxGatewayRunning(root, vm) {
  try {
    const pid = Number(
      readFileSync(join(root, "vms", vm, ".nessa-box", "gateway.pid"), "utf8").trim(),
    )
    if (!Number.isInteger(pid) || pid <= 1) return false
    process.kill(pid, 0)
    return true
  } catch {
    return false
  }
}

/** End every process any box's helper started, as deleting the boxes would. */
export function endBoxes(root) {
  for (const vm of boxVms(root)) {
    const dir = join(root, "vms", vm, ".nessa-box")
    if (!existsSync(dir)) continue
    for (const name of readdirSync(dir).filter((each) => each.endsWith(".pid"))) {
      const pid = Number(readFileSync(join(dir, name), "utf8").trim())
      if (!Number.isInteger(pid) || pid <= 1) continue
      try {
        // Each runs in a session of its own: end its whole group.
        process.kill(-pid, "SIGTERM")
      } catch {
        // Already ended.
      }
    }
  }
}
