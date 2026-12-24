import assert from "node:assert/strict"
import { chmodSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { repoRoot } from "../../src/capabilities.ts"
import { gateway, nessaClient, realCli, story, waitFor } from "../../src/index.ts"
import { isTurn, toolResults, withScriptedModel } from "../real-claude.ts"
import { newChat, preparedMessage } from "../../src/client-steps.ts"

const SERVER = "mcptest"
const CALLS = [
  { name: "report_rows" },
  { name: "link_resources" },
  { name: "rows.get", input: { id: 2 } },
  { name: "always_fails" },
  { name: "show_chart" },
]
const TERMINAL = new Set(["completed", "failed", "cancelled"])
const PROMPT = [
  "Call these five tools on the mcptest MCP server once each, in order:",
  "1. report_rows",
  "2. link_resources",
  '3. rows.get with {"id":2}',
  "4. always_fails",
  "5. show_chart",
  "Then summarize what happened.",
].join("\n")

function configureMcpTestServer(configPath: string): void {
  const config = JSON.parse(readFileSync(configPath, "utf8")) as {
    agents?: { mcpServers?: unknown[] }
  }
  assert.ok(config.agents, `missing agents config in ${configPath}`)
  config.agents.mcpServers = [
    {
      name: SERVER,
      command: process.execPath,
      args: [join(repoRoot, "verification/eval/fixtures/mcp-server/server.mjs")],
    },
  ]
  writeFileSync(configPath, JSON.stringify(config))
  chmodSync(configPath, 0o600)
}

export default story(
  {
    rule: "AGENT-008",
    scenario: "mcp-live-check-widgets",
    needs: ["world.local", "agent.realCli"],
    world: {
      gateway: gateway.local(),
      agents: { claude: realCli.claude() },
    },
  },
  async ({ world, people, abort }) => {
    assert.ok(world.gateway)
    const configPath = join(world.gateway.namespace, "config.json")

    await withScriptedModel(
      world,
      (request) => {
        const call = isTurn(request) ? CALLS[toolResults(request)] : undefined
        if (call === undefined) return { text: "Called all five." }
        const name = `mcp__${SERVER}__${call.name.replace(".", "_")}`
        return { text: "Next.", tools: [{ name, input: call.input }] }
      },
      async () => {
        const { permissionTargets } = await nessaClient()
        const client = await people.owner.connect()
        try {
          const { sessionId: conversationId } = await newChat(client, { agent: "claude" })
          const prepared = await preparedMessage(conversationId, PROMPT)
          await client.chat.send(prepared)

          const answered = new Set<string>()
          const finalView = await waitFor(
            async () => {
              const view = await client.sessions.get({ sessionId: conversationId })
              for (const entry of view.permissions) {
                if (answered.has(entry.reviewId)) continue
                const detail = await client.chat
                  .readReview({ sessionId: conversationId, reviewId: entry.reviewId })
                  .catch(() => null)
                if (!detail) continue
                const allow = detail.options.find((each) => each.effect === "allow")
                if (!allow) continue
                answered.add(entry.reviewId)
                const [target] = permissionTargets({
                  sessionId: conversationId,
                  permissions: [
                    {
                      reviewId: entry.reviewId,
                      turnId: detail.turnId,
                      permissionId: detail.permissionId,
                      options: detail.options,
                    },
                  ],
                })
                if (target) await client.chat.answerReview(target, allow.id)
              }
              const turn = view.messages.at(-1)
              return turn && TERMINAL.has(turn.status) ? view : null
            },
            (view) => view !== null,
            abort,
            "real harness MCP live-check turn to settle",
          )
          assert.ok(finalView)
          const lastTurn = finalView.messages.at(-1)
          assert.equal(lastTurn?.status, "completed")
          assert.ok(
            finalView.tools.some(
              (tool) =>
                tool.mcp?.server === SERVER &&
                tool.mcp?.tool === "show_chart" &&
                typeof tool.mcp?.resourceUri === "string",
            ),
            "show_chart must yield an MCP widget resourceUri in the conversation view",
          )
        } finally {
          client.close()
        }
      },
      () => configureMcpTestServer(configPath),
    )
  },
)
