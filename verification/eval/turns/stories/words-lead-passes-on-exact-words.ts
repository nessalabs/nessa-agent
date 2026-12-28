import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story } from "../../src/index.ts"
import { newChat, sendText } from "../../src/client-steps.ts"
import { replyText, waitForTurn } from "../turns.ts"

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
    rule: "WORDS-001",
    scenario: "lead-passes-on-exact-words",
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
    const answered = async (sessionId: string, text: string) => {
      const { turn } = await waitForTurn(
        client,
        sessionId,
        new Set(),
        text,
        abort,
        `the turn for "${text}" to complete`,
      )
      return turn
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

    const asked = 'Rename the button to "Pay now".\n\nLeave the old id as it is!'
    await codex.queueTurn({ steps: [say("Renamed."), end] })
    await claude.queueTurn({
      steps: [
        uses(
          "create_thread",
          { message: "Rename it.", agent: "codex", attach: ["another chat's turn"] },
          "refused",
        ),
        uses(
          "create_thread",
          { message: "Rename the pay button.", agent: "codex", attach: ["current"] },
          "made",
        ),
        say('{"refused":${refused},"made":${made}}'),
        end,
      ],
    })
    await sendText(client, leadId, asked)
    const lead = await answered(leadId, asked)
    const { refused, made } = JSON.parse(replyText(lead)) as {
      refused: { error: string }
      made: { threadId: string }
    }
    assert.match(refused.error, /^not_the_persons_message/)
    const handed = await answered(made.threadId, "Rename the pay button.")
    assert.deepEqual(handed.personWords, [{ turnId: lead.turnId, text: asked }])
    assert.equal(handed.agent?.sessionId, leadId)
    const told = (await codex.frames()).filter(({ frame }) =>
      JSON.stringify(frame).includes("copied by Nessa word for word"),
    )
    assert.equal(told.length, 1)
    assert.ok(JSON.stringify(told).includes("Leave the old id as it is!"))
  },
)
