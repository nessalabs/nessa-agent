import assert from "node:assert/strict"
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { repoRoot } from "../../src/capabilities.ts"
import { gateway, realCli, story, waitFor } from "../../src/index.ts"
import { isTurn, toolResults, withScriptedModel } from "../real-claude.ts"
import { replyText } from "../turns.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

const HOOK_CMD = join(repoRoot, "crates/nessa-acp/tests/acp/contracts/hook_cmd.py")

function readHookEvents(logPath: string): readonly Record<string, unknown>[] {
  if (!existsSync(logPath)) return []
  return readFileSync(logPath, "utf8")
    .split("\n")
    .filter(Boolean)
    .map((line) => JSON.parse(line) as Record<string, unknown>)
}

export default story(
  {
    rule: "AGENT-003",
    scenario: "real-cli-hook-behavior",
    needs: ["world.local", "agent.realCli"],
    world: {
      gateway: gateway.local(),
      agents: { claude: realCli.claude() },
    },
  },
  async ({ world, people, abort }) => {
    assert.ok(world.gateway)
    assert.ok(existsSync(HOOK_CMD), `missing hook_cmd.py at ${HOOK_CMD}`)

    const workspace = join(world.gateway.directory, "workspace")
    const claudeDir = join(workspace, ".claude")
    const logPath = join(world.server.directory, "hook-events.jsonl")
    const sentinelPath = join(world.server.directory, "hook-sentinel")
    mkdirSync(claudeDir, { recursive: true })
    writeFileSync(
      join(claudeDir, "settings.json"),
      JSON.stringify({
        hooks: {
          PreToolUse: [
            {
              matcher: ".*",
              hooks: [
                {
                  type: "command",
                  command: `python3 ${JSON.stringify(HOOK_CMD)} --source project ${JSON.stringify(logPath)} record ${JSON.stringify(sentinelPath)}`,
                },
              ],
            },
          ],
        },
      }),
    )

    let toolAnswers = 0
    await withScriptedModel(
      world,
      (request) => {
        toolAnswers += toolResults(request)
        const probe = /List files for the [a-z-]+ probe/.test(request.text)
        return !probe || !isTurn(request) || toolResults(request) > 0
          ? { text: "done" }
          : { text: "Looking.", tools: [{ name: "Glob", input: { pattern: "*" } }] }
      },
      async () => {
        const client = await people.owner.connect()
        try {
          const runClaudeTurn = async (prompt: string) => {
            const { sessionId: conversationId } = await newChat(client, {
              agent: "claude",
              approvalMode: "full",
            })
            const answersBefore = toolAnswers
            await sendText(client, conversationId, prompt)
            const turn = await waitFor(
              async () => {
                const view = await client.sessions.get({ sessionId: conversationId })
                const match = view.messages.find((each) => each.userText === prompt)
                if (match?.status === "failed" || match?.status === "cancelled") {
                  throw new Error(
                    `real CLI hook turn ${match.status}: ${match.error ?? "unknown error"}`,
                  )
                }
                return match
              },
              (match) => match?.status === "completed",
              abort,
              "real CLI hook behavior turn to complete",
            )
            assert.ok(turn)
            assert.ok(replyText(turn).trim().length > 0)
            assert.ok(toolAnswers > answersBefore, "the turn ran its tool")
          }

          await runClaudeTurn("List files for the first-start probe and reply done.")
          assert.ok(
            readHookEvents(logPath).some((event) => event.event === "PreToolUse"),
            "a first start, with no saved choice, runs project hooks",
          )

          await client.agents.setNativeHooks(
            { agent: "claude", enabled: false },
            { requestId: "eval-native-hooks-off" },
          )
          const seenWhileOn = readHookEvents(logPath).length
          await runClaudeTurn("List files for the suppressed probe and reply done.")
          assert.equal(
            readHookEvents(logPath).length,
            seenWhileOn,
            "with native hooks off the launch must suppress project PreToolUse hooks",
          )

          await client.agents.setNativeHooks(
            { agent: "claude", enabled: true },
            { requestId: "eval-native-hooks-on" },
          )

          await runClaudeTurn("List files for the native-hooks probe and reply done.")
          const events = readHookEvents(logPath).slice(seenWhileOn)
          assert.ok(
            events.some(
              (event) => event.hook_source === "project" && event.event === "PreToolUse",
            ),
            `expected project PreToolUse hook event in ${logPath}, got ${JSON.stringify(events)}`,
          )
        } finally {
          client.close()
        }
      },
    )
  },
)
