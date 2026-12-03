import { spawn, spawnSync } from "node:child_process"
import { existsSync, mkdirSync, mkdtempSync, rmSync } from "node:fs"
import { createServer } from "node:net"
import { tmpdir } from "node:os"
import { dirname, join, resolve } from "node:path"
import { setTimeout as sleep } from "node:timers/promises"
import { fileURLToPath } from "node:url"
import { fakeHosts, hostBundle, nessaHost } from "../../../host-service/fake-hosts.mjs"
import { CannotRun } from "../lib/cli.mjs"
import { closeSettings, openGateways } from "../lib/stress-shared.mjs"
import replyStep from "./reply.mjs"

const masterPattern = (sockets) => `/ssh( .*)? -M( .*)? -S ${sockets}/`

const root = resolve(dirname(fileURLToPath(import.meta.url)), "../../../..")
const HOLD = process.env.NESSA_SSH_HOLD ?? join(root, "target/debug/examples/hold")

export const plan = {
  knob: "remoteHosts",
  default: 1,
  what: "times `nessa host` adds a machine reached with ssh (a fake ssh running the real nessa under the host's own HOME) to the running gateway, updates it to a bundle that cannot start and sees it roll back with the gateway id kept, updates it to a good one; the window's Settings › Gateways › SSH hosts then shows it connected through the app's held forward (the real one, on the port remote.list keeps), loses it when its ssh master dies and has it back on the same port, and its row's Remove forgets it and lets the port go; then it is removed with --uninstall --purge, while remote.list never shows its credential, before the conversation goes on",
  after: 310,
}

export default async function remoteHostStep(run, step, failures) {
  const stack = run.stack.gateway
  await run.stack.vault.unlock()
  const scratch = mkdtempSync(join(tmpdir(), "nessa-stress-remote-"))
  const fakes = fakeHosts(scratch, { box: null })
  const home = join(scratch, "laptop")
  mkdirSync(home, { recursive: true, mode: 0o700 })
  const environment = {
    ...stack.environment,
    ...fakes.laptop,
    HOME: home,
    PATH: `${fakes.bin}:${process.env.PATH}`,
  }
  const host = (...args) =>
    nessaHost(stack.executable, environment, ...args, "--credential-file", stack.token)
  const listed = async () =>
    (await run.client.wire.request("remote.list", {})).items.filter(
      (item) => item.sshAlias === "box",
    )
  try {
    const added = host(
      "add",
      "box",
      "--bundle",
      hostBundle(scratch, stack.executable, "0.0.1"),
    )
    if (!added.receipt?.ok) {
      failures.push(`nessa host add box: ${JSON.stringify(added)}`)
      return
    }
    const gatewayId = added.receipt.gatewayId
    const rows = await listed()
    if (rows.length !== 1 || rows[0].gatewayId !== gatewayId)
      failures.push(`remote.list after add: ${JSON.stringify(rows)}`)
    if (JSON.stringify(rows).includes("credential"))
      failures.push("remote.list shows a credential")

    const broken = host(
      "update",
      "box",
      "--bundle",
      hostBundle(scratch, stack.executable, "0.0.2", { broken: true }),
    )
    if (broken.receipt?.refusal !== "health_failed_rolled_back")
      failures.push(`a broken update did not roll back: ${JSON.stringify(broken)}`)
    const serving = fakes.status("box")
    if (!serving?.serving || serving.current !== added.receipt.installed)
      failures.push(`after the rollback the host serves ${JSON.stringify(serving)}`)
    const kept = await listed()
    if (kept.length !== 1 || kept[0].buildVersion !== rows[0]?.buildVersion)
      failures.push(`the rollback changed the registration: ${JSON.stringify(kept)}`)

    const updated = host(
      "update",
      "box",
      "--bundle",
      hostBundle(scratch, stack.executable, "0.0.3"),
    )
    if (!updated.receipt?.ok || updated.receipt.gatewayId !== gatewayId)
      failures.push(`update to 0.0.3: ${JSON.stringify(updated)}`)
    if (fakes.status("box")?.current !== updated.receipt?.installed)
      failures.push("the host does not run 0.0.3 after the update")

    await windowHoldsBox(run, environment, gatewayId, failures)

    const removed = host("remove", "box", "--uninstall", "--purge")
    if (!removed.receipt?.ok)
      failures.push(`remove --uninstall --purge: ${JSON.stringify(removed)}`)
    if ((await listed()).length !== 0)
      failures.push("box is still registered after remove")
  } finally {
    fakes.stop()
    rmSync(scratch, { recursive: true, force: true })
  }
  await replyStep(run, step, failures)
}

