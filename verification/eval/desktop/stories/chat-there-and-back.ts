import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { existsSync, readFileSync, readdirSync } from "node:fs"
import { join } from "node:path"
import { sendText } from "../../src/client-steps.ts"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { replyText, seedConversation, waitForTurn } from "../../turns/turns.ts"
import { chatWith } from "../away-threads.ts"
import { pretendBoxCloud } from "../pretend-box-cloud.ts"

const MOVE_MS = 60_000
const THERE = "Do this on the box."
const HOME_AGAIN = "Do this at home again."

const wakesIn = (directory: string) =>
  readdirSync(directory, { recursive: true, encoding: "utf8" })
    .filter((name) => name.endsWith("cloud-boxes-audit/events.jsonl"))
    .flatMap((name) => readFileSync(join(directory, name), "utf8").split("\n"))
    .filter((line) => line.includes('"woken"')).length

const codeOf = (error: unknown) => (error as { readonly code?: string }).code

export default story(
  {
    rule: "CHATMOVE-014",
    scenario: "a-chat-there-and-back",
    needs: ["world.local", "agent.mock", "agent.mock.claude"],
    world: {
      gateway: gateway.local(),
      agents: { codex: mock.codex(), claude: mock.claude() },
    },
  },
  async (context) => {
    assert.ok(context.world.gateway)
    const { directory } = context.world.gateway
    const { abort } = context
    const cloud = pretendBoxCloud(context.world.gateway.namespace, {
      ANTHROPIC_API_KEY: "sk-ant-made-up-0123456789-abcdef-0",
    })
    try {
      const { claude, client, project } = await chatWith(context, cloud.environment, {
        machineIdleSeconds: 60,
      })
      const soon = () => AbortSignal.any([abort, AbortSignal.timeout(MOVE_MS)])
      const { machines } = client
      const boxId = randomUUID()
      await machines.createBox({ boxId, name: "Studio", cloud: "boat" })
      const { conversationId: sessionId } = await seedConversation(
        client,
        (turn) => claude.queueTurn(turn),
        "claude",
        "Begin on this computer.",
        abort,
        "auto",
      )
      const is = (work: string) =>
        waitFor(
          async () => (await machines.listSessionPlaces()).items[0],
          (place) => place?.work === work,
          soon(),
          `the chat to be ${work}`,
        )
      const move = (to: string | null) =>
        machines.moveSessionPlace({ sessionId, boxId: to })

      const wakesBefore = wakesIn(directory)
      const asked = await move(boxId)
      assert.equal(asked.stays, null)
      assert.equal(asked.place?.work, "going")
      await is("there")
      const wakes = wakesIn(directory) - wakesBefore
      assert.ok(wakes >= 1 && wakes <= 2, `one move woke the box ${wakes} times`)

      await assert.rejects(sendText(client, sessionId, "Not here."), (error) => {
        assert.equal(codeOf(error), "environment_not_configured")
        return true
      })

      await claude.queueTurn({
        steps: [
          { do: "write", path: "made.txt", text: "made there" },
          { do: "text", chunks: ["Done on the box."] },
          { do: "end" },
        ],
      })
      const there = cloud.gatewayOf(cloud.machines()[0])
      there.call("sessions.send", {
        sessionId,
        requestId: randomUUID(),
        turnId: randomUUID(),
        text: THERE,
        attachments: [],
        files: [],
      })
      await waitFor(
        () => there.call("sessions.get", { sessionId }),
        (view) => JSON.stringify(view).includes("Done on the box."),
        soon(),
        "the box to answer",
      )

      await move(null)
      await is("here")
      const view = await client.sessions.get({ sessionId })
      assert.deepEqual(
        view.messages.map((each) => each.userText),
        ["Begin on this computer.", THERE],
      )
      assert.equal(existsSync(join(project, "made.txt")), false)

      await claude.queueTurn({
        steps: [
          { do: "run", title: "Look", script: "cat made.txt", save: "seen" },
          { do: "text", chunks: ["It holds: ${seen.stdout}"] },
          { do: "end" },
        ],
      })
      await sendText(client, sessionId, HOME_AGAIN)
      const { turn } = await waitForTurn(
        client,
        sessionId,
        new Set(),
        HOME_AGAIN,
        abort,
        "the chat to go on at home",
      )
      assert.match(replyText(turn), /It holds: made there/)
      assert.equal(readFileSync(join(project, "kept.txt"), "utf8"), "not committed\n")

      await move(boxId)
      await is("there")
      const again = JSON.stringify(there.call("sessions.get", { sessionId }))
      assert.ok(again.includes(HOME_AGAIN), again)
      await client.sessions.delete({ sessionId })
      assert.deepEqual((await machines.listSessionPlaces()).items, [])
      const isGoneThere = async () => {
        try {
          there.call("sessions.get", { sessionId })
          return false
        } catch (error) {
          return /session_deleted/.test(String(error))
        }
      }
      await waitFor(isGoneThere, Boolean, soon(), "the box to delete its copy")
    } finally {
      await cloud.close()
    }
  },
)
