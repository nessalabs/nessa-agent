import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { mkdirSync, readFileSync, realpathSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { newChat, sendText } from "../../src/client-steps.ts"
import { gateway, mock, story, waitFor, type PersonClient } from "../../src/index.ts"
import { waitForTurn } from "../../turns/turns.ts"
import { TOLD, agentTool, chatWith } from "../away-threads.ts"
import { pretendBoxCloud } from "../pretend-box-cloud.ts"

const WAIT_MS = 90_000
const WHY = "The figures for the report are there."

async function defaultModel(client: PersonClient): Promise<string> {
  const { items } = await client.agents.list()
  const claude = items.find((each) => each.agent === "claude")
  const model = claude?.defaultModel ?? claude?.models[0]?.modelId
  assert.ok(model)
  return model
}

export default story(
  {
    rule: "FOLDERLINK-011",
    scenario: "a-folder-here-from-a-box",
    needs: ["world.local", "agent.mock", "agent.mock.claude"],
    world: {
      gateway: gateway.local(),
      agents: { codex: mock.codex(), claude: mock.claude() },
    },
  },
  async (context) => {
    assert.ok(context.world.gateway)
    const { abort } = context
    const cloud = pretendBoxCloud(context.world.gateway.namespace, {
      ANTHROPIC_API_KEY: "sk-ant-made-up-0123456789-abcdef-0",
    })
    try {
      const { claude, client, project } = await chatWith(context, cloud.environment, {
        machineIdleSeconds: 60,
      })
      const { machines, sharing } = client
      const soon = () => AbortSignal.any([abort, AbortSignal.timeout(WAIT_MS)])
      const outside = join(context.world.gateway.directory, "figures")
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

      const first = await chatThere("Begin the report.")
      await begin(first, "Read the figures.", [
        use("early", { action: "read" }),
        use("asked", { action: "ask", path: folder, why: WHY }),
        use("read", { action: "read" }),
        use("changed", {
          action: "edit",
          oldText: "sold: 4",
          newText: "sold: 5",
          version: "${read.version}",
        }),
        use("late", {
          action: "edit",
          oldText: "sold: 5",
          newText: "sold: 6",
          version: "${read.version}",
        }),
        {
          do: "text",
          chunks: [TOLD, "${early.error} | ${changed.written} | ${late.error} first-end"],
        },
      ])
      const waiting = await waitFor(
        placeOf(first),
        (place) => place?.folderAsk != null,
        soon(),
        "the question to reach this computer",
      )
      assert.ok(waiting?.folderAsk)
      assert.equal(waiting.folderAsk.path, folder)
      assert.equal(waiting.folderAsk.why, WHY)
      assert.equal(readFileSync(file, "utf8"), "sold: 4\n")
      assert.deepEqual((await sharing.listLinkedFolders({ projectId })).items, [])
      await sharing.answerFolderAsk({ askId: waiting.folderAsk.askId, allow: true })
      const said = await told(first, "first-end")
      assert.match(said, /^folder_not_linked.* \| true \| file_changed/)
      assert.equal(readFileSync(file, "utf8"), "sold: 5\n")
      assert.deepEqual((await sharing.listLinkedFolders({ projectId })).items, [
        { path: folder },
      ])

      const second = await chatThere("Begin the summary.")
      await begin(second, "Read them too.", [
        use("read", { action: "read" }),
        { do: "text", chunks: [TOLD, "${read.content} second-end"] },
      ])
      assert.match(await told(second, "second-end"), /^sold: 5/)

      await sharing.removeLinkedFolder({ projectId, path: folder })
      await begin(second, "Once more.", [
        use("read", { action: "read" }),
        { do: "text", chunks: [TOLD, "${read.error} third-end"] },
      ])
      assert.match(await told(second, "third-end"), /^folder_not_linked/)
    } finally {
      await cloud.close()
    }
  },
)
