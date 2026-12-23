import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { pickModel } from "../../turns/pages/chat.ts"
import { makeChannel } from "../../turns/pages/channels.ts"
import { everyProject } from "../../src/client-steps.ts"

const SIDEBAR_NAV = ".workspace-sidebar nav"
const PROJECT_NAME = "Defaults Eval"

export default story(
  {
    rule: "PROJDEF-004",
    scenario: "project-settings-pick-agent-and-model",
    needs: ["world.local", "world.window.chromium", "agent.mock", "agent.mock.claude"],
    world: {
      gateway: gateway.local(),
      agents: { codex: mock.codex(), claude: mock.claude() },
    },
  },
  async ({ people, abort }) => {
    const client = await people.owner.app()
    const window = await people.owner.window("chromium")
    const { page } = window
    try {
      const made = await makeChannel(page, client, { name: PROJECT_NAME }, abort)
      const catalogue = await client.calls.agents.list()
      const target = catalogue.agents
        .flatMap((entry) => entry.models.map((model) => ({ agent: entry.agent, model })))
        .find(({ agent, model }) => agent !== made.agent || model.modelId !== made.model)
      assert.ok(
        target !== undefined,
        "the catalogue lists another agent or model to pick",
      )

      await page
        .locator(SIDEBAR_NAV)
        .getByText(PROJECT_NAME, { exact: true })
        .first()
        .hover()
      const open = page.locator(`[data-channel-settings-open="${made.channelId}"]`)
      await waitFor(
        () => open.count(),
        (count) => count === 1,
        abort,
        "project settings button",
      )
      await open.click()
      const sheet = page.locator("[data-channel-settings]")
      await waitFor(
        () => sheet.count(),
        (count) => count === 1,
        abort,
        "project settings",
      )
      const control = sheet.locator(`[data-channel-model="${made.channelId}"]`)
      await waitFor(
        () => control.count(),
        (count) => count === 1,
        abort,
        "the Model row",
      )

      await pickModel(page, control, target.model.displayName)
      await waitFor(
        async () => {
          const { channels } = await everyProject(client)
          return channels.find((channel) => channel.channelId === made.channelId)
        },
        (kept) => kept?.agent === target.agent && kept.model === target.model.modelId,
        abort,
        "the gateway to keep the project's new agent and model",
      )
      assert.equal(await control.getByRole("alert").count(), 0)
      assert.deepEqual(window.errors(), [])
    } finally {
      await window.close()
    }
  },
)