function portHeld(port) {
  return new Promise((done) => {
    const probe = createServer()
    probe.once("error", () => done(true))
    probe.listen(port, "127.0.0.1", () => probe.close(() => done(false)))
  })
}

function hostRun(executable, environment, args) {
  return new Promise((done) => {
    const child = spawn(executable, ["host", ...args, "--json"], {
      env: environment,
      stdio: ["ignore", "pipe", "pipe"],
    })
    let out = ""
    child.stdout.on("data", (chunk) => (out += chunk))
    child.on("exit", () => {
      const last = out.trim().split("\n").at(-1) ?? ""
      try {
        done(JSON.parse(last))
      } catch {
        done({ refused: `nessa host ${args[0]} answered nothing` })
      }
    })
  })
}

async function windowHoldsBox(run, environment, gatewayId, failures) {
  if (!existsSync(HOLD))
    throw new CannotRun(
      `no hold example at ${HOLD}: cargo build -p nessa-ssh-forward --example hold`,
    )
  const page = run.page
  const stack = run.stack.gateway
  const [row] = (await run.client.wire.request("remote.list", {})).items.filter(
    (item) => item.gatewayId === gatewayId,
  )
  const sockets = mkdtempSync(join(tmpdir(), "nf-"))
  let child = null
  let view = null
  const views = []
  const report = (next) =>
    page
      .evaluate((wire) => window.__fakeHostEmit?.("ssh-forward-changed", wire), next)
      .catch(() => {})
  const wire = (line) => ({
    forward: line.forward,
    seq: line.seq,
    gatewayId: line.gatewayId,
    sshAlias: line.alias,
    port: line.port,
    phase: line.phase,
    generation: line.generation,
    fails: line.fails,
    detail: line.detail,
  })
  const startHolding = (host) => {
    child = spawn(
      HOLD,
      [
        "--ssh",
        environment.NESSA_SSH_PROGRAM,
        "--alias",
        host.sshAlias,
        "--gateway-id",
        host.gatewayId,
        "--port",
        String(host.localPort),
        "--dir",
        sockets,
      ],
      { env: environment, stdio: ["pipe", "pipe", "ignore"] },
    )
    let pending = ""
    child.stdout.on("data", (chunk) => {
      pending += chunk
      const lines = pending.split("\n")
      pending = lines.pop() ?? ""
      for (const text of lines)
        if (text.startsWith("{") && !text.includes('"removed":')) {
          view = wire(JSON.parse(text))
          views.push(view)
          void report(view)
        }
    })
  }
  const stopHolding = async () => {
    if (!child || child.exitCode !== null) return
    const ended = new Promise((done) => child.on("exit", done))
    child.stdin.end("remove\nexit\n")
    await ended
  }
  const host = async (command, args) => {
    if (command === "ssh_forwards_hold") {
      const held = args.hosts.find((each) => each.gatewayId === gatewayId)
      if (!held) {
        await stopHolding()
        return []
      }
      if (!child || child.exitCode !== null) startHolding(held)
      for (let i = 0; i < 50 && !view; i += 1) await sleep(100)
      return view ? [view] : []
    }
    if (command === "ssh_forward_retry") {
      child?.stdin.write("retry\n")
      return null
    }
    if (command === "ssh_host_run")
      return hostRun(stack.executable, environment, [
        args.action,
        ...(args.alias ? [args.alias] : []),
        "--credential-file",
        stack.token,
      ])
    return null
  }
  run.sshHost = host
  if (!run.sshHostExposed) {
    run.sshHostExposed = true
    await page.exposeFunction("__NESSA_SSH_HOST", (command, args) =>
      run.sshHost ? run.sshHost(command, args) : Promise.resolve(null),
    )
  }
  const box = page.locator('[data-ssh-host="box"]')
  const connected = box.locator('[data-ssh-host-action="open"]')
  try {
    await openGateways(page)
    try {
      await connected.waitFor({ timeout: 90_000 })
    } catch {
      failures.push(
        `the window never showed box connected through the forward: ${JSON.stringify({
          views: views.slice(-4),
          row: await box.textContent().catch(() => null),
        })}`,
      )
      return
    }
    if (view?.port !== row.localPort)
      failures.push(
        `the forward holds ${view?.port}, not the port remote.list keeps (${row.localPort})`,
      )
    const shown = await box.textContent()
    if (!/Connected/.test(shown ?? "")) failures.push(`box's row says ${shown}`)

    const generation = view.generation
    spawnSync("pkill", ["-f", masterPattern(sockets)])
    await connected.waitFor({ state: "detached", timeout: 30_000 }).catch(() => {
      failures.push("box's row stayed connected after its ssh master died")
    })
    try {
      await connected.waitFor({ timeout: 90_000 })
    } catch {
      failures.push(
        `box did not come back after its master died: ${JSON.stringify(views.slice(-4))}`,
      )
    }
    if (!(view && view.generation > generation && view.port === row.localPort))
      failures.push(
        `box came back as ${JSON.stringify(view)}, not a new master on the same port`,
      )
    const dropped = [
      "Connection closed before receiving a handshake response",
      "Error in connection establishment: net::ERR_SOCKET_NOT_CONNECTED",
    ].map(
      (cause) =>
        `WebSocket connection to 'ws://127.0.0.1:${row.localPort}/session' failed: ${cause}`,
    )
    run.opened.reclassifyHeld(
      (line) => dropped.some((text) => line.includes(text)),
      (line) => `box's master died, its forward closed the waiting socket: ${line}`,
    )

    const refused = []
    let released = Infinity
    const dialed = (socket) => {
      if (!socket.url().startsWith(`ws://127.0.0.1:${row.localPort}/`)) return
      const at = Date.now()
      socket.on("socketerror", (error) => refused.push({ at, error }))
      if (at > released)
        refused.push({ at, error: "dialed after the forward was let go" })
    }
    page.on("websocket", dialed)
    await box.locator('[data-ssh-host-action="remove"]').click()
    try {
      await box.waitFor({ state: "detached", timeout: 60_000 })
    } catch {
      failures.push(
        `box's row stayed after its Remove: ${await box.textContent().catch(() => "")}`,
      )
    }
    for (let i = 0; i < 50 && child?.exitCode === null; i += 1) await sleep(100)
    released = Date.now()
    if (child?.exitCode === null) failures.push("Remove left box's forward held")
    if (await portHeld(row.localPort)) failures.push("Remove left box's port held")
    const left = (await run.client.wire.request("remote.list", {})).items
    if (left.some((item) => item.gatewayId === gatewayId))
      failures.push("box is still registered after the row's Remove")
    await sleep(5000)
    page.off("websocket", dialed)
    if (refused.length > 0)
      failures.push(
        `the window's dials to box failed after its Remove: ${JSON.stringify(refused)}`,
      )
    const masters = spawnSync("pgrep", ["-f", masterPattern(sockets)], {
      encoding: "utf8",
    })
      .stdout.split("\n")
      .filter(Boolean)
    if (masters.length > 0) failures.push(`Remove left box's ssh master: ${masters}`)
  } finally {
    run.sshHost = null
    await stopHolding().catch(() => {})
    if (child?.exitCode === null) child.kill("SIGKILL")
    spawnSync("pkill", ["-f", masterPattern(sockets)])
    rmSync(sockets, { recursive: true, force: true })
    await closeSettings(page).catch(() => {})
  }
}
