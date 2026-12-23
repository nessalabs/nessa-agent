import assert from "node:assert/strict"
import { chmodSync, mkdirSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import type { Locator, Page } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openChat } from "../pages/chat.ts"
import { STEP_MS, seedConversation, sendFromDock, waitForTurn } from "../turns.ts"

const PARENT_TOOL_TITLE = "Agent: background researcher"
const SUBAGENT_TOOL_TITLE = "Read src/subagent-target.rs"
const REPLY_FIRST_HALF = "The background researcher is running and this sentence "
const REPLY_SECOND_HALF = "continues cleanly without breaking."
const FULL_REPLY = `${REPLY_FIRST_HALF}${REPLY_SECOND_HALF}`

type RuntimeConfig = {
  command?: string
  args?: string[]
}

function wrapClaudeWithSubagentMeta(namespace: string): void {
  const configPath = join(namespace, "config.json")
  const config = JSON.parse(readFileSync(configPath, "utf8")) as {
    agents?: { runtimes?: Record<string, RuntimeConfig> }
  }
  const runtimes = config.agents?.runtimes
  const runtime =
    runtimes !== undefined && Object.hasOwn(runtimes, "claude")
      ? runtimes.claude
      : undefined
  assert.ok(runtime?.command, `missing claude runtime command in ${configPath}`)
  const folder = join(namespace, "claude-subagent-wrapper")
  mkdirSync(folder, { recursive: true })
  const wrapper = join(folder, "claude-proxy.mjs")
  const script = [
    `#!${process.execPath}`,
    'import { spawn } from "node:child_process"',
    `const target = ${JSON.stringify(runtime.command)}`,
    `const parentTitle = ${JSON.stringify(PARENT_TOOL_TITLE)}`,
    `const childTitle = ${JSON.stringify(SUBAGENT_TOOL_TITLE)}`,
    'const child = spawn(target, process.argv.slice(2), { stdio: ["pipe", "pipe", "inherit"] })',
    "process.stdin.pipe(child.stdin)",
    'for (const sig of ["SIGTERM", "SIGINT"]) {',
    "  process.on(sig, () => child.kill(sig))",
    "}",
    "let parentToolCallId = null",
    'let buffer = ""',
    'child.stdout.setEncoding("utf8")',
    "function transformLine(line) {",
    "  try {",
    "    const msg = JSON.parse(line)",
    '    const update = msg && msg.method === "session/update" ? msg.params?.update : null',
    '    if (update && update.sessionUpdate === "tool_call" && typeof update.toolCallId === "string") {',
    "      if (update.title === parentTitle) {",
    "        parentToolCallId = update.toolCallId",
    "      } else if (update.title === childTitle && parentToolCallId) {",
    "        const meta = update._meta && typeof update._meta === 'object' ? update._meta : {}",
    "        const claude = meta.claudeCode && typeof meta.claudeCode === 'object' ? meta.claudeCode : {}",
    "        update._meta = { ...meta, claudeCode: { ...claude, parentToolUseId: parentToolCallId } }",
    "        return JSON.stringify(msg)",
    "      }",
    "    }",
    "  } catch {}",
    "  return line",
    "}",
    'child.stdout.on("data", (chunk) => {',
    "  buffer += chunk",
    '  let newline = buffer.indexOf("\\n")',
    "  while (newline !== -1) {",
    "    const line = buffer.slice(0, newline)",
    "    buffer = buffer.slice(newline + 1)",
    '    process.stdout.write(transformLine(line) + "\\n")',
    '    newline = buffer.indexOf("\\n")',
    "  }",
    "})",
    'child.stdout.on("end", () => {',
    "  if (buffer.length > 0) process.stdout.write(transformLine(buffer))",
    "})",
    'child.on("close", (code) => process.exit(code ?? 1))',
    "",
  ].join("\n")
  writeFileSync(wrapper, script)
  chmodSync(wrapper, 0o755)
  runtime.command = wrapper
  writeFileSync(configPath, JSON.stringify(config))
  chmodSync(configPath, 0o600)
}

async function chooseTranscriptView(
  page: Page,
  label: "Compact" | "Detailed",
  abort: AbortSignal,
): Promise<Locator> {
  const pane = page
    .locator("[data-pane-key]")
    .filter({ has: page.locator(".workspace-conversation .workspace-dock") })
    .first()
  await pane.locator('[aria-label^="Pane Actions"]').click()
  const item = page.getByRole("menuitemradio", { name: label, exact: true })
  await item.waitFor()
  await item.click()
  const expected = label.toLowerCase()
  const transcript = pane.locator(".workspace-transcript")
  await waitFor(
    async () =>
      (await transcript.count()) === 0
        ? null
        : transcript.getAttribute("data-transcript-view"),
    (value) => value === expected,
    abort,
    `transcript view to switch to ${expected}`,
  )
  await waitFor(
    () => page.locator('[role="menu"]').count(),
    (count) => count === 0,
    abort,
    "pane actions menu to close",
  )
  return pane
}

