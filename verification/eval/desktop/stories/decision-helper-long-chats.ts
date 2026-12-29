import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story } from "../../src/index.ts"
import { waitForTurn } from "../../turns/turns.ts"
import {
  askOwnerTurn,
  newProjectChat,
  openScreenedProject,
  readContextStep,
  SCREEN_PROMPT,
  screeningTurn,
  screenStep,
  toolCalls,
  toolResult,
  waitForHelperTurn,
} from "../steps/decision-helper.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

const LONG = "The refund ledger keeps one row for each payout. ".repeat(420)

const ASK = {
  question: "Which lock should ledger payouts take?",
  choices: [
    { label: "Advisory locks", consequence: "One payout at a time.", undo: "easy" },
    { label: "Optimistic retries", consequence: "More retries.", undo: "costly" },
  ],
  recommended: 0,
  reason: "Safer ordering.",
} as const

export default story(
  {
    rule: "DHLP-015",
    scenario: "long-chats-still-answered",
    needs: ["world.local", "agent.mock", "agent.mock.claude", "agent.mock.opencode"],
    world: {
      gateway: gateway.local(),
      agents: {
        codex: mock.codex(),
        claude: mock.claude(),
        opencode: mock.opencode(),
      },
    },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const codex = world.agent("codex")
    const claude = world.agent("claude")
    const lead = world.agent("opencode")
    const { projectId, coordinatorId } = await openScreenedProject(client, {
      coordinator: true,
    })
    assert.ok(coordinatorId, "the project has a project chat")
    await newChat(client, {
      sessionId: coordinatorId,
      requestId: randomUUID(),
      agent: "opencode",
      projectId: projectId,
    })
    const asking = await newProjectChat(client, codex, projectId, abort)
    for (const [chat, agent] of [
      [coordinatorId, lead],
      [asking, codex],
    ] as const) {
      await agent.queueTurn({
        steps: [{ do: "text", chunks: [LONG] }, { do: "end" }],
      })
      await sendText(client, chat, "explain it")
      await waitForTurn(client, chat, new Set(), "explain it", abort, "a long reply")
    }

    await claude.queueTurn(
      screeningTurn([
        readContextStep(asking),
        screenStep({ verdict: "surface", stakes: "high", whyYou: "Nothing says." }),
        { do: "end" },
      ]),
    )
    await codex.queueTurn(askOwnerTurn(ASK))
    await sendText(client, asking, "ask which lock")
    const { frames } = await waitForHelperTurn(claude, SCREEN_PROMPT, abort)

    const calls = toolCalls(frames)
    const context = toolResult(calls, "helper_read_project_context")
    assert.equal(context.error, undefined, "the helper gets its context, not an error")
    const truncated = context.truncated as readonly string[]
    assert.ok(truncated.length > 0, "it says what was cut")
    for (const part of ["projectChat", "askingChat"]) {
      const turns = context[part] as readonly { readonly said: string }[]
      assert.ok(turns.length > 0, `${part} keeps its newest turn`)
    }
    const inProject = context.projectChat as readonly { readonly reply: string }[]
    assert.ok(
      inProject.some(({ reply }) => reply.startsWith("The refund ledger")),
      "the project chat's long reply is shortened, not left out",
    )
    assert.equal(toolResult(calls, "decision_screen").status, "surfaced")
  },
)
