import assert from "node:assert/strict"
import { writeFileSync } from "node:fs"
import { join } from "node:path"
import { freePort } from "../../src/gateway-env.ts"
import {
  advancedMode,
  closeSettings,
  gateway,
  mock,
  story,
  waitFor,
} from "../../src/index.ts"
import {
  chatThatSaysItsFolder,
  projectOf,
  repository,
} from "../../turns/chats-with-a-base.ts"
import { runTurn } from "../artifacts.ts"
import { installLivePages } from "../linked-pages.ts"
import { workCardOf } from "../pages/work-card.ts"

export default story(
  {
    rule: "RUNAPP-005",
    scenario: "one-press-in-the-window",
    needs: [
      "world.local",
      "world.window.chromium",
      "world.window.host",
      "agent.mock",
      "agent.mock.claude",
    ],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const claude = world.agent("claude")
    const { folder, remove } = repository(world.id)
    try {
      const { sessionId, folder: worktree } = await chatThatSaysItsFolder(
        client,
        claude,
        {
          projectId: await projectOf(client, folder),
          base: { branch: "main", ownCopy: true },
        },
        abort,
      )
      writeFileSync(join(worktree, "a.txt"), "the chat's\n")

      const port = await freePort()
      const server = `require("http").createServer((_, to) => to.end(require("fs").readFileSync("a.txt"))).listen(${port}, "127.0.0.1")`
      const start = {
        do: "tool",
        title: "Start the shop",
        call: {
          server: "nessa-services",
          tool: "start",
          arguments: {
            name: "Shop",
            command: `'${process.execPath}' -e '${server}'`,
            port,
          },
        },
        save: "service",
      }
      await runTurn(client, claude, sessionId, "Run it.", [start], "It runs.", abort)
      const { items } = await client.services.list({ sessionId })
      const { serviceId } = items[0]!
      await client.services.stop({ sessionId, serviceId })

      const { page, errors } = await people.owner.window("chromium", { host: "desktop" })
      await advancedMode(page, abort)
      await closeSettings(page, abort)
      await installLivePages(page)
      const card = await workCardOf(page, "Base eval", "where are you?")
      await card.getByRole("button", { name: "Run app" }).click()
      await page.locator(`[data-live-page="http://localhost:${port}/"]`).waitFor()
      const answer = await fetch(`http://127.0.0.1:${port}/`)
      assert.equal(await answer.text(), "the chat's\n")

      await page.keyboard.press("Escape")
      await waitFor(
        () => card.locator("[data-run-app]").textContent(),
        (words) => words === "Open app",
        abort,
        "the button to open what runs",
      )
      const { messages } = await client.sessions.get({ sessionId })
      assert.equal(messages.length, 2, "nothing was asked of the agent")
      const [service] = (await client.services.list({ sessionId })).items
      assert.deepEqual([service?.run, service?.state], [2, "answering"])
      await client.services.stop({ sessionId, serviceId })
      assert.deepEqual(errors(), [])
    } finally {
      remove()
    }
  },
)
