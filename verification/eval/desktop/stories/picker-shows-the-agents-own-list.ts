import assert from "node:assert/strict"
import { advancedMode, gateway, mock, story, waitFor } from "../../src/index.ts"
import { newChat, sendText } from "../../src/client-steps.ts"
import { closeSettings } from "../../src/window-settings.ts"
import { chatRow } from "../pages/rows.ts"

const FOCUSED_DOCK = "[data-pane-key][data-pane-focused] .workspace-dock"
const MODEL_CHIP = '[data-slot="model-level-picker-trigger"]'
const MODEL_PICKER = '[data-slot="model-level-picker"]'
const MODEL_SEARCH = '[data-slot="model-level-picker-search"] input'
const MODEL_OPTION = '[data-slot="model-level-picker-row"]'
const OLDER = "claude-opus-5-5"
const LISTED = [
  ["fable", "claude-fable-5-2", "Fable 5.2"],
  ["opus", "claude-opus-5-9", "Opus 5.9"],
] as const

const CHOICES = JSON.stringify({
  claude: {
    configOptions: [
      {
        id: "model",
        type: "select",
        options: LISTED.map(([value, , name]) => ({ value, name })),
      },
    ],
    native: LISTED.map(([value, resolvedModel]) => ({ value, resolvedModel })),
  },
})

export default story(
  {
    rule: "CATALOG-038",
    scenario: "the-picker-shows-the-agents-own-list",
    needs: ["world.local", "agent.mock", "catalog.modelChoices", "world.window.chromium"],
    world: {
      gateway: gateway.local({ environment: { NESSA_EVAL_MODEL_CHOICES: CHOICES } }),
      agents: { claude: mock.claude() },
    },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("claude")
    await agent.queueTurn({
      steps: [{ do: "text", chunks: ["the older model answered"] }, { do: "end" }],
    })
    const chat = await newChat(client, { agent: "claude", model: OLDER })
    await sendText(client, chat.sessionId, "answer on the older model")

    const { page } = await people.owner.window("chromium")
    const row = chatRow(page, chat.sessionId).first()
    await row.waitFor()
    await row.click()
    await page.getByText("the older model answered").first().waitFor()
    await advancedMode(page, abort)
    await closeSettings(page, abort)
    const chip = page.locator(FOCUSED_DOCK).locator(MODEL_CHIP)
    await waitFor(
      async () => (await chip.count()) > 0 && !(await chip.isDisabled()),
      (ready) => ready,
      abort,
      "the composer model chip",
    )
    assert.match(await chip.innerText(), /Opus 5\.5/u, "the chat names its older model")
    await chip.click()
    await page.locator(MODEL_PICKER).waitFor()
    await page.locator(MODEL_SEARCH).fill("Claude")
    const names = await waitFor(
      () =>
        page
          .locator(MODEL_PICKER)
          .locator(MODEL_OPTION)
          .evaluateAll((rows) => rows.map((row) => row.getAttribute("aria-label"))),
      (shown) => shown.length === 3,
      abort,
      "the picker to show Claude's list and the model in use",
    )
    assert.deepEqual([...names].sort(), [
      "Claude Fable 5.2",
      "Claude Opus 5.5",
      "Claude Opus 5.9",
    ])
  },
)
