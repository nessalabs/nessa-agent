#!/usr/bin/env node
import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { join } from "node:path"
import { parseArgs } from "node:util"
import type { CheckContext, PersonClient } from "../src/api.ts"
import { chaos, gateway, mock, systemProcesses, waitFor } from "../src/index.ts"
import { sendText } from "../src/client-steps.ts"
import { lateStops, withWorld } from "../src/story.ts"
import { realTimer } from "../src/time.ts"
import { startWorld } from "../src/world.ts"
import { replyText, waitForTurn } from "../turns/turns.ts"
import { TOLD, agentTool, chatWith, filesWith } from "./away-threads.ts"
import { pretendBoxCloud } from "./pretend-box-cloud.ts"

const USAGE = `Usage: node verification/eval/desktop/real-cloud-thread.ts --pretend | --spend-money

Runs one thread on one new machine, once, and deletes the machine.
--pretend      the pretend cloud and mock agents, for free
--spend-money  a real Boat machine and real Claude messages. It needs
               ANTHROPIC_API_KEY, and NESSA_TEST_BOXES with the test build and
               the age at which Boat itself ends the machine`

const MINUTE = 60_000
const IDLE_SECONDS = 20
const FILE = "made-there.txt"
const FIRST = `Create a file named ${FILE} in the current folder that holds exactly the word: hello. Then answer with only: first done`
const SECOND = `Add a second line with the word: again to ${FILE}. Then answer with only: second done`

type Boxes = Awaited<ReturnType<PersonClient["machines"]["listBoxes"]>>

const timer = realTimer()
const started = timer.now()
const say = (line: string) =>
  process.stdout.write(`${Math.round((timer.now() - started) / 1000)}s  ${line}\n`)

const within = (abort: AbortSignal, minutes: number) =>
  AbortSignal.any([abort, AbortSignal.timeout(minutes * MINUTE)])

async function signInToBoat(client: PersonClient, abort: AbortSignal) {
  const { signIn } = await client.machines.signInBoat()
  assert.ok(signIn?.url, "Boat gave no page to sign in on")
  systemProcesses().run(
    process.platform === "darwin" ? "open" : "xdg-open",
    [signIn.url],
    { PATH: process.env.PATH ?? "", HOME: process.env.HOME ?? "" },
    `eval-boat-sign-in-${process.pid}`,
  )
  say("waiting for the sign-in to Boat in the browser")
  const status = await waitFor(
    () => client.machines.getBoatStatus(),
    (now) => now.state === "connected" || now.signIn?.state === "failed",
    within(abort, 11),
    "the sign-in to Boat",
  )
  assert.equal(status.state, "connected", `the sign-in failed: ${status.signIn?.cause}`)
  say("signed in to Boat")
}

async function boxesOf(client: PersonClient): Promise<Boxes> {
  const listed = await client.machines.listBoxes()
  assert.deepEqual(listed.unread, [], "the cloud did not answer what it has")
  return listed
}

const machinesIn = ({ boxes, otherMachines }: Boxes) => [
  ...boxes.flatMap(({ machine, extraMachines }) => [
    ...(machine === undefined ? [] : [machine]),
    ...extraMachines,
  ]),
  ...otherMachines.map(({ id }) => id),
]

const told = (error: unknown): undefined => {
  say(`trying again: ${String(error)}`)
}

async function deleteEverythingMade(client: PersonClient, before: ReadonlySet<string>) {
  const left = async () => {
    const { conversations } = await client.sessions.list()
    for (const { conversationId } of conversations)
      await client.sessions.delete({ conversationId }).catch(told)
    const listed = await boxesOf(client)
    for (const { boxId, state } of listed.boxes)
      if (state !== "removing") await client.machines.deleteBox({ boxId }).catch(told)
    return {
      boxes: listed.boxes.map(({ boxId, state }) => `${boxId} ${state}`),
      machines: machinesIn(listed).filter((id) => !before.has(id)),
    }
  }
  const last = { found: "nothing was read" }
  await waitFor(
    async () => {
      const now = await left().catch(told)
      if (now) last.found = JSON.stringify(now)
      return now
    },
    (now) => now !== undefined && now.boxes.length + now.machines.length === 0,
    AbortSignal.timeout(8 * MINUTE),
    "the cloud to have none of this run's machines",
  ).catch((error: unknown) => {
    throw new Error(`DELETE BY HAND on the cloud's site: ${last.found}`, { cause: error })
  })
  say("the cloud itself lists no machine of this run")
}

