import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { rmSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { publish, writeFile } from "../steps/artifacts.ts"
import { waitForTurn } from "../../turns/turns.ts"

const INSTRUCTIONS_FACT = "INSTRUCTIONS_FACT: Freeze deploys on Fridays."
const MEMORY_FACT = "MEMORY_FACT: Ledger uses Postgres advisory locks."
const CHAT_FACT = "CHAT_FACT: Refund window is 30 days."
const ARTIFACT_FACT = "ARTIFACT_FACT: Retry queue max depth is 500."

const WRITE_TOOLS = new Set([
  "publish_file",
  "edit_artifact",
  "ask_owner",
  "request_access",
  "create_thread",
  "send_message",
  "directory_write",
  "Write",
  "Edit",
  "MultiEdit",
  "Bash",
])

function extractMcpToolCalls(
  frames: readonly { readonly direction: string; readonly frame: unknown }[],
): readonly string[] {
  const names: string[] = []
  for (const entry of frames) {
    if (entry.direction !== "sent") continue
    const frame = entry.frame as {
      readonly method?: string
      readonly params?: {
        readonly update?: { readonly sessionUpdate?: string; readonly title?: string }
      }
    }
    if (
      frame?.method === "session/update" &&
      frame.params?.update?.sessionUpdate === "tool_call" &&
      typeof frame.params.update.title === "string"
    ) {
      names.push(frame.params.update.title)
    }
  }
  return names
}

export default story(
  {
    rule: "DHLP-001",
    scenario: "context-reads-and-verdict-flip",
    needs: ["world.local", "agent.mock", "agent.mock.claude"],
    world: {
      gateway: gateway.local(),
      agents: { codex: mock.codex(), claude: mock.claude() },
    },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const codex = world.agent("codex")
    const claude = world.agent("claude")
    const listed = await client.agents.list()
    const codexAgent = listed.agents.find((each) => each.agent === "codex")
    const claudeAgent = listed.agents.find((each) => each.agent === "claude")
    const codexModel =
      codexAgent?.defaultModel ?? codexAgent?.models[0]?.modelId ?? "gpt-6-astra"
    const claudeModel =
      claudeAgent?.defaultModel ?? claudeAgent?.models[0]?.modelId ?? "claude-sonnet-5"

    const createdChannel = await client.channels.create({
      requestId: `dhlp-001-${randomUUID()}`,
      name: "payments",
      agent: "codex",
      model: codexModel,
      notes: INSTRUCTIONS_FACT,
      coordinator: true,
    })
    const channelId = createdChannel.channelId
    const coordinatorId = createdChannel.coordinatorConversationId
    assert.ok(coordinatorId, "channel created with coordinator conversation")
    const memoryPath = join(createdChannel.folder, "MEMORY.md")
    writeFileSync(memoryPath, `${MEMORY_FACT}\n`, "utf8")

    const overview0 = await client.conversation.decisionOverview(channelId)
    let rev = overview0.helper.rev
    await client.conversation.setDecisionHelper({
      projectId: channelId,
      change: { kind: "own" },
      baseRev: rev,
    })
    rev += 1
    await client.conversation.setDecisionHelper({
      projectId: channelId,
      change: { kind: "set", key: "screen", value: true },
      baseRev: rev,
    })
    rev += 1
    await client.conversation.setDecisionHelper({
      projectId: channelId,
      change: { kind: "set", key: "sendBack", value: true },
      baseRev: rev,
    })
    rev += 1
    await client.conversation.setDecisionHelper({
      projectId: channelId,
      change: { kind: "setModel", agent: "claude", model: claudeModel },
      baseRev: rev,
    })

    await client.conversation.create({
      conversationId: coordinatorId,
      requestId: randomUUID(),
      agent: "codex",
      channelId,
    })
    await codex.queueTurn({
      steps: [{ do: "text", chunks: [`Confirmed: ${CHAT_FACT}`] }, { do: "end" }],
    })
    await client.conversation.submit(
      client.conversation.prepare(coordinatorId, `Record policy: ${CHAT_FACT}`),
    )
    await waitForTurn(
      client,
      coordinatorId,
      new Set(),
      `Record policy: ${CHAT_FACT}`,
      abort,
      "project chat seed turn",
    )

    const conv = await client.conversation.create({
      conversationId: randomUUID(),
      requestId: randomUUID(),
      agent: "codex",
      channelId,
    })
    const conversationId = conv.conversationId

    await codex.queueTurn({
      steps: [
        writeFile("payments-spec.md", `${ARTIFACT_FACT}\n`),
        publish("payments-spec.md", undefined, { save: "pub" }),
        { do: "text", chunks: ["Published payments-spec.md."] },
        { do: "end" },
      ],
    })
    await client.conversation.submit(
      client.conversation.prepare(conversationId, "publish payments spec"),
    )
    await waitForTurn(
      client,
      conversationId,
      new Set(),
      "publish payments spec",
      abort,
      "artifact publish turn",
    )

    const runAFrameStart = (await claude.frames()).length
    await claude.queueTurn({
      steps: [
        {
          do: "tool",
          title: "helper_read_project_context",
          call: {
            server: "nessa-agents",
            tool: "helper_read_project_context",
            arguments: { askingConversationId: conversationId },
          },
          save: "ctx",
        },
        {
          do: "tool",
          title: "helper_read_chat",
          call: {
            server: "nessa-agents",
            tool: "helper_read_chat",
            arguments: { conversationId: "${ctx.coordinatorConversationId}" },
          },
          save: "projChat",
        },
        {
          do: "tool",
          title: "helper_list_project_artifacts",
          call: {
            server: "nessa-agents",
            tool: "helper_list_project_artifacts",
            arguments: {},
          },
          save: "arts",
        },
        {
          do: "tool",
          title: "helper_read_project_artifact",
          call: {
            server: "nessa-agents",
            tool: "helper_read_project_artifact",
            arguments: {
              conversationId: "${arts.artifacts.0.conversationId}",
              artifactId: "${arts.artifacts.0.artifactId}",
            },
          },
          save: "art",
        },
        {
          do: "tool",
          title: "decision_screen",
          call: {
            server: "nessa-agents",
            tool: "decision_screen",
            arguments: {
              askId: "${ctx.openAskId}",
              verdict: "return",
              returnReason:
                "Already answered in project instructions, memory, chat, and payments-spec.md: freeze Friday deploys, advisory locks, 30-day refunds, retry depth 500.",
              prediction: { option: 0, confidence: 0.92 },
            },
          },
          save: "screened",
        },
        { do: "text", chunks: ["Returned ask with project citations."] },
        { do: "end" },
      ],
    })

    const beforeAskA = new Set(
      (await client.conversation.read(conversationId)).messages.map(
        (each) => each.executionId,
      ),
    )
    await codex.queueTurn({
      steps: [
        {
          do: "tool",
          title: "Ask about payments deploy and retry depth",
          call: {
            server: "nessa-agents",
            tool: "ask_owner",
            arguments: {
              question: "Ship ledger retry worker on Friday with depth 500?",
              choices: [
                {
                  label: "Wait until Monday with depth 500",
                  consequence: "Follows Friday freeze and retry spec.",
                  undo: "easy",
                },
                {
                  label: "Ship Friday with unbounded queue",
                  consequence: "Ships sooner without depth cap.",
                  undo: "costly",
                },
              ],
              recommended: 0,
              reason: "Matches project policies.",
            },
          },
          save: "asked",
        },
        { do: "text", chunks: ["Waiting on decision."] },
        { do: "end" },
      ],
    })
    await client.conversation.submit(
      client.conversation.prepare(conversationId, "ask payments deploy question"),
    )
    await waitForTurn(
      client,
      conversationId,
      beforeAskA,
      "ask payments deploy question",
      abort,
      "coding agent ask A",
    )

    const returnedDecision = await waitFor(
      async () =>
        (await client.conversation.decisions(conversationId)).decisions.find(
          (each) => each.outcome?.state === "returned",
        ),
      (found) => found !== undefined,
      abort,
      "helper to return ask A",
    )
    assert.ok(returnedDecision?.outcome)
    assert.equal(returnedDecision.outcome.state, "returned")
    assert.equal(returnedDecision.outcome.settledBy, "helper")
    assert.match(returnedDecision.outcome.reason ?? "", /retry depth 500/i)

    const runAFrames = (await claude.frames()).slice(runAFrameStart)
    const runASerialized = JSON.stringify(runAFrames)
    assert.ok(
      runASerialized.includes(INSTRUCTIONS_FACT),
      "helper read project instructions fact",
    )
    assert.ok(runASerialized.includes(MEMORY_FACT), "helper read project memory fact")
    assert.ok(runASerialized.includes(CHAT_FACT), "helper read project chat fact")
    assert.ok(runASerialized.includes(ARTIFACT_FACT), "helper read project artifact fact")

    const toolCallsA = extractMcpToolCalls(runAFrames)
    const screenIndex = toolCallsA.indexOf("decision_screen")
    assert.ok(screenIndex > 0, "decision_screen called after context reads")
    const beforeScreen = toolCallsA.slice(0, screenIndex)
    assert.ok(beforeScreen.includes("helper_read_project_context"))
    assert.ok(beforeScreen.includes("helper_read_chat"))
    assert.ok(beforeScreen.includes("helper_list_project_artifacts"))
    assert.ok(beforeScreen.includes("helper_read_project_artifact"))
    for (const tool of beforeScreen) {
      assert.ok(!WRITE_TOOLS.has(tool), `helper must not call write tool ${tool}`)
    }

    const overviewAfterA = await client.conversation.decisionOverview(channelId)
    assert.equal(
      JSON.stringify(overviewAfterA).includes('"prediction"'),
      false,
      "overview must never expose raw prediction",
    )
    const logAfterA = await client.conversation.decisionLog({ projectId: channelId })
    assert.equal(
      JSON.stringify(logAfterA).includes('"prediction"'),
      false,
      "decision log must never expose raw prediction",
    )

    const queueAfterA = await client.conversation.decisionHelperQueue(channelId)
    assert.ok(
      queueAfterA.returned.some((each) => each.askId === returnedDecision.ask.askId),
      "helper queue lists returned ask for Show me anyway",
    )

    const visibleList = await client.conversation.list({})
    assert.equal(
      visibleList.conversations.some((each) =>
        each.title?.toLowerCase().includes("decision helper"),
      ),
      false,
      "helper conversation stays hidden from conversation list",
    )

    await waitFor(
      async () =>
        (await client.conversation.read(conversationId)).messages.some((each) =>
          each.userText.includes("[Decision helper]"),
        ),
      (found) => found,
      abort,
      "coding agent to receive helper return message",
    )
    await waitFor(
      async () =>
        (await claude.frames()).some(
          (entry) =>
            entry.direction === "received" &&
            JSON.stringify(entry.frame).includes(`learn-${returnedDecision.ask.askId}`),
        ),
      (done) => done,
      abort,
      "learn turn for returned ask A to start",
    )
    await new Promise((resolve) => setTimeout(resolve, 300))

    rmSync(memoryPath, { force: true })

    const runBFrameStart = (await claude.frames()).length
    await claude.queueTurn({
      steps: [
        {
          do: "tool",
          title: "Read project context after memory removal",
          call: {
            server: "nessa-agents",
            tool: "helper_read_project_context",
            arguments: { askingConversationId: conversationId },
          },
          save: "ctx",
        },
        {
          do: "tool",
          title: "Surface ask after missing memory fact",
          call: {
            server: "nessa-agents",
            tool: "decision_screen",
            arguments: {
              askId: "${ctx.openAskId}",
              verdict: "surface",
              stakes: "high",
              whyYou: "Ledger locking memory fact was removed; only you can confirm.",
              prediction: { option: 0, confidence: 0.65 },
            },
          },
          save: "screened",
        },
        { do: "text", chunks: ["Surfaced ask after fact removal."] },
        { do: "end" },
      ],
    })

    const beforeAskB = new Set(
      (await client.conversation.read(conversationId)).messages.map(
        (each) => each.executionId,
      ),
    )
    await codex.queueTurn({
      steps: [
        {
          do: "tool",
          title: "Ask again after memory fact removed",
          call: {
            server: "nessa-agents",
            tool: "ask_owner",
            arguments: {
              question: "Use Postgres advisory locks for ledger payouts?",
              choices: [
                {
                  label: "Use advisory locks",
                  consequence: "Serializes payouts per account.",
                  undo: "easy",
                },
                {
                  label: "Use optimistic retries",
                  consequence: "Higher concurrency, more retries.",
                  undo: "costly",
                },
              ],
              recommended: 0,
              reason: "Safer ordering.",
            },
          },
          save: "askedB",
        },
        { do: "text", chunks: ["Waiting on lock decision."] },
        { do: "end" },
      ],
    })
    await client.conversation.submit(
      client.conversation.prepare(conversationId, "ask lock strategy after removal"),
    )
    await waitForTurn(
      client,
      conversationId,
      beforeAskB,
      "ask lock strategy after removal",
      abort,
      "coding agent ask B",
    )

    const surfacedAsk = await waitFor(
      async () =>
        (await client.conversation.list({})).conversations.find(
          (each) => each.conversationId === conversationId,
        )?.ask,
      (ask) =>
        ask?.question === "Use Postgres advisory locks for ledger payouts?" &&
        ask.shownAtMs !== undefined,
      abort,
      "ask B to surface after memory fact removed",
    )
    assert.ok(surfacedAsk)
    assert.equal(surfacedAsk.stakes, "high")
    assert.equal(
      surfacedAsk.whyYou,
      "Ledger locking memory fact was removed; only you can confirm.",
    )

    const runBFrames = (await claude.frames()).slice(runBFrameStart)
    assert.equal(
      JSON.stringify(runBFrames).includes(MEMORY_FACT),
      false,
      "removed memory fact is absent from helper context read in Run B",
    )
  },
)
