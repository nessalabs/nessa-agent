import { randomUUID } from "node:crypto"
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { turnEnded } from "../../../../scripts/mcp-test-server/evidence.mjs"
import { CannotRun, log } from "../lib/cli.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"
import { startLocalSandboxHost } from "../lib/local-sandbox-host.mjs"
import { startSandboxGateway } from "../lib/sandbox-gateway.mjs"
import { explain } from "../lib/stress-shared.mjs"

export const plan = {
  knob: "sandboxLifecycles",
  default: 1,
  what: "a team chat's sandbox on the local-process provider: create twice, stop and start, snapshot, restore to the next generation, a crashed runner, destroy, and a retired key refused; then the same moves through a gateway: a settled turn parks its slot and leaves no agent process, Stop in the window ends a running turn and its processes, and after the gateway is killed and started again the next turn resumes the agent's session in the same generation with the workspace kept",
  after: 350,
  needs: ["sandboxHost"],
  make: (knobs) =>
    Array.from({ length: knobs.sandboxLifecycles }, (_, slot) => ({
      kind: "sandboxLifecycle",
      slot,
    })),
}

const DEPLOYMENT = "stress"

function conversation(slot) {
  return `5b0c0000-0000-4000-8000-${String(slot).padStart(12, "0")}`
}

async function settles(host, fields, wanted) {
  let last
  await waitFor(async () => {
    last = (await host.call("state", fields)).ok
    return wanted.includes(last)
  }, 15_000)
  return last
}

const appears = (path) => waitFor(() => existsSync(path), 15_000)

const INSTANCE = "sandbox-lifecycle"
const MARKER = "kept-across-restart.txt"

function sessionsReady(logText) {
  return logText
    .split("\n")
    .filter((line) => line.includes("agent protocol ready"))
    .map((line) => ({
      restored: /\brestored=true\b/.test(line),
      session: /session_id="([^"]+)"/.exec(line)?.[1] ?? null,
    }))
}

async function throughTheGateway(run, step, say) {
  let stack
  try {
    stack = await startSandboxGateway(run, {
      name: "sandboxLifecycle",
      instance: INSTANCE,
    })
  } catch (error) {
    if (error instanceof CannotRun) throw error
    say(`the sandbox gateway did not start: ${explain(error)}`)
    return
  }
  try {
    const conversationId = await stack.begin(step, " before a park", { say })
    if (!conversationId) return
    const awake = await stack.sandbox(
      conversationId,
      (sandbox) => sandbox?.state === "awake",
    )
    const first = awake?.generation
    const workspace = stack.workspace(first)
    const [folder] = stack.instanceFolders(first)
    if (!workspace || !folder) {
      say(`generation ${first} has no workspace under ${stack.sandboxes}`)
      return
    }
    const parked = async (label) => {
      const ended = await waitFor(
        async () =>
          (await stack.client.conversation.read(conversationId)).lease?.state === "ended",
        15_000,
      )
      if (!ended) say(`${label} the slot was not parked`)
      const quiet = await waitFor(() => stack.agentProcesses(first).length === 0, 15_000)
      if (!quiet)
        say(
          `${label} these processes still ran in the sandbox: ${stack.agentProcesses(first).join(", ")}`,
        )
    }
    await parked("after the first turn")

    const text = `${STRESS.wait} lifecycle stop ${step.slot}`
    if (!(await stack.type(conversationId, text)))
      say("the window's composer kept the message to stop after Send")
    const ran = await waitFor(
      async () =>
        (await stack.client.conversation.read(conversationId)).messages.some(
          (each) => each.userText === text && each.status === "running",
        ) && stack.agentProcesses(first).length > 0,
      60_000,
    )
    if (!ran) {
      say("the turn to stop never ran with a process in the sandbox")
      return
    }
    await stack.stop(conversationId)
    let stopped
    await waitFor(async () => {
      const view = await stack.client.conversation.read(conversationId)
      stopped = view.messages.find((each) => each.userText === text)
      return stopped && turnEnded(stopped.status)
    }, 30_000)
    if (!stopped || !turnEnded(stopped.status) || stopped.status === "completed")
      say(`Stop left the turn ${stopped?.status ?? "missing"}`)
    await parked("after Stop")
    const afterStop = (await stack.client.conversation.read(conversationId)).sandbox
    if (afterStop?.state !== "awake" || afterStop.generation !== first)
      say(`Stop left the sandbox ${JSON.stringify(afterStop)}`)

    const kept = `written before the restart ${randomUUID()}`
    writeFileSync(join(workspace, MARKER), kept, { mode: 0o666 })
    const runners = stack.liveRunners()
    const before = sessionsReady(stack.gateway.log())
    await stack.restart("SIGKILL")
    await stack.turn(conversationId, step, " after a restart", { say })
    const resumed = await stack.sandbox(
      conversationId,
      (sandbox) => sandbox?.state === "awake",
    )
    if (resumed?.generation !== first)
      say(
        `after the restart the sandbox is ${JSON.stringify(resumed)}, not generation ${first} awake`,
      )
    const still = stack.liveRunners()
    if (runners.length !== 1 || still.length !== 1 || still[0] !== runners[0])
      say(
        `the runner ${runners.join(", ")} did not carry over the restart: now ${still.join(", ") || "none"}`,
      )
    const opened = sessionsReady(stack.gateway.log()).slice(before.length)
    const last = before.at(-1)
    if (
      opened.length !== 1 ||
      !opened[0].restored ||
      !last?.session ||
      opened[0].session !== last.session
    )
      say(
        `after the restart the agent opened ${JSON.stringify(opened)}, not the session ${last?.session} resumed`,
      )
    const found = existsSync(join(workspace, MARKER))
      ? readFileSync(join(workspace, MARKER), "utf8")
      : null
    if (found !== kept)
      say(`after the restart the workspace holds ${JSON.stringify(found)} for the file`)
    await parked("after the restart")
    log(
      `sandboxLifecycle: generation ${first} parked, stopped and resumed through the gateway`,
    )
  } catch (error) {
    say(`the gateway path failed: ${explain(error)}`)
  } finally {
    await stack.close()
  }
}

