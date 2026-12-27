import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import type { SessionView } from "@nessa/client/internal"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { newChat, sendText } from "../../src/client-steps.ts"
import { isEnded, replyText, waitForTurn } from "../turns.ts"

const uses = (tool: string, args: Record<string, unknown>, save: string) => ({
  do: "tool",
  title: tool,
  call: { server: "nessa-agents", tool, arguments: args },
  save,
  keepErrors: true,
})
const say = (...chunks: string[]) => ({ do: "text", chunks })
const end = { do: "end" }

export default story(
  {
    rule: "NOTICE-001",
    scenario: "lead-notices-what-the-person-writes",
    needs: ["world.local", "agent.mock", "agent.mock.claude"],
    world: {
      gateway: gateway.local(),
      agents: { claude: mock.claude(), codex: mock.codex() },
    },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const claude = world.agent("claude")
    const codex = world.agent("codex")
    const says = async (sessionId: string, text: string) => {
      await sendText(client, sessionId, text)
      return waitForTurn(
        client,
        sessionId,
        new Set(),
        text,
        abort,
        `the turn for "${text}" to complete`,
      )
    }
    const model =
      (await client.agents.list()).items.find(({ agent }) => agent === "claude")
        ?.defaultModel ?? "default"
    const { project } = await client.projects.create(
      { name: "Checkout", agent: "claude", model },
      { requestId: randomUUID() },
    )
    const leadId = project.coordinatorSessionId
    assert.ok(typeof leadId === "string")
    await newChat(client, { projectId: project.projectId, sessionId: leadId })
    await claude.queueTurn({
      steps: [uses("post_message", { text: "Hello." }, "posted"), end],
    })
    const { turn: first } = await says(leadId, "hello")
    const known = new Set([first.turnId])
    const wokenBy = async (what: string) => {
      const woken = (view: SessionView) =>
        view.messages.find((each) => !known.has(each.turnId) && isEnded(each.status))
      const view = await waitFor(
        () => client.sessions.get({ sessionId: leadId }),
        (each) => woken(each) !== undefined,
        abort,
        `${what} to wake the lead`,
      )
      const turn = woken(view)
      assert.ok(turn !== undefined)
      known.add(turn.turnId)
      assert.equal(turn.status, "completed")
      assert.equal(turn.userText, "")
      return replyText(turn)
    }

    await claude.queueTurn({
      steps: [
        uses("read_transcript", { limit: 1 }, "read"),
        say("Words nobody sees."),
        uses("post_message", { text: "Heard: ${read}" }, "posted"),
        end,
      ],
    })
    const chat = await newChat(client, { projectId: project.projectId, agent: "codex" })
    const wrote = "use the old logo after all"
    await codex.queueTurn({ steps: [say("The old logo is back."), end] })
    const { turn: answered } = await says(chat.sessionId, wrote)
    assert.equal(replyText(answered), "The old logo is back.")
    const heard = await wokenBy("the person's message")
    assert.ok(heard.startsWith("Heard: "), heard)
    const [notice] = (
      JSON.parse(heard.slice("Heard: ".length)) as { items: { said: string }[] }
    ).items
    assert.ok(notice?.said.startsWith("[Project notice] "), heard)
    const lines = notice.said.split("\n").slice(1)
    assert.equal(lines.length, 1)
    const entry = JSON.parse(String(lines[0])) as Record<string, unknown>
    assert.equal(entry.threadId, chat.sessionId)
    assert.equal(entry.turnId, answered.turnId)
    assert.equal(entry.text, wrote)

    await claude.queueTurn({ steps: [say("Nothing to add to this."), end] })
    await says(chat.sessionId, "thanks")
    assert.equal(await wokenBy("the person's next message"), "")
    const shown = JSON.stringify(await client.sessions.get({ sessionId: leadId }))
    for (const hidden of ["Words nobody sees", "Nothing to add to this"])
      assert.equal(shown.includes(hidden), false, `the lead chat shows ${hidden}`)
  },
)
