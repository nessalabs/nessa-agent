import { randomUUID } from "node:crypto"
import { existsSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { CannotRun, log } from "../lib/cli.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"
import { CELL, startHostedCell } from "../lib/hosted-cell.mjs"
import { alive, recordedRunners, startSandboxGateway } from "../lib/sandbox-gateway.mjs"
import { explain } from "../lib/stress-shared.mjs"

export const plan = {
  knob: "sandboxHosteds",
  default: 1,
  what: "the hosted composition: a gateway on the EC2 provider against a fake EC2 that starts the real runner from the instance's boot settings and a fake bucket that checks every signed address; a team chat answers, sleeps into the bucket through the runner's own upload, and wakes the next generation from the bucket with the first turn's workspace file in it; an hour-old object no sandbox names is deleted by the leader's sweep, read in pages, and one written a moment ago is kept",
  after: 356,
}

const INSTANCE = "sandbox-hosted"
const IDLE_MS = 2_000
const MARKER = "kept-in-the-bucket.txt"
const SNAPSHOTS = `${CELL.prefix}sandbox-snapshots/`
const LEFT_LONG_AGO = `${SNAPSHOTS}an-upload-given-up-an-hour-ago`
const LEFT_JUST_NOW = `${SNAPSHOTS}an-upload-still-arriving`

export default async function sandboxHostedStep(run, step, failures) {
  const say = (message) => failures.push(`sandboxHosted: ${message}`)
  let cell
  let stack
  try {
    stack = await startSandboxGateway(run, {
      name: "sandboxHosted",
      instance: INSTANCE,
      environment: async ({ scratch, wrapper }) => {
        cell = await startHostedCell({ scratch, runner: wrapper })
        cell.bucket.seed(LEFT_LONG_AGO, 60 * 60_000)
        cell.bucket.seed(LEFT_JUST_NOW, 0)
        return {
          ...cell.environment,
          NESSA_SANDBOX_IDLE_SLEEP_MS: String(IDLE_MS),
          NESSA_SANDBOX_SWEEP_MS: "1000",
        }
      },
    })
  } catch (error) {
    await cell?.close()
    if (error instanceof CannotRun) throw error
    say(`the hosted gateway did not start: ${explain(error)}`)
    return
  }
  const { client } = stack
  const machines = async (generation) =>
    (await cell.instances()).filter((instance) =>
      instance.name?.endsWith(`-g${generation}`),
    )
  try {
    const conversationId = await stack.begin(step, " on an EC2 sandbox", { say })
    if (!conversationId) return
    const awake = await stack.sandbox(
      conversationId,
      (sandbox) => sandbox?.generation > 0,
    )
    const first = awake?.generation
    const [machine] = await machines(first)
    if (!machine) {
      say(`the fake EC2 holds no instance for generation ${first}`)
      return
    }
    if (machine.token !== machine.name)
      say(`the instance was launched with token ${machine.token}, not its key name`)
    const folder = cell.machine(machine.name)
    const workspace = join(folder, "fs", "workspace")
    if (!existsSync(workspace)) {
      say(`the instance's runner made no workspace at ${workspace}`)
      return
    }
    const text = `written before the sleep ${randomUUID()}`
    writeFileSync(join(workspace, MARKER), text, { mode: 0o666 })
    const running = recordedRunners(folder)
    const seen = new Set()
    const asleep = await waitFor(async () => {
      const { sandbox } = await client.conversation.read(conversationId)
      seen.add(sandbox?.state)
      return sandbox?.state === "asleep" && sandbox.generation === first
    }, 60_000)
    if (!asleep) say(`the idle sandbox never slept; it was ${[...seen].join(", ")}`)
    const stopped = await waitFor(() => !running.some(alive), 30_000)
    if (!stopped || running.length === 0)
      say(`the sleep left runners: ${running.filter(alive).join(", ") || "none seen"}`)
    const swept = await waitFor(() => !cell.bucket.objects.has(LEFT_LONG_AGO), 30_000)
    if (!swept) say("an hour-old object that no sandbox names stayed in the bucket")
    if (!cell.bucket.objects.has(LEFT_JUST_NOW))
      say(
        "an object written a moment ago was deleted while its address could still be in use",
      )
    const kept = [...cell.bucket.objects.keys()].filter((each) => each !== LEFT_JUST_NOW)
    if (kept.length !== 1 || !kept[0].startsWith(SNAPSHOTS))
      say(`the sleep left ${JSON.stringify(kept)} in the bucket, not one snapshot`)
    const open = kept.length ? await cell.bucket.unsigned(kept[0]) : null
    if (kept.length && open !== 403)
      say(`the bucket answered ${open} to a read with no signature`)
    const uploads = cell.bucket.requests.filter((each) => each.method === "PUT")
    if (!uploads.some((each) => each.presigned && each.status === 200))
      say("no runner upload reached the bucket through a signed address")
    const asked = Date.now()
    await stack.turn(conversationId, step, " after a sleep", { say })
    const woke = Date.now() - asked
    const next = await stack.sandbox(
      conversationId,
      (sandbox) => sandbox?.state === "awake" && sandbox.generation > first,
    )
    if (next?.generation !== first + 1)
      say(`after the sleep the sandbox is at ${next?.generation}, not ${first + 1}`)
    const [woken] = await machines(first + 1)
    const restored = woken && join(cell.machine(woken.name), "fs", "workspace", MARKER)
    const found = restored && existsSync(restored) ? readFileSync(restored, "utf8") : null
    if (found !== text)
      say(`the woken workspace holds ${JSON.stringify(found)} for the first turn's file`)
    const refused = cell.bucket.requests.filter((each) => each.status === 403)
    if (refused.length !== (open === 403 ? 1 : 0))
      say(
        `the bucket refused ${refused.map((each) => `${each.method} ${each.key}`).join(", ")}`,
      )
    log(
      `sandboxHosted: generation ${first} slept into the bucket, ${first + 1} woke and answered in ${woke} ms`,
    )
    if (run.evidence)
      writeFileSync(
        join(run.evidence, "sandbox-hosted.json"),
        `${JSON.stringify({ states: [...seen], wakeAndTurnMs: woke, bucket: cell.bucket.requests, instances: await cell.instances() }, null, 2)}\n`,
      )
  } catch (error) {
    say(`the hosted sandbox check failed: ${explain(error)}`)
  } finally {
    if (run.evidence)
      writeFileSync(join(run.evidence, "sandbox-hosted.cell.log"), cell.said())
    await stack.close()
    await cell.close()
  }
}
