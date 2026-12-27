import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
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
    rule: "STEER-001",
    scenario: "woken-lead-messages-its-project",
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
    const thenPlays = (agent: typeof claude, ...steps: unknown[]) =>
      waitFor(
        () =>
          agent.queueTurn({ steps: [...steps, end] }).then(
            () => true,
            () => false,
          ),
        (queued) => queued,
        abort,
        `${agent.name} to take the turn queued before`,
      )
    const turnOf = async (sessionId: string, text: string) => {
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
    const inProject = async (name: string) => {
      const { project } = await client.projects.create(
        { name, agent: "claude", model },
        { requestId: randomUUID() },
      )
      return project
    }
    const project = await inProject("Checkout")
    const leadId = project.coordinatorSessionId
    assert.ok(typeof leadId === "string")

    const page = await newChat(client, { projectId: project.projectId, agent: "codex" })
    const website = await inProject("Website")
    const outside = await newChat(client, {
      projectId: website.projectId,
      agent: "codex",
    })

    await newChat(client, { projectId: project.projectId, sessionId: leadId })
    const news = "The API now wants an amount in cents."
    const message = { threadId: page.sessionId, message: news }
    await codex.queueTurn({ steps: [say("The API is done."), end] })
    await claude.queueTurn({
      steps: [
        uses("create_thread", { message: "Build the API.", agent: "codex" }, "made"),
        uses("post_message", { text: "Started the API." }, "posted"),
        end,
      ],
    })
    await sendText(client, leadId, "build the API")
    await thenPlays(
      claude,
      uses("send_message", { ...message, threadId: outside.sessionId }, "outside"),
      uses("send_message", { ...message, attach: ["current"] }, "words"),
      uses("create_thread", { message: "More work.", agent: "codex" }, "more"),
      uses("send_message", message, "sent"),
      uses(
        "post_message",
        {
          text: '{"outside":${outside},"words":${words},"more":${more},"sent":${sent}}',
        },
        "told",
      ),
    )
    await thenPlays(codex, say("Amounts are in cents now."))
    await thenPlays(claude, say("Nothing the person needs."))

    const passedOn = await turnOf(page.sessionId, news)
    assert.equal(passedOn.agent?.sessionId, leadId)
    assert.equal(passedOn.personWords, undefined)
    assert.equal(replyText(passedOn), "Amounts are in cents now.")
    const view = await client.sessions.get({ sessionId: leadId })
    const told = view.messages
      .map(replyText)
      .find((text) => text.startsWith('{"outside"'))
    assert.ok(told !== undefined, JSON.stringify(view.messages))
    const answers = JSON.parse(told) as Record<
      string,
      { error?: string; reportsBack?: boolean }
    >
    assert.match(String(answers.outside?.error), /^session_not_found/)
    assert.match(String(answers.words?.error), /^own_words_only/)
    assert.match(String(answers.more?.error), /^session_not_found/)
    assert.equal(answers.sent?.reportsBack, true)
    const untouched = await client.sessions.get({ sessionId: outside.sessionId })
    assert.equal(untouched.messages.length, 0)
  },
)
