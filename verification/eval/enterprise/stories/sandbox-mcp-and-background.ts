import assert from "node:assert/strict"
import { join } from "node:path"
import { repoRoot } from "../../src/capabilities.ts"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { prepareSandboxGateway } from "../sandbox-gateway.ts"

const MCP_SERVER = "mcptest"
const MCP_SCRIPT = join(repoRoot, "verification/eval/fixtures/mcp-server/server.mjs")

const TRACE_CALLS = [
  { tool: "report_rows", arguments: {}, status: "completed" },
  {
    tool: "link_resources",
    title:
      'Search "site:github.com/nessalabs/nessa-agent/issues startup problems must be handled by Nessa or explained in plain words crashes endless spinners"',
    arguments: {},
    status: "completed",
  },
  {
    tool: "always_fails",
    arguments: { reason: "eval sandbox trace" },
    status: "failed",
  },
] as const

export default story(
  {
    rule: "SBXLIFE-006",
    scenario: "sandbox-mcp-tools-and-background-task",
    needs: [
      "world.local",
      "world.window.chromium",
      "people.window",
      "agent.mock",
      "agent.mock.claude",
    ],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, seed, abort }) => {
    const stack = await prepareSandboxGateway({
      world,
      owner: people.owner,
      abort,
      mcpServers: [{ name: MCP_SERVER, command: process.execPath, args: [MCP_SCRIPT] }],
    })
    try {
      const claude = world.agent("claude")

      const initialPrompt = `sandbox mcp initial ${seed}`
      const initialReply = `sandbox-mcp-init-${seed}`
      await claude.queueTurn({
        steps: [{ do: "text", chunks: [initialReply] }, { do: "end" }],
      })
      const conversationId = await stack.startChat(initialPrompt, abort)
      const initialTurn = await stack.waitTurnSettled(
        conversationId,
        initialPrompt,
        abort,
      )
      assert.equal(initialTurn.status, "completed")
      await stack.waitTranscriptContains(initialReply, abort)

      const awake = await stack.waitSandbox(
        conversationId,
        (sandbox) => sandbox?.state === "awake",
        abort,
      )
      assert.equal(awake?.state, "awake")
      const generation = awake?.generation
      assert.ok(generation && generation > 0)

      const runTracedTurn = async (label: string) => {
        const promptText = `sandbox mcp trace ${label} ${seed}`
        const replyPrefix = `sandbox-mcp-traced-${label}-${seed}: `
        await claude.queueTurn({
          steps: [
            ...TRACE_CALLS.map((call) => ({
              do: "tool",
              title: "title" in call ? call.title : call.tool,
              call: {
                server: MCP_SERVER,
                tool: call.tool,
                arguments: call.arguments,
              },
            })),
            { do: "text", chunks: [replyPrefix, "${prompt.text}"] },
            { do: "end" },
          ],
        })
        await stack.typeInChat(conversationId, promptText, abort)
        const settled = await stack.waitTurnSettled(conversationId, promptText, abort)
        assert.equal(settled.status, "completed", `traced turn ${label} completed`)
        const view = await stack.client.calls.sessions.get({ conversationId })
        const tools = view.tools.filter(
          (tool) => tool.executionId === settled.executionId,
        )
        assert.equal(
          tools.length,
          TRACE_CALLS.length,
          `traced turn ${label} kept ${TRACE_CALLS.length} tool calls`,
        )
        for (const [index, tool] of tools.entries()) {
          assert.equal(
            tool.status,
            TRACE_CALLS[index]!.status,
            `${label} call ${index + 1} (${TRACE_CALLS[index]!.tool}) status`,
          )
        }
        await stack.waitTranscriptContains(`${replyPrefix}${promptText}`, abort)
      }

      await runTracedTurn("first")
      await runTracedTurn("second")

      const bgPrompt = `sandbox mcp background ${seed}`
      const bgFinishedReply = `sandbox-mcp-bg-finished-${seed}`
      await claude.queueTurn({
        steps: [
          {
            do: "tool",
            title: "mcp__nessa-background__start",
            call: {
              server: "nessa-background",
              tool: "start",
              arguments: {
                taskId: "${prompt.id}",
                command: "sleep 3; printf background-stress-output",
                timeoutSeconds: 30,
              },
            },
            save: "background",
          },
          { do: "text", chunks: ["Started background command."] },
          { do: "end" },
        ],
      })

      await stack.typeInChat(conversationId, bgPrompt, abort)
      const startedTurn = await stack.waitTurnSettled(conversationId, bgPrompt, abort)
      assert.equal(startedTurn.status, "completed", "background start turn completed")

      await claude.queueTurn({
        steps: [{ do: "text", chunks: [bgFinishedReply] }, { do: "end" }],
      })
      const task = await waitFor(
        async () => {
          const view = await stack.client.calls.sessions.get({ conversationId })
          const turn = view.messages.find((each) => each.userText === bgPrompt)
          const found = view.tools.find(
            (tool) => tool.executionId === turn?.executionId && tool.backgroundTaskId,
          )
          return found && found.status !== "running" ? found : null
        },
        (found) => found !== null,
        AbortSignal.any([abort, AbortSignal.timeout(120_000)]),
        "background command tool row to settle",
      )
      assert.ok(task)
      assert.equal(task.status, "completed")
      assert.ok(
        task.details.includes("background-stress-output"),
        `background task output: ${task.details}`,
      )
      await stack.waitTranscriptContains(bgFinishedReply, abort)

      const after = await stack.waitSandbox(conversationId, () => true, abort)
      assert.equal(after?.generation, generation, "tool turns stayed in same generation")

      const refusedStandIns = stack
        .log()
        .split("\n")
        .filter((line) => line.includes("refused an MCP stand-in"))
      assert.deepEqual(refusedStandIns, [], "gateway refused no MCP stand-in")
    } finally {
      await stack.close()
    }
  },
)
