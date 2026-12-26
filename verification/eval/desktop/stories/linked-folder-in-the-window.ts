import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chatWith } from "../away-threads.ts"
import { reportChats } from "../linked-folder-chats.ts"
import { pretendBoxCloud } from "../pretend-box-cloud.ts"

const WHY = "The figures for the report are there."

export default story(
  {
    rule: "FOLDERLINK-012",
    scenario: "a-person-allows-a-folder-and-takes-it-back",
    needs: [
      "world.local",
      "world.window.chromium",
      "world.window.host",
      "agent.mock",
      "agent.mock.claude",
    ],
    world: {
      gateway: gateway.local(),
      agents: { codex: mock.codex(), claude: mock.claude() },
    },
  },
  async (context) => {
    assert.ok(context.world.gateway)
    const { abort, people } = context
    const cloud = pretendBoxCloud(context.world.gateway.namespace, {
      ANTHROPIC_API_KEY: "sk-ant-made-up-0123456789-abcdef-0",
    })
    try {
      const chat = await chatWith(context, cloud.environment, { machineIdleSeconds: 60 })
      const { projectId, folder, file, soon, chatThere, use, begin, told } =
        await reportChats({
          chat,
          cloud,
          directory: context.world.gateway.directory,
          abort,
        })
      const linked = async () =>
        (await chat.client.sharing.listLinkedFolders({ projectId })).items

      const sessionId = await chatThere("Begin the report.")
      const windowHandle = await people.owner.window("chromium", { host: "desktop" })
      const { page } = windowHandle
      await page.setViewportSize({ width: 1280, height: 860 })
      await page.getByText("Report", { exact: true }).first().click()
      await page.locator(`[data-session-row$="${sessionId}"]`).first().click()

      await begin(sessionId, "Correct the figures.", [
        use("asked", { action: "ask", path: folder, why: WHY }),
        use("read", { action: "read" }),
        use("changed", {
          action: "edit",
          oldText: "sold: 4",
          newText: "sold: 5",
          version: "${read.version}",
        }),
        { do: "text", chunks: ["Written: ${changed.written} window-end"] },
      ])
      const card = page.locator("[data-folder-ask]")
      await card.waitFor({ timeout: 90_000 })
      const waits = page.locator(
        `[data-list-group="needs-you"] [data-session-row$="${sessionId}"]`,
      )
      await waits.first().waitFor()
      const asked = await card.innerText()
      assert.match(asked, /Use figures on /)
      assert.ok(asked.includes(folder))
      assert.ok(asked.includes(WHY))
      assert.match(asked, /Every chat in Report can then read and change its files/)
      assert.equal(readFileSync(file, "utf8"), "sold: 4\n")

      await card.getByRole("button", { name: "Allow", exact: true }).click()
      await card.waitFor({ state: "detached" })
      await waits.first().waitFor({ state: "detached" })
      await told(sessionId, "window-end")
      assert.equal(readFileSync(file, "utf8"), "sold: 5\n")
      assert.deepEqual(await linked(), [{ path: folder }])

      await page
        .locator(`[data-channel-settings-open="${projectId}"]`)
        .first()
        .press("Enter")
      const row = page.locator(`[data-linked-folder="${folder}"]`)
      await row.waitFor()
      await row.getByRole("button", { name: "Unlink figures" }).click()
      await row.waitFor({ state: "detached" })
      await waitFor(
        linked,
        (folders) => folders.length === 0,
        soon(),
        "the folder to be unlinked",
      )
      const unexpected = windowHandle
        .errors()
        .filter((error) => !/Git 2\.44 or newer/.test(error))
      assert.deepEqual(unexpected, [])
    } finally {
      await cloud.close()
    }
  },
)
