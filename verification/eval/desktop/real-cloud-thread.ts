#!/usr/bin/env node
import assert from "node:assert/strict"
import { mkdtempSync, readFileSync, rmSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { parseArgs } from "node:util"
import type { CheckContext } from "../src/api.ts"
import { waitFor } from "../src/index.ts"
import { sendText } from "../src/client-steps.ts"
import { replyText, waitForTurn } from "../turns/turns.ts"
import { TOLD, agentTool, chatWith, filesWith } from "./away-threads.ts"
import { pretendBoxCloud } from "./pretend-box-cloud.ts"
import {
  boatItself,
  checkReadsTestBoxes,
  checkTestBoxes,
  deleteEverythingMade,
  inOneWorld,
  keepWhatNessaWrote,
  machinesOfThisRun,
  outliveTheTerminal,
  say,
  signInToBoat,
  told,
  within,
  type Cloud,
} from "./real-cloud.ts"

const USAGE = `Usage: node verification/eval/desktop/real-cloud-thread.ts --pretend | --spend-money

Runs one thread on one new machine, once, and deletes the machine.
--pretend      the pretend cloud and mock agents, for free
--spend-money  a real Boat machine and real Claude messages. It needs
               ANTHROPIC_API_KEY, the \`boat\` command signed in to the same
               account, and NESSA_TEST_BOXES with the test build and the time
               after which Boat itself stops the machine (an hour at most)`

const IDLE_SECONDS = 20
const FILE = "made-there.txt"
const FIRST = `Create a file named ${FILE} in the current folder that holds exactly the word: hello. Then answer with only: first done`
const SECOND = `Add a second line with the word: again to ${FILE}. Then answer with only: second done`

async function runOnce(
  context: CheckContext,
  environment: Readonly<Record<string, string>>,
  key: string,
  cloud: Cloud,
  real: boolean,
) {
  const { abort, world } = context
  const { ask, claude, client, project } = await chatWith(context, environment, {
    machineIdleSeconds: IDLE_SECONDS,
    maxMachines: 1,
  })
  if (real) await signInToBoat(client, abort)
  const made = await machinesOfThisRun(client, cloud)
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
    const answered = new AbortController()
    const { turn } = await Promise.race([
      waitForTurn(
        client,
        threadId,
        new Set(),
        prompt,
        within(abort, 15),
        "the thread's answer",
      ),
      made.nessaDied(AbortSignal.any([abort, answered.signal])),
    ]).finally(() => answered.abort())
    assert.equal(turn.status, "completed", JSON.stringify(turn))
    return replyText(turn)
  }

  const kept = mkdtempSync(join(tmpdir(), "nessa-real-cloud-"))
  const over = new AbortController()
  const following = made.follow(over.signal)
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
    const [firstAnswer] = await Promise.all([
      answerTo(threadId, FIRST),
      made.areInThisAccount(abort).then(() => say("the cloud lists the new machine")),
    ])
    assert.match(firstAnswer, /first done/i)
    say("the agent there signed in with the key and answered")
    assert.equal(readFileSync(join(folder, FILE), "utf8").trim(), "hello")
    assert.equal(readFileSync(join(folder, "kept.txt"), "utf8"), "not committed\n")
    say("its file came home")

    await waitFor(
      made.boxes,
      (now) => now.every(({ state }) => state === "sleeping"),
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
      made.boxes,
      (now) => now.length === 0,
      within(abort, 5),
      "the closed thread's machine to be deleted",
    )
    await waitFor(
      made.inTheCloud,
      ({ ours }) => ours.length === 0,
      within(abort, 1),
      "the cloud itself to have dropped that machine",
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
    try {
      await deleteEverythingMade(client, cloud, made, real ? 130_000 : 2_000)
    } finally {
      over.abort()
      await following.catch(told)
      try {
        keepWhatNessaWrote(context, kept, key)
      } catch (error) {
        told(error)
      }
      await client.agents.deleteAwayKey({ agent: "claude" }).catch(told)
      if (real) await client.machines.disconnectBoat().catch(told)
    }
  }
}

async function main() {
  outliveTheTerminal()
  const { values } = parseArgs({
    options: { pretend: { type: "boolean" }, "spend-money": { type: "boolean" } },
  })
  const real = values["spend-money"] === true
  if (real === (values.pretend === true)) throw new Error(USAGE)
  const key = real ? process.env.ANTHROPIC_API_KEY : "sk-ant-made-up-0123456789-abcdef-0"
  const testBoxes = process.env.NESSA_TEST_BOXES
  if (real && (!key || !testBoxes)) throw new Error(USAGE)

  const boat = boatItself()
  if (real) {
    checkTestBoxes(testBoxes ?? "")
    say(`Boat has ${(await boat.machines()).length} machines, which stay as they are`)
  }

  const stop = new AbortController()
  for (const signal of ["SIGINT", "SIGTERM", "SIGHUP"] as const)
    process.on(signal, () => stop.abort(`stopped by ${signal}`))

  await checkReadsTestBoxes()
  const { result } = await inOneWorld(async (context) => {
    const stoppable = { ...context, abort: stop.signal }
    if (real)
      return runOnce(
        stoppable,
        { NESSA_TEST_BOXES: testBoxes ?? "" },
        key ?? "",
        boat,
        true,
      )
    const cloud = pretendBoxCloud(context.world.gateway?.namespace)
    try {
      await runOnce(
        stoppable,
        cloud.environment,
        key ?? "",
        {
          machines: async () => cloud.machines().map((id) => ({ id })),
          delete: async (id) =>
            rmSync(join(cloud.environment.NESSA_CLOUD_BOX_HOST, "vms", id), {
              recursive: true,
            }),
        },
        false,
      )
    } finally {
      cloud.close()
    }
  })
  if (result.status !== "passed") throw new Error(JSON.stringify(result, null, 2))
  say("passed")
}

main().catch((error: unknown) => {
  process.stderr.write(`${error instanceof Error ? error.message : String(error)}\n`)
  process.exitCode = 1
})
