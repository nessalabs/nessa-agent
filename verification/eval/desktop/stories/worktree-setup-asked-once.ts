import assert from "node:assert/strict"
import { existsSync, readFileSync } from "node:fs"
import { join } from "node:path"
import {
  advancedMode,
  gateway,
  mock,
  openSettingsTab,
  story,
  waitFor,
} from "../../src/index.ts"
import { settingsPanel } from "../../src/window-settings.ts"
import {
  chatThatSaysItsFolder,
  projectOf,
  repository,
} from "../../turns/chats-with-a-base.ts"

const files = {
  "package.json": JSON.stringify({
    name: "setup-eval",
    version: "1.0.0",
    scripts: {
      postinstall: "node -e \"require('fs').writeFileSync('ready.txt', 'ready')\"",
    },
  }),
  "package-lock.json": JSON.stringify({
    name: "setup-eval",
    version: "1.0.0",
    lockfileVersion: 3,
    requires: true,
    packages: { "": { name: "setup-eval", version: "1.0.0", hasInstallScript: true } },
  }),
}

export default story(
  {
    rule: "WTSETUP-009",
    scenario: "asked-once-then-ready",
    needs: ["world.local", "world.window.chromium", "agent.mock", "agent.mock.claude"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const { folder, commit, remove } = repository(world.id)
    commit(files)
    try {
      const projectId = await projectOf(client, folder)
      const chat = () =>
        chatThatSaysItsFolder(
          client,
          world.agent("claude"),
          { projectId, base: { branch: "main", ownCopy: true } },
          abort,
        )
      const first = await chat()

      const window = await people.owner.window("chromium")
      const page = window.page
      await page.getByText("Base eval", { exact: true }).first().click()
      await page
        .locator("[data-session-row]")
        .filter({ hasText: "where are you?" })
        .first()
        .click()
      const question = page.locator('[data-chat-setup="asks"]')
      await question.waitFor()
      assert.match(await question.innerText(), /npm ci/)
      await question.getByRole("button", { name: "Run", exact: true }).click()
      await question.waitFor({ state: "detached" })
      assert.equal(existsSync(join(first.folder, "ready.txt")), false)

      const second = await chat()
      const isReady = join(second.folder, "ready.txt")
      await waitFor(
        async () => existsSync(isReady),
        (ready) => ready,
        AbortSignal.any([abort, AbortSignal.timeout(30_000)]),
        "the second chat's worktree to be ready",
      )
      assert.equal(readFileSync(isReady, "utf8"), "ready")
      await waitFor(
        async () =>
          (await client.sessions.getSetup({ sessionId: second.sessionId })).setup?.state,
        (state) => state === "done",
        abort,
        "the setup to be done",
      )
      assert.equal(await page.locator("[data-chat-setup]").count(), 0)

      await advancedMode(page, abort)
      await openSettingsTab(page, abort, "Chat", "Worktrees")
      const row = page.locator(`${settingsPanel} [data-worktree-setup]`)
      assert.match(await row.innerText(), /npm ci/)
      await row.getByRole("switch").click()
      await waitFor(
        async () => (await client.machines.listWorktreeSetups()).items[0]?.isOn,
        (isOn) => isOn === false,
        abort,
        "the switch to turn it off",
      )
      assert.deepEqual(window.errors(), [])
    } finally {
      remove()
    }
  },
)
