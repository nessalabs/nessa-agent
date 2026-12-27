#!/usr/bin/env node
import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import {
  existsSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { homedir, tmpdir } from "node:os"
import { join } from "node:path"
import { parseArgs } from "node:util"
import type { CheckContext, PersonClient } from "../src/api.ts"
import { newChat, sendText } from "../src/client-steps.ts"
import { waitFor } from "../src/index.ts"
import { connectPerson } from "../src/person.ts"
import { replyText, waitForTurn } from "../turns/turns.ts"
import { TOLD, chatWith } from "./away-threads.ts"
import { pretendBoxCloud } from "./pretend-box-cloud.ts"
import {
  FOLDER_RUN,
  NO_REAL_KEY,
  TURNS_THERE,
  promptThere,
  stepsThere,
} from "./real-cloud-chat-turns.ts"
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

const USAGE = `Usage: node verification/eval/desktop/real-cloud-chat.ts --pretend | --spend-money

Moves one chat to one new machine and back, once, and deletes the machine.
There it uses a folder on this computer. The agent is a scripted one.
--pretend      the pretend cloud, for free
--spend-money  a real Boat machine. It needs the \`boat\` command signed in to
               the account, and NESSA_TEST_BOXES with a test build that
               real-cloud-chat-bundle.ts made and the time after which Boat
               itself stops the machine (an hour at most)`

const BEGIN = "Begin on this computer."
const HOME_AGAIN = "Are you back?"

type Run = {
  readonly environment: Readonly<Record<string, string>>
  readonly cloud: Cloud
  readonly real: boolean
}

async function reach(client: PersonClient, boxId: string) {
  const { credential, cloudBox } = await client.machines.createBox({
    boxId,
    name: "Real run",
    cloud: "boat",
  })
  assert.ok(cloudBox.url, "the box has no address")
  return connectPerson(
    { url: cloudBox.url } as Parameters<typeof connectPerson>[0],
    `real-run-${randomUUID()}`,
    credential,
    "desktop",
  )
}

type Chats = Awaited<ReturnType<typeof chatWith>>
type Made = Awaited<ReturnType<typeof machinesOfThisRun>>

async function movesAndComesHome(
  abort: AbortSignal,
  { claude, client, project }: Chats,
  { made, figures, real }: { made: Made; figures: string; real: boolean },
) {
  const file = join(figures, "march.txt")
  writeFileSync(file, "sold: 4\n")
  const { agents } = client
  const listed = (await agents.list()).items.find(({ agent }) => agent === "claude")
  const model = listed?.defaultModel ?? listed?.models[0]?.modelId
  assert.ok(model)
  const { projectId } = (
    await client.projects.create({
      name: "Report",
      folder: project,
      agent: "claude",
      model,
      coordinator: false,
    })
  ).project
  const placeOf = async (sessionId: string) =>
    (await client.machines.listSessionPlaces()).items.find(
      (each) => each.sessionId === sessionId,
    )
  const settles = (sessionId: string, at: "there" | "here") =>
    waitFor(
      () => placeOf(sessionId),
      (place) => place?.work === at,
      within(abort, 8),
      `the chat to be ${at}`,
    )
  const linked = async () =>
    (await client.sharing.listLinkedFolders({ projectId })).items.map(({ path }) => path)

  const chat = async () => {
    const { sessionId } = await newChat(client, {
      projectId,
      agent: "claude",
      approvalMode: "auto",
    })
    await claude.queueTurn({
      steps: [{ do: "text", chunks: ["Ready."] }, { do: "end" }],
    })
    await sendText(client, sessionId, BEGIN)
    await waitForTurn(client, sessionId, new Set(), BEGIN, abort, "the first answer")
    return sessionId
  }

  const first = await chat()
  const second = await chat()
  const boxId = randomUUID()
  say("asking for a new machine")
  const there = await reach(client, boxId)
  await made.areInThisAccount(abort)
  say("the machine runs Nessa, and this computer reaches it")

  const goes = async (sessionId: string) => {
    const asked = await client.machines.moveSessionPlace({ sessionId, boxId })
    assert.equal(asked.stays, null)
    await settles(sessionId, "there")
  }
  const says = async (sessionId: string, prompt: string) => {
    if (!real) await claude.queueTurn({ steps: stepsThere(prompt) })
    await sendText(there, sessionId, prompt)
    const { turn } = await waitForTurn(
      there,
      sessionId,
      new Set(),
      prompt,
      within(abort, 5),
      prompt,
    )
    assert.equal(turn.status, "completed", JSON.stringify(turn))
    const reply = replyText(turn)
    return reply.slice(reply.indexOf(TOLD) + TOLD.length)
  }

  await goes(first)
  say("the chat moved there")
  assert.equal(await says(first, promptThere(TURNS_THERE.files, file)), "written")
  say("its agent there answered and wrote two files")

  const changing = says(first, promptThere(TURNS_THERE.change, file))
  changing.catch(() => undefined)
  const waiting = await waitFor(
    () => placeOf(first),
    (place) => place?.folderAsk != null,
    within(abort, 3),
    "the question to reach this computer",
  )
  assert.equal(waiting?.folderAsk?.path, figures)
  assert.equal(readFileSync(file, "utf8"), "sold: 4\n")
  assert.deepEqual(await linked(), [])
  say(`it asks for ${figures}, and nothing was read before the answer`)
  await client.sharing.answerFolderAsk({
    askId: waiting.folderAsk.askId,
    allow: true,
  })
  assert.match(await changing, /^folder_not_linked.* \| true \| file_changed/)
  assert.equal(readFileSync(file, "utf8"), "sold: 5\n")
  assert.deepEqual(await linked(), [figures])
  say("after the yes the agent there changed the file here, in place")

  await goes(second)
  assert.match(await says(second, promptThere(TURNS_THERE.read, file)), /^sold: 5/)
  say("a second chat of the project read it without asking")
  await client.sharing.removeLinkedFolder({ projectId, path: figures })
  const refused = await says(second, promptThere(TURNS_THERE.refused, file))
  assert.match(refused, /^folder_not_linked/)
  say("after the folder was taken back it can't")

  await client.machines.moveSessionPlace({ sessionId: first, boxId: null })
  await settles(first, "here")
  assert.equal(existsSync(join(project, "made.txt")), false)
  await claude.queueTurn({
    steps: [
      { do: "run", script: "cat made.txt seen-there.txt", save: "seen" },
      { do: "text", chunks: ["Home again: ${seen.stdout}"] },
      { do: "end" },
    ],
  })
  await sendText(client, first, HOME_AGAIN)
  const { turn } = await waitForTurn(
    client,
    first,
    new Set(),
    HOME_AGAIN,
    abort,
    "the answer at home",
  )
  assert.match(replyText(turn), /Home again: made there\s+not committed/)
  const history = JSON.stringify(await client.sessions.get({ sessionId: first }))
  for (const text of [BEGIN, TURNS_THERE.change, HOME_AGAIN])
    assert.ok(history.includes(text), `the chat lost: ${text}`)
  say(
    "the chat came home with its files and everything that was said, and what was not committed had gone along",
  )
}

async function runOnce(context: CheckContext, { environment, cloud, real }: Run) {
  const { abort, world } = context
  const chats = await chatWith(context, environment, {
    machineIdleSeconds: 600,
    maxMachines: 1,
  })
  const { client } = chats
  if (real) await signInToBoat(client, abort)
  const made = await machinesOfThisRun(client, cloud)
  const kept = mkdtempSync(join(tmpdir(), "nessa-real-cloud-"))
  const figures = realpathSync(mkdtempSync(join(homedir(), FOLDER_RUN)))
  const over = new AbortController()
  const following = made.follow(over.signal)
  try {
    await movesAndComesHome(abort, chats, { made, figures, real })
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
        keepWhatNessaWrote(context, kept, "no-key-in-this-run")
      } catch (error) {
        told(error)
      }
      rmSync(figures, { recursive: true, force: true })
      if (real) await client.machines.disconnectBoat().catch(told)
      assert.ok(world.gateway)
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
  const testBoxes = process.env.NESSA_TEST_BOXES
  if (real && !testBoxes) throw new Error(USAGE)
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
      return runOnce(stoppable, {
        environment: { NESSA_TEST_BOXES: testBoxes ?? "" },
        cloud: boat,
        real,
      })
    const cloud = pretendBoxCloud(context.world.gateway?.namespace, {
      ANTHROPIC_API_KEY: NO_REAL_KEY,
    })
    try {
      await runOnce(stoppable, {
        environment: cloud.environment,
        cloud: {
          machines: async () => cloud.machines().map((id) => ({ id })),
          delete: async (id) =>
            rmSync(join(cloud.environment.NESSA_CLOUD_BOX_HOST ?? "", "vms", id), {
              recursive: true,
            }),
        },
        real,
      })
    } finally {
      await cloud.close()
    }
  })
  if (result.status !== "passed") throw new Error(JSON.stringify(result, null, 2))
  say("passed")
}

main().catch((error: unknown) => {
  process.stderr.write(`${error instanceof Error ? error.message : String(error)}\n`)
  process.exitCode = 1
})