async function runOnce(
  context: CheckContext,
  environment: Readonly<Record<string, string>>,
  key: string,
  real: boolean,
) {
  const { abort, world } = context
  const { ask, claude, client, project } = await chatWith(context, environment, {
    machineIdleSeconds: IDLE_SECONDS,
    maxMachines: 1,
  })
  if (real) await signInToBoat(client, abort)
  const before = new Set(machinesIn(await boxesOf(client)))
  await client.agents.setAwayKey({ agent: "claude", key })
  const play = async (path: string, text: string, reply: string) => {
    if (real) return
    await claude.queueTurn({
      steps: [
        { do: "write", path, text },
        { do: "text", chunks: [reply] },
        { do: "end" },
      ],
    })
  }
  const answerTo = async (threadId: string, prompt: string) => {
    const { turn } = await waitForTurn(
      client,
      threadId,
      new Set(),
      prompt,
      within(abort, 15),
      "the thread's answer",
    )
    assert.equal(turn.status, "completed", JSON.stringify(turn))
    return replyText(turn)
  }

  try {
    await play(FILE, "hello\n", "first done")
    say("asking for a thread on a new machine")
    const [threadId, folder] = await ask("start a thread on a new machine", [
      agentTool("create_thread", "thread", {
        access: "auto",
        agent: "claude",
        message: FIRST,
        where: "new",
      }),
      {
        do: "text",
        chunks: [TOLD, "${thread.threadId} | ${thread.where.folder}"],
      },
    ])
    assert.ok(folder?.startsWith("/"), "the thread has no folder here")
    assert.match(await answerTo(threadId, FIRST), /first done/i)
    say("the agent there signed in with the key and answered")
    assert.equal(readFileSync(join(folder, FILE), "utf8").trim(), "hello")
    assert.equal(readFileSync(join(folder, "kept.txt"), "utf8"), "not committed\n")
    say("its file came home")
    const { boxes } = await boxesOf(client)
    assert.equal(boxes.length, 1)

    await waitFor(
      () => boxesOf(client),
      (now) => now.boxes.every(({ state }) => state === "sleeping"),
      within(abort, 5),
      "the idle machine to be stopped",
    )
    say("the idle machine was stopped")

    await play(FILE, "hello\nagain\n", "second done")
    await sendText(client, threadId, SECOND)
    assert.match(await answerTo(threadId, SECOND), /second done/i)
    assert.match(readFileSync(join(folder, FILE), "utf8"), /^hello\s+again\s*$/)
    say("a second message woke it and its change came home")

    const [closed] = await ask("close the thread", [
      agentTool("close_thread", "closed", { threadId }),
      { do: "text", chunks: [TOLD, "${closed.threadId}"] },
    ])
    assert.equal(closed, threadId)
    await waitFor(
      () => boxesOf(client),
      (now) => now.boxes.length === 0,
      within(abort, 5),
      "the closed thread's machine to be deleted",
    )
    say("closing the thread deleted its machine")
    assert.ok(world.gateway)
    assert.deepEqual(filesWith(world.gateway.directory, key), [])
    assert.deepEqual(filesWith(project, key), [])
    say("the key is in no file here")
  } catch (error) {
    say(`failed, now deleting what was made: ${String(error)}`)
    throw error
  } finally {
    await deleteEverythingMade(client, before)
    await client.agents.deleteAwayKey({ agent: "claude" })
    if (real) await client.machines.disconnectBoat()
  }
}

async function main() {
  const { values } = parseArgs({
    options: { pretend: { type: "boolean" }, "spend-money": { type: "boolean" } },
  })
  const real = values["spend-money"] === true
  if (real === (values.pretend === true)) throw new Error(USAGE)
  const key = real ? process.env.ANTHROPIC_API_KEY : "sk-ant-made-up-0123456789-abcdef-0"
  const testBoxes = process.env.NESSA_TEST_BOXES
  if (real && (!key || !testBoxes)) throw new Error(USAGE)

  const stop = new AbortController()
  for (const signal of ["SIGINT", "SIGTERM"] as const)
    process.on(signal, () => stop.abort(`stopped by ${signal}`))

  const { result } = await withWorld({
    needs: ["world.local", "agent.mock", "agent.mock.claude"],
    shape: {
      gateway: gateway.local(),
      agents: { codex: mock.codex(), claude: mock.claude() },
    },
    chaos: chaos.quiet(),
    seed: 1,
    start: startWorld,
    late: lateStops(),
    body: async (context) => {
      const stoppable = { ...context, abort: stop.signal }
      if (real)
        return runOnce(stoppable, { NESSA_TEST_BOXES: testBoxes ?? "" }, key ?? "", true)
      const cloud = pretendBoxCloud(context.world.gateway?.namespace)
      try {
        await runOnce(stoppable, cloud.environment, key ?? "", false)
      } finally {
        cloud.close()
      }
    },
  })
  if (result.status !== "passed") throw new Error(JSON.stringify(result, null, 2))
  say("passed")
}

main().catch((error: unknown) => {
  process.stderr.write(`${error instanceof Error ? error.message : String(error)}\n`)
  process.exitCode = 1
})
