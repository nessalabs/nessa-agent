import { connectClient, waitFor } from "../lib/gateway-stack.mjs"
import { css } from "../lib/selectors.mjs"
import { join } from "node:path"
import { readFileSync } from "node:fs"
import {
  INSTANCE,
  atRest,
  closeSettings,
  openLinkedDevices,
  switchLinking,
} from "../lib/stress-shared.mjs"
import replyStep from "./reply.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "tunnels",
  default: 1,
  what: "times the web tunnel is turned on in Settings, kept across a gateway restart with the same cloudflared, and turned off",
  shuffled: 470,
}

/**
 * tunnel: native linking and then the web tunnel are turned on in
 * Settings, each restarting the gateway, which starts a
 * stand-in cloudflared (NESSA_TUNNEL_PROGRAM) and shows its
 * address once ready; the gateway is stopped and started
 * again and takes the same cloudflared back, at the same
 * address; turning the tunnel off ends the cloudflared, and
 * linking is turned off again. No worker dials through it:
 * every gateway runs only its own agents (ADR 1417)
 */
export default async function tunnelStep(run, step, failures) {
  const directory = tunnelDirectory(run)
  const on = await run.exclusive(async () => {
    await openLinkedDevices(run.page)
    if (!(await switchLinking(run, true, failures))) return false
    if (!(await switchTunnel(run, true, failures))) return false
    await closeSettings(run.page)
    return true
  })
  // Its own function, so a check that ends it early still turns it off.
  const throughTunnel = async () => {
    const { address } = await run.client.pairing.tunnel()
    const kept = keptTunnel(directory)
    if (!address || !kept) {
      failures.push(`the ready tunnel is at ${address} with ${JSON.stringify(kept)} kept`)
      return
    }
    // The gateway stops and starts again; cloudflared does not.
    await run.exclusive(() =>
      run.restartConsole.during(run.opened, async () => {
        const before = failures.length
        const old = run.client
        run.restarts += 1
        await run.stack.gateway.restart("SIGTERM")
        old.close()
        run.client = await connectClient(run.stack.gateway, INSTANCE, "panel")
        const again = await waitFor(async () => {
          const read = await run.client.pairing.tunnel()
          return read.status === "ready" ? read : null
        }, 60_000)
        if (again?.address !== address)
          failures.push(
            `after a restart the tunnel is at ${again?.address}, not ${address}`,
          )
        const after = keptTunnel(directory)
        if (after?.pid !== kept.pid || !alive(kept.pid))
          failures.push(
            `the restarted gateway did not take cloudflared ${kept.pid} back: ${JSON.stringify(after)}`,
          )
        if (!(await run.restartConsole.readable(10_000)))
          failures.push(
            "the window did not regain a readable session after tunnel restart",
          )
        return failures.length === before
      }),
    )
    if (failures.length) return
    // Every gateway runs only its own agents now (ADR 1417): no paired
    // worker dials in, and what the tunnel admits — a paired phone's
    // product session, nothing else — is held by the listener's own
    // tests. Here the kept tunnel is the news, read at rest.
    if (failures.length === 0) failures.push(...(await atRest(run, [run.main.id])))
  }
  // Off again, whatever happened: the tunnel's program ends with it.
  // A throw from the check still turns the tunnel off first: left on, the
  // gateway would start a new program after the kill below, and nothing
  // here would know of it.
  let thrown = null
  try {
    if (on) await throughTunnel()
  } catch (error) {
    thrown = error
  }
  let kept = null
  try {
    kept = keptTunnel(directory)
    await run.exclusive(async () => {
      await openLinkedDevices(run.page)
      const tunnelOn =
        (await run.page
          .locator(css.tunnel)
          .getAttribute("data-tunnel-enabled")
          .catch(() => null)) === "true"
      if (tunnelOn && (await switchTunnel(run, false, failures)) && kept) {
        const gone = await waitFor(async () => !alive(kept.pid), 15_000)
        if (!gone) failures.push(`cloudflared ${kept.pid} outlived the tunnel turned off`)
      }
      if (
        (await run.page.locator(css.linked).getAttribute("data-linked")) === "on" &&
        (await switchLinking(run, false, failures))
      )
        await closeSettings(run.page)
    })
  } finally {
    // Nothing the step started outlives it: its own process group, so
    // the gateway's end never reaches it.
    const left = keptTunnel(directory) ?? kept
    if (left && alive(left.pid)) {
      failures.push(`cloudflared ${left.pid} was still running at the step's end`)
      try {
        process.kill(-left.pid, "SIGKILL")
      } catch {
        // Gone in the meantime.
      }
    }
  }
  if (thrown) throw thrown
  if (failures.length === 0) await replyStep(run, step, failures)
}

/** The gateway's `<namespace>/tunnel`: the kept record and the program's log. */
function tunnelDirectory(run) {
  return join(run.stack.gateway.directory, "ci", "instances", INSTANCE, "tunnel")
}

/** The cloudflared shepherd keeps for the tunnel, as `{ pid }` from its record; `null` without one. */
function keptTunnel(directory) {
  try {
    const record = JSON.parse(
      readFileSync(join(directory, "kept", "cloudflared.json"), "utf8"),
    )
    return Number.isInteger(record.os_pid) ? { pid: record.os_pid } : null
  } catch {
    return null
  }
}

function alive(pid) {
  try {
    process.kill(pid, 0)
    return true
  } catch (error) {
    return error.code === "EPERM"
  }
}

/**
 * Turns the web tunnel `enabled` with its switch on the Linked devices tab,
 * already open with linking on. The gateway saves the change and starts
 * itself again in the same process; the window comes back showing the
 * tunnel ready, or off. Resolves whether all of that held. Called with
 * nothing else in flight (`run.exclusive`).
 */
async function switchTunnel(run, enabled, failures) {
  const gateway = run.stack.gateway
  const pid = gateway.server.pid
  const want = enabled ? "ready" : "off"
  let held = false
  await run.restartConsole.during(run.opened, async () => {
    const before = failures.length
    const old = run.client
    run.restarts += 1
    if (enabled && (await run.page.locator(css.tunnelMore).count()) > 0) {
      await run.page.locator(css.tunnelMore).click()
    }
    await run.page.locator(css.tunnelSwitch).click()
    const shown = await waitFor(async () => {
      if (!enabled && (await run.page.locator(css.tunnelMore).count()) > 0) {
        return true
      }
      const group = run.page.locator(css.tunnel)
      return (
        (await group.getAttribute("data-tunnel-enabled")) === String(enabled) &&
        (await group.getAttribute("data-tunnel-status")) === want
      )
    }, 60_000)
    if (!shown) failures.push(`the window did not come back with the tunnel ${want}`)
    else if (enabled && (await run.page.locator(css.tunnelAddress).count()) !== 1)
      failures.push("the ready tunnel's address is not shown")
    old.close()
    run.client = await connectClient(gateway, INSTANCE, "panel")
    const read = await run.client.pairing.tunnel()
    if (read.enabled !== enabled || read.status !== want)
      failures.push(`the gateway answers the tunnel ${JSON.stringify(read)}`)
    if (gateway.server.pid !== pid || gateway.server.exitCode !== null)
      failures.push("the gateway did not start again in the same process")
    held = failures.length === before
    return held
  })
  return held
}
