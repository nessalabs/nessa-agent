import assert from "node:assert/strict"
import { gateway, mock, openSettings, story, waitFor } from "../../src/index.ts"
import {
  AWAY_WORK,
  TOLD,
  agentTool,
  filesWith,
  withOtherMachines,
} from "../away-threads.ts"

const KEY = "sk-ant-made-up-0123456789-the-first"
const NEXT_KEY = "sk-ant-made-up-0123456789-the-second"
const ROW = '[data-setting="away-keys"]'
const tailOf = (key: string) => `ANTHROPIC_API_KEY:${key.slice(-4)}`

export default story(
  {
    rule: "THREADKEY-007",
    scenario: "a-key-from-settings-runs-a-thread-elsewhere",
    needs: ["world.local", "world.window.chromium", "agent.mock", "agent.mock.claude"],
    world: {
      gateway: gateway.local(),
      agents: { codex: mock.codex(), claude: mock.claude() },
    },
  },
  (context) =>
    withOtherMachines(context, async ({ ask, claude, client, cloud }) => {
      const { abort, people, world } = context
      const [refused] = await ask("start a thread before a key is saved", [
        agentTool("create_thread", "lost", { ...AWAY_WORK, where: "new" }),
        { do: "text", chunks: [TOLD, "${lost.error}"] },
      ])
      assert.match(refused, /Add Claude.*key in Settings under Accounts/)
      assert.deepEqual(cloud.machines(), [])

      const window = await people.owner.window("chromium")
      const { page } = window
      await openSettings(page, abort, "Accounts")
      const rowSays = (state: string) =>
        waitFor(
          async () => {
            const row = page.locator(ROW)
            return (await row.count()) > 0 ? row.getAttribute("data-away-key") : null
          },
          (shown) => shown === state,
          abort,
          `the key's row to be ${state}`,
        )
      await rowSays("missing")
      await page.locator('[data-away-key-action="add"]').click()
      const dialog = page.locator("[data-away-key-dialog]")
      await dialog.getByLabel("API key").fill(KEY)
      await dialog.getByRole("button", { name: "Connect Claude", exact: true }).click()
      await rowSays("saved")
      assert.equal(await dialog.count(), 0)
      assert.ok(!(await page.content()).includes(KEY))

      await claude.queueTurn({
        steps: [
          {
            do: "run",
            title: "Look at the sign-in",
            script: 'printf %s "$ANTHROPIC_API_KEY"',
            save: "key",
          },
          { do: "text", chunks: ["${session.signInTails} says ${key.stdout}"] },
          { do: "end" },
        ],
      })
      const waits = agentTool("subscribe", "waited", {
        threadId: "${thread.threadId}",
        executionId: "${thread.executionId}",
      })
      const [threadId, first] = await ask("start a thread on a new machine", [
        agentTool("create_thread", "thread", { ...AWAY_WORK, where: "new" }),
        waits,
        { do: "text", chunks: [TOLD, "${thread.threadId} | ${waited.turn.reply}"] },
      ])
      assert.ok(first.includes(tailOf(KEY)), first)
      assert.ok(first.includes(`says ${"*".repeat(KEY.length)}`), first)

      await client.agents.setAwayKey({ agent: "claude", key: NEXT_KEY })
      await claude.queueTurn({
        steps: [{ do: "text", chunks: ["${session.signInTails}"] }, { do: "end" }],
      })
      const [second] = await ask("send a message right after the key changed", [
        agentTool("send_message", "sent", { threadId, message: "and once more" }),
        agentTool("subscribe", "waited", {
          threadId,
          executionId: "${sent.executionId}",
        }),
        { do: "text", chunks: [TOLD, "${waited.turn.reply}"] },
      ])
      assert.ok(second.includes(tailOf(NEXT_KEY)), second)

      assert.ok(world.gateway)
      for (const key of [KEY, NEXT_KEY])
        assert.deepEqual(filesWith(world.gateway.directory, key), [])
      assert.deepEqual(filesWith(cloud.environment.NESSA_CLOUD_BOX_HOST, NEXT_KEY), [])

      await page.locator('[data-away-key-action="remove"]').click()
      await rowSays("missing")
      assert.deepEqual((await client.agents.listAwayKeys()).items, [
        { agent: "claude", saved: false },
      ])
      assert.deepEqual(window.errors(), [])
    }),
)
