import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { setTimeout as sleep } from "node:timers/promises"
import { startLocalSandboxHost } from "../lib/local-sandbox-host.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "sandboxLifecycles",
  default: 1,
  what: "a team chat's sandbox on the local-process provider: create twice, stop and start, snapshot, restore to the next generation, a crashed runner, destroy, and a retired key refused",
  after: 350,
  make: (knobs) =>
    Array.from({ length: knobs.sandboxLifecycles }, (_, slot) => ({
      kind: "sandboxLifecycle",
      slot,
    })),
}

const DEPLOYMENT = "stress"

/** A conversation UUID per slot, so two slots never share a sandbox. */
function conversation(slot) {
  return `5b0c0000-0000-4000-8000-${String(slot).padStart(12, "0")}`
}

async function settles(host, fields, wanted, ms = 15_000) {
  const end = Date.now() + ms
  let last
  while (Date.now() < end) {
    last = (await host.call("state", fields)).ok
    if (wanted.includes(last)) return last
    await sleep(100)
  }
  return last
}

async function appears(path, ms = 15_000) {
  const end = Date.now() + ms
  while (Date.now() < end) {
    if (existsSync(path)) return true
    await sleep(100)
  }
  return false
}

/**
 * sandboxLifecycle (P2-6b, the provider half; P2-6e adds the gateway's): the
 * local-process provider keeps its contract with real runner processes. A
 * second create answers the same instance; a stop settles at rest and a start
 * brings the same disk back; a snapshot restored into the next generation
 * holds the work, and the old generation's stop leaves the new one running;
 * a crashed runner reads as stopped and starts again; destroy retires the key,
 * so a create of it is refused; no runner outlives the host.
 */
export default async function sandboxLifecycleStep(run, step, failures) {
  const say = (message) => failures.push(`sandboxLifecycle: ${message}`)
  const host = run?.fixtures?.sandboxHost ?? (await startLocalSandboxHost())
  const owned = !run?.fixtures?.sandboxHost
  const g1 = { conversation: conversation(step.slot), deployment: DEPLOYMENT, generation: 1 }
  const g2 = { ...g1, generation: 2 }
  const name = (fields) =>
    `sbx-${fields.conversation}-5a5a5a5a-g${fields.generation}`
  try {
    const first = await host.call("create", g1)
    const again = await host.call("create", g1)
    if (!first.ok || again.ok?.instance !== first.ok.instance)
      say(`a second create did not answer the same instance: ${JSON.stringify([first, again])}`)
    if ((await settles(host, g1, ["running"])) !== "running") say("g1 never ran")
    const table = host.instances().find((entry) => entry.name === name(g1))
    if (!table?.alive) say(`g1's runner is not in the process table: ${JSON.stringify(table)}`)
    if (JSON.stringify(table?.labels ?? {}).includes("nsb1."))
      say("the bootstrap token was written into instance.json")

    // The turn's work, written on g1's disk.
    if (!(await appears(join(table.folder, "fs", "ready")))) say("g1's runner never got ready")
    mkdirSync(table.workspace, { recursive: true })
    writeFileSync(join(table.workspace, "work.txt"), "turn one")

    await host.call("stop", g1)
    if (!["stopped"].includes(await settles(host, g1, ["stopped"]))) say("g1's stop never settled")
    await host.call("start", g1)
    if ((await settles(host, g1, ["running"])) !== "running") say("g1 did not start again")
    if (!existsSync(join(table.workspace, "work.txt"))) say("a start lost g1's disk")

    const shot = await host.call("snapshot", g1)
    if (!shot.ok) say(`snapshot failed: ${shot.error}`)
    const restored = await host.call("restore", { ...g2, snapshot: shot.ok })
    if (!restored.ok) say(`restore failed: ${restored.error}`)
    await host.call("stop", g1)
    await settles(host, g1, ["stopped"])
    if ((await host.call("state", g2)).ok !== "running") say("stopping g1 touched g2")
    const g2Table = host.instances().find((entry) => entry.name === name(g2))
    const restoredFile = join(g2Table?.workspace ?? "", "work.txt")
    if (!(await appears(restoredFile)) || readFileSync(restoredFile, "utf8") !== "turn one")
      say("g2 does not hold the snapshotted work")

    host.crash(name(g2))
    if ((await settles(host, g2, ["stopped"])) !== "stopped") say("a crashed runner did not read as stopped")
    const listed = await host.call("list", { conversation: g1.conversation })
    if (!listed.ok?.some((entry) => entry.name === name(g2)))
      say("the crashed instance is not listed for the sweep")
    await host.call("start", g2)
    if ((await settles(host, g2, ["running"])) !== "running") say("g2 did not start after its crash")

    for (const fields of [g1, g2]) {
      const destroyed = await host.call("destroy", fields)
      if (destroyed.ok !== "Confirmed") say(`destroy answered ${JSON.stringify(destroyed)}`)
    }
    const retired = await host.call("create", g1)
    if (retired.error !== "refused:KeyRetired")
      say(`a destroyed key was not refused: ${JSON.stringify(retired)}`)
    const left = await host.call("listDeployment", { deployment: DEPLOYMENT })
    if ((left.ok ?? []).some((entry) => entry.name.startsWith(`sbx-${g1.conversation}`)))
      say(`destroyed instances are still listed: ${JSON.stringify(left.ok)}`)
    await host.call("deleteSnapshot", { snapshot: shot.ok })
  } catch (error) {
    say(error.message)
  } finally {
    if (owned) {
      const left = await host.close()
      if (left.length) say(`runners outlived the host: ${left.join(", ")}`)
    }
  }
}
