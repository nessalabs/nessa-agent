import assert from "node:assert/strict"
import { newChat, preparedMessage } from "../../src/client-steps.ts"
import { gateway, realCli, story, waitFor } from "../../src/index.ts"
import { isTurn, toolResults, withScriptedModel } from "../real-claude.ts"

const PROMPT = "set a timer for 1 hour"
const FROM_THE_START = ["ask_owner", "show_view", "set_timer", "show_card"].map(
  (tool) => `mcp__nessa-agents__${tool}`,
)

export default story(
  {
    rule: "CHATVIEW-023",
    scenario: "timer-without-looking-it-up",
    needs: ["world.local", "agent.realCli"],
    world: {
      gateway: gateway.local(),
      agents: { claude: realCli.claude() },
    },
  },
  async ({ world, people, abort }) =>
    withScriptedModel(
      world,
      (request) =>
        isTurn(request) && request.text.includes(PROMPT) && toolResults(request) === 0
          ? {
              text: "Setting it.",
              tools: [
                {
                  name: "mcp__nessa-agents__set_timer",
                  input: { label: "1 hour timer", seconds: 3600 },
                },
              ],
            }
          : { text: "Your timer is running." },
      async (model) => {
        const client = await people.owner.app()
        const { sessionId } = await newChat(client, { agent: "claude" })
        await client.chat.send(await preparedMessage(sessionId, PROMPT))
        const turn = await waitFor(
          async () => {
            const view = await client.sessions.get({ sessionId })
            return view.messages.find((each) => each.userText === PROMPT)
          },
          (found) => found !== undefined && found.status !== "running",
          abort,
          "the turn that sets the timer to end",
        )
        const first = model
          .seen()
          .find((request) => isTurn(request) && request.text.includes(PROMPT))
        const offered = (first?.body?.tools ?? []).map(({ name }) => name)
        assert.deepEqual(
          FROM_THE_START.filter((name) => !offered.includes(name)),
          [],
          `the first request describes the tools, it has: ${offered.join(", ")}`,
        )
        const [shown] = turn?.views ?? []
        assert.ok(shown?.timer, `the turn shows a timer, it ended ${turn?.status}`)
        assert.equal(shown.timer.label, "1 hour timer")
      },
    ),
)
