import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { mkdirSync, realpathSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { newChat, sendText } from "../src/client-steps.ts"
import { waitFor, type PersonClient } from "../src/index.ts"
import { waitForTurn } from "../turns/turns.ts"
import { TOLD, agentTool, type chatWith } from "./away-threads.ts"
import type { pretendBoxCloud } from "./pretend-box-cloud.ts"

const WAIT_MS = 90_000

export async function defaultModel(client: PersonClient): Promise<string> {
  const { items } = await client.agents.list()
  const claude = items.find((each) => each.agent === "claude")
  const model = claude?.defaultModel ?? claude?.models[0]?.modelId
  assert.ok(model)
  return model
}

export async function reportChats({
  chat: { claude, client, project },
  cloud,
  directory,
  abort,
}: {
  chat: Awaited<ReturnType<typeof chatWith>>
  cloud: ReturnType<typeof pretendBoxCloud>
  directory: string
  abort: AbortSignal
}) {
  const { machines } = client
  const soon = () => AbortSignal.any([abort, AbortSignal.timeout(WAIT_MS)])
  const outside = join(directory, "figures")
  mkdirSync(outside)
  const folder = realpathSync(outside)
  const file = join(folder, "march.txt")
  writeFileSync(file, "sold: 4\n")

  const boxId = randomUUID()
  await machines.createBox({ boxId, name: "Studio", cloud: "boat" })
  const { projectId } = (
    await client.projects.create({
      name: "Report",
      folder: project,
      agent: "claude",
      model: await defaultModel(client),
      coordinator: false,
    })
  ).project

  const placeOf = (sessionId: string) => async () =>
    (await machines.listSessionPlaces()).items.find(
      (each) => each.sessionId === sessionId,
    )
  const chatThere = async (said: string) => {
    const { sessionId } = await newChat(client, {
      projectId,
      agent: "claude",
      approvalMode: "auto",
    })
    await claude.queueTurn({
      steps: [{ do: "text", chunks: ["Ready."] }, { do: "end" }],
    })
    await sendText(client, sessionId, said)
    await waitForTurn(client, sessionId, new Set(), said, abort, said)
    await machines.moveSessionPlace({ sessionId, boxId })
    await waitFor(
      placeOf(sessionId),
      (place) => place?.work === "there",
      soon(),
      "the chat to be on the box",
    )
    return sessionId
  }
  const use = (save: string, args: object) =>
    agentTool("linked_folder", save, { path: file, ...args })
  const begin = async (sessionId: string, text: string, steps: readonly object[]) => {
    await claude.queueTurn({ steps: [...steps, { do: "end" }] })
    cloud.gatewayOf(cloud.machines()[0]).call("sessions.send", {
      sessionId,
      requestId: randomUUID(),
      turnId: randomUUID(),
      text,
      attachments: [],
      files: [],
    })
  }
  const told = async (sessionId: string, end: string) => {
    const view = await waitFor(
      () =>
        JSON.stringify(
          cloud.gatewayOf(cloud.machines()[0]).call("sessions.get", { sessionId }),
        ),
      (seen) => seen.includes(end),
      soon(),
      `the box to say ${end}`,
    )
    return view.slice(view.lastIndexOf(TOLD) + TOLD.length, view.indexOf(end))
  }
  return { projectId, folder, file, soon, placeOf, chatThere, use, begin, told }
}
