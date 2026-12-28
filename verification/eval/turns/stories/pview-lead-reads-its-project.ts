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
    rule: "PVIEW-001",
    scenario: "lead-reads-its-project",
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
      const { turn } = await waitForTurn(
        client,
        sessionId,
        new Set(),
        text,
        abort,
        `the turn for "${text}" to complete`,
      )
      return replyText(turn)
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
    const inIt = { projectId: project.projectId, agent: "codex" } as const

    const quiet = await newChat(client, inIt)
    await codex.queueTurn({ steps: [say("The invoices are sorted."), end] })
    await says(quiet.sessionId, "sort the invoices")
    const asking = await newChat(client, inIt)
    await codex.queueTurn({
      steps: [
        uses(
          "ask_owner",
          {
            question: "Ship the new checkout?",
            choices: [
              { label: "Ship", consequence: "It goes out today." },
              { label: "Wait", consequence: "It stays as it is." },
            ],
            recommended: 0,
            reason: "Its tests pass.",
          },
          "asked",
        ),
        say("Waiting for you."),
        end,
      ],
    })
    await says(asking.sessionId, "ship the checkout")
    const outside = await newChat(client, { agent: "codex" })
    await codex.queueTurn({ steps: [say("Nothing to do with it."), end] })
    await says(outside.sessionId, "a chat of its own")

    await newChat(client, { projectId: project.projectId, sessionId: leadId })
    const readBy = async (chatId: string, agent: typeof claude) => {
      const answers: Record<string, unknown>[] = []
      for (const [tool, args] of [
        ["whoami", {}],
        ["list_threads", {}],
        ["read_transcript", { threadId: quiet.sessionId }],
        ["read_transcript", { threadId: outside.sessionId }],
      ] as const) {
        await agent.queueTurn({
          steps: [uses(tool, args, "read"), say("${read}"), end],
        })
        answers.push(
          JSON.parse(await says(chatId, `${tool} ${answers.length}`)) as Record<
            string,
            unknown
          >,
        )
      }
      return answers
    }
    const [identity, listed, transcript, refused] = await readBy(leadId, claude)
    assert.deepEqual(identity?.project, {
      projectId: project.projectId,
      name: "Checkout",
      leads: true,
      leadThreadId: leadId,
    })
    assert.equal(identity?.ownerStartedTurn, true)
    const threads = listed?.threads as {
      threadId: string
      state: string
      questions?: string[]
      you?: true
    }[]
    assert.deepEqual(
      threads.map(({ threadId, state }) => [threadId, state]),
      [
        [asking.sessionId, "waiting"],
        [leadId, "working"],
        [quiet.sessionId, "idle"],
      ],
    )
    assert.deepEqual(threads[0]?.questions, ["Ship the new checkout?"])
    assert.equal(threads[1]?.you, true)
    const [turn] = transcript?.items as { said: string; reply: string }[]
    assert.equal(turn?.said, "sort the invoices")
    assert.equal(turn?.reply, "The invoices are sorted.")
    assert.match(String(refused?.error), /^not_in_your_project/)

    const [other, notLead, own, notRead] = await readBy(quiet.sessionId, codex)
    assert.equal((other?.project as { leads: boolean }).leads, false)
    assert.match(String(notLead?.error), /^not_the_lead/)
    const [ownTurn] = own?.items as { said: string }[]
    assert.match(String(ownTurn?.said), /^read_transcript/)
    assert.match(String(notRead?.error), /^not_in_your_project/)
  },
)