export default async function sandboxLifecycleStep(run, step, failures) {
  const say = (message) => failures.push(`sandboxLifecycle: ${message}`)
  await onTheProvider(run, step, say)
  await throughTheGateway(run, step, say)
}

async function onTheProvider(run, step, say) {
  const fixture = run?.fixtures?.sandboxHost
  const own = fixture ? null : await startLocalSandboxHost()
  const host = fixture ?? own
  const g1 = {
    conversation: conversation(step.slot),
    deployment: DEPLOYMENT,
    generation: 1,
  }
  const g2 = { ...g1, generation: 2 }
  try {
    const first = await host.call("create", g1)
    const again = await host.call("create", g1)
    const g1Name = first.ok?.name
    if (!first.ok || again.ok?.instance !== first.ok.instance)
      say(
        `a second create did not answer the same instance: ${JSON.stringify([first, again])}`,
      )
    if ((await settles(host, g1, ["running"])) !== "running") say("g1 never ran")
    const table = host.instances().find((entry) => entry.name === g1Name)
    if (!table?.alive)
      say(`g1's runner is not in the process table: ${JSON.stringify(table)}`)
    if (JSON.stringify(table?.labels ?? {}).includes("nsb1."))
      say("the bootstrap token was written into instance.json")

    if (!(await appears(join(table.folder, "fs", "ready"))))
      say("g1's runner never got ready")
    mkdirSync(table.workspace, { recursive: true })
    writeFileSync(join(table.workspace, "work.txt"), "turn one")

    await host.call("stop", g1)
    if (!["stopped"].includes(await settles(host, g1, ["stopped"])))
      say("g1's stop never settled")
    await host.call("start", g1)
    if ((await settles(host, g1, ["running"])) !== "running")
      say("g1 did not start again")
    if (!existsSync(join(table.workspace, "work.txt"))) say("a start lost g1's disk")

    const shot = await host.call("snapshot", g1)
    if (!shot.ok) say(`snapshot failed: ${shot.error}`)
    const restored = await host.call("restore", { ...g2, snapshot: shot.ok })
    if (!restored.ok) say(`restore failed: ${restored.error}`)
    const g2Name = restored.ok?.name
    await host.call("stop", g1)
    await settles(host, g1, ["stopped"])
    if ((await host.call("state", g2)).ok !== "running") say("stopping g1 touched g2")
    const g2Table = host.instances().find((entry) => entry.name === g2Name)
    const restoredFile = join(g2Table?.workspace ?? "", "work.txt")
    if (
      !(await appears(restoredFile)) ||
      readFileSync(restoredFile, "utf8") !== "turn one"
    )
      say("g2 does not hold the snapshotted work")

    host.crash(g2Name)
    if ((await settles(host, g2, ["stopped"])) !== "stopped")
      say("a crashed runner did not read as stopped")
    const listed = await host.call("list", { conversation: g1.conversation })
    if (!listed.ok?.some((entry) => entry.name === g2Name))
      say("the crashed instance is not listed for the sweep")
    await host.call("start", g2)
    if ((await settles(host, g2, ["running"])) !== "running")
      say("g2 did not start after its crash")

    for (const fields of [g1, g2]) {
      const destroyed = await host.call("destroy", fields)
      if (destroyed.ok !== "Confirmed")
        say(`destroy answered ${JSON.stringify(destroyed)}`)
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
    if (own) {
      const left = await own.close()
      if (left.length) say(`runners outlived the host: ${left.join(", ")}`)
    }
  }
}
