import assert from "node:assert/strict"
import {
  chmodSync,
  existsSync,
  lstatSync,
  mkdirSync,
  readFileSync,
  symlinkSync,
  writeFileSync,
} from "node:fs"
import { basename, isAbsolute, join } from "node:path"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chat, openChat } from "../pages/chat.ts"
import { replyText, seedConversation, sendFromDock, waitForTurn } from "../turns.ts"

type RuntimeConfig = {
  command?: string
  stagedRuntime?: string[]
}

function moveStagedRuntime(configPath: string, staged: string): void {
  const config = JSON.parse(readFileSync(configPath, "utf8")) as {
    agents?: { selected?: string; runtimes?: Record<string, RuntimeConfig> }
  }
  const selected = config.agents?.selected
  const runtimes = config.agents?.runtimes
  const runtime =
    runtimes !== undefined && selected !== undefined && Object.hasOwn(runtimes, selected)
      ? runtimes[selected]
      : undefined
  assert.ok(runtime, `missing selected runtime in ${configPath}`)
  let n = 0
  const wrapScript = (target: string) => {
    const dest = join(staged, `${n++}-${basename(target)}`)
    writeFileSync(
      dest,
      `import { spawnSync } from "node:child_process"\nimport { realpathSync } from "node:fs"\nconst result = spawnSync(realpathSync(process.execPath), [${JSON.stringify(target)}, ...process.argv.slice(2)], { stdio: "inherit" })\nprocess.exit(result.status ?? 1)\n`,
    )
    return dest
  }
  const relocate = (entry: string) => {
    if (!isAbsolute(entry) || !existsSync(entry)) return entry
    if (lstatSync(entry).isDirectory()) return entry
    if (/\.(?:mjs|cjs|js)$/.test(entry)) return wrapScript(entry)
    const dest = join(staged, `${n++}-${basename(entry)}`)
    symlinkSync(entry, dest)
    return dest
  }
  if (runtime.command) runtime.command = relocate(runtime.command)
  if (runtime.stagedRuntime) runtime.stagedRuntime = runtime.stagedRuntime.map(relocate)
  writeFileSync(configPath, JSON.stringify(config))
  chmodSync(configPath, 0o600)
}

export default story(
  {
    rule: "TURN-004",
    scenario: "gateway-restarts-on-moved-runtime",
    needs: ["world.local", "agent.mock", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    assert.ok(world.gateway)
    const client = await people.owner.app()
    const codex = world.agent("codex")
    const { conversationId } = await seedConversation(
      client,
      (turn) => codex.queueTurn(turn),
      "codex",
      "seed runtime drift conversation",
      abort,
    )

    const beforeWindow = await people.owner.window("chromium")
    try {
      await openChat(beforeWindow.page, conversationId)
      assert.deepEqual(beforeWindow.errors(), [])
    } finally {
      await beforeWindow.close()
    }

    const driftedTmp = join(world.server.directory, "drift-tmp")
    const stagedRuntime = join(world.server.directory, "drift-runtime")
    mkdirSync(driftedTmp, { recursive: true })
    mkdirSync(stagedRuntime, { recursive: true })
    const configPath = join(world.gateway.namespace, "config.json")
    const driftedPath = `/opt/homebrew/bin:${process.env.PATH ?? ""}`

    await world.server.restart({
      env: {
        NESSA_AGENT_PATH: driftedPath,
        PATH: driftedPath,
        TMPDIR: driftedTmp,
      },
      whileStopped: () => moveStagedRuntime(configPath, stagedRuntime),
    })

    const afterClient = await people.owner.connect({ app: true })
    const afterWindow = await people.owner.window("chromium")
    try {
      const dock = await openChat(afterWindow.page, conversationId)
      await codex.queueTurn({
        steps: [{ do: "text", chunks: ["Answered after runtime drift."] }, { do: "end" }],
      })
      const followUp = "send after runtime moved and gateway restarted"
      const seen = await sendFromDock(afterClient, conversationId, dock, followUp)
      const { turn } = await waitForTurn(
        afterClient,
        conversationId,
        seen,
        followUp,
        abort,
        "follow-up turn to complete after runtime drift",
      )
      assert.equal(turn.status, "completed")
      assert.ok(replyText(turn).includes("Answered after runtime drift."))

      const pane = afterWindow.page.locator(chat.focusedPane)
      await waitFor(
        async () =>
          (await pane.count()) > 0
            ? ((await pane.textContent({ timeout: 1_000 }).catch(() => "")) ?? "")
            : "",
        (text) => text.includes("Answered after runtime drift."),
        abort,
        "follow-up reply after drift to appear in window",
      )
      assert.deepEqual(afterWindow.errors(), [])
    } finally {
      await afterWindow.close()
      afterClient.close()
    }
  },
)
