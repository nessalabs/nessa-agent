import assert from "node:assert/strict"
import { advancedMode, gateway, mock, story, waitFor } from "../../src/index.ts"
import { closeSettings } from "../../src/window-settings.ts"
import { sendAndExpectReply } from "../pages/workspace.ts"

const FOCUSED_PANE = "[data-pane-key][data-pane-focused]"
const MODEL_CHIP = '[data-slot="model-level-picker-trigger"]'
const MODEL_PICKER = '[data-slot="model-level-picker"]'
const MODEL_RAIL = '[data-slot="model-level-picker-rail-item"]'
const MODEL_OPTION = '[data-slot="model-level-picker-row"]'
const MODEL_OPTION_LABEL = '[data-slot="model-level-picker-row-label"]'

export default story(
  {
    rule: "PAIRCAT-001",
    scenario: "paired-catalogue-agents-and-model-picker",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const windowHandle = await people.owner.window("chromium", { host: "desktop" })
    const { page } = windowHandle

    const catalogue = await client.calls.agents.list()
    assert.ok(
      catalogue.agents.length >= 1,
      "gateway agents.list must expose at least one agent",
    )
    const codexEntry = catalogue.agents.find((entry) => entry.agent === "codex")
    assert.ok(codexEntry !== undefined, "paired catalogue must include codex")
    assert.ok(codexEntry.models.length >= 1, "codex catalogue entry must list models")

    await advancedMode(page, abort)
    await closeSettings(page, abort)
    await page.keyboard.press("ControlOrMeta+n")
    const chip = page.locator(`${FOCUSED_PANE} ${MODEL_CHIP}`).first()
    await waitFor(
      () => chip.isVisible(),
      (visible) => visible,
      abort,
      "composer model chip to be visible",
    )
    await chip.click()

    await waitFor(
      () => page.locator(MODEL_PICKER).count(),
      (count) => count === 1,
      abort,
      "model picker dialog to open",
    )
    await page.locator(MODEL_RAIL, { hasText: "All models" }).click()
    await waitFor(
      () => page.locator(MODEL_OPTION).count(),
      (count) => count >= 1,
      abort,
      "model picker to list paired catalogue models",
    )
    await page.locator(`${MODEL_OPTION} ${MODEL_OPTION_LABEL}`).first().click()
    await waitFor(
      () => page.locator(MODEL_PICKER).count(),
      (count) => count === 0,
      abort,
      "model picker to close after choosing a model",
    )

    await sendAndExpectReply(
      page,
      agent,
      "Paired catalogue prompt",
      "Paired catalogue reply",
      abort,
    )
    await waitFor(
      async () => {
        const listed = await client.calls.sessions.list()
        for (const item of listed.conversations) {
          const view = await client.calls.sessions.get({
            conversationId: item.conversationId,
          })
          if (
            view.messages.at(-1)?.status === "completed" &&
            JSON.stringify(view.messages).includes("Paired catalogue reply")
          ) {
            return true
          }
        }
        return false
      },
      (done) => done,
      abort,
      "paired catalogue turn to complete on gateway",
    )

    assert.deepEqual(windowHandle.errors(), [])
  },
)