export default story(
  {
    rule: "TURN-014",
    scenario: "subagent-tool-calls-do-not-split-reply",
    needs: ["world.local", "agent.mock", "agent.mock.claude", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    assert.ok(world.gateway, "the world has no local gateway")
    wrapClaudeWithSubagentMeta(world.gateway.namespace)
    await world.server.restart()

    const client = await people.owner.app()
    const claude = world.agent("claude")
    const { conversationId } = await seedConversation(
      client,
      (turn) => claude.queueTurn(turn),
      "claude",
      "seed subagent reply conversation",
      abort,
    )

    const window = await people.owner.window("chromium")
    try {
      const dock = await openChat(window.page, conversationId)
      await claude.queueTurn({
        steps: [
          { do: "tool", title: PARENT_TOOL_TITLE, kind: "other" },
          { do: "text", chunks: [REPLY_FIRST_HALF] },
          { do: "tool", title: SUBAGENT_TOOL_TITLE, kind: "read" },
          { do: "text", chunks: [REPLY_SECOND_HALF], continues: true },
          { do: "end" },
        ],
      })

      const prompt = "start background researcher and explain"
      const seen = await sendFromDock(client, conversationId, dock, prompt)
      const { turn } = await waitForTurn(
        client,
        conversationId,
        seen,
        prompt,
        abort,
        "subagent turn to complete",
      )
      assert.equal(turn.status, "completed")

      const view = await client.calls.sessions.get({ conversationId })
      const turnTools = (view.tools ?? []).filter(
        (tool) => tool.executionId === turn.executionId,
      )
      assert.equal(
        turnTools.length,
        1,
        `expected 1 top-level tool, got ${turnTools.length}`,
      )
      assert.equal(turnTools[0]?.title, PARENT_TOOL_TITLE)
      assert.equal(turnTools[0]?.steps?.length, 1)
      assert.equal(turnTools[0]?.steps?.[0]?.title, SUBAGENT_TOOL_TITLE)
      assert.equal(turnTools[0]?.steps?.[0]?.status, "completed")

      const rereadTurn = view.messages.find(
        (message) => message.executionId === turn.executionId,
      )
      assert.ok(rereadTurn, "completed turn missing on read")
      const textParts = (rereadTurn.parts ?? []).filter((part) => part.kind === "text")
      assert.equal(
        textParts.length,
        1,
        `expected 1 merged text part, got ${textParts.length}`,
      )
      assert.equal(textParts[0]?.text, FULL_REPLY)

      const agentMessage = window.page
        .locator('.workspace-message[data-role="agent"]')
        .last()
      await agentMessage.getByText(REPLY_SECOND_HALF).waitFor({ timeout: STEP_MS })

      const detailedSnapshot = await agentMessage.evaluate((element) => {
        const blocks = Array.from(
          element.querySelectorAll('[data-slot="reply-markdown"]'),
        )
        const paragraphs = blocks.flatMap((block) =>
          Array.from(block.querySelectorAll("p")).map((p) => p.textContent?.trim() ?? ""),
        )
        const traces = element.querySelectorAll(".workspace-work").length
        return { blockCount: blocks.length, paragraphs, traces }
      })
      assert.equal(detailedSnapshot.blockCount, 1)
      assert.deepEqual(detailedSnapshot.paragraphs, [FULL_REPLY])
      assert.equal(detailedSnapshot.traces, 1)

      const traceLine = agentMessage
        .locator('.workspace-work [data-slot="tool-trace-line"]')
        .first()
      await traceLine.click()
      const nested = agentMessage.locator("[data-subagent-steps]")
      await nested.waitFor({ timeout: STEP_MS })
      const nestedText = await nested.innerText()
      assert.ok(
        nestedText.includes(SUBAGENT_TOOL_TITLE),
        `expected nested subagent step ${SUBAGENT_TOOL_TITLE}, got ${JSON.stringify(nestedText)}`,
      )

      await chooseTranscriptView(window.page, "Compact", abort)
      const compactSnapshot = await agentMessage.evaluate((element) => {
        const blocks = Array.from(
          element.querySelectorAll('[data-slot="reply-markdown"]'),
        )
        const paragraphs = blocks.flatMap((block) =>
          Array.from(block.querySelectorAll("p")).map((p) => p.textContent?.trim() ?? ""),
        )
        const traces = element.querySelectorAll('[data-slot="tool-trace"]').length
        return { blockCount: blocks.length, paragraphs, traces }
      })
      assert.equal(compactSnapshot.blockCount, 1)
      assert.deepEqual(compactSnapshot.paragraphs, [FULL_REPLY])
      assert.equal(compactSnapshot.traces, 0)

      assert.deepEqual(window.errors(), [])
    } finally {
      await window.close()
    }
  },
)
