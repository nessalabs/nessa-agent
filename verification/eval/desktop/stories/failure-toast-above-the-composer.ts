import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import {
  giveMicrophone,
  heardIn,
  microphoneIn,
  refuseSpeech,
  say,
} from "../pages/dictation.ts"
import { createChatInWindow } from "../pages/workspace.ts"

export default story(
  {
    rule: "TOAST-006",
    scenario: "microphone-stays-in-reach",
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
    const window = await people.owner.window("chromium", { host: "desktop" })
    const page = window.page
    await giveMicrophone(page)
    await createChatInWindow(
      page,
      client,
      world.agent("claude"),
      "open chat for a failure",
      "failure check ready",
      abort,
    )
    const dock = page.locator("[data-pane-key][data-pane-focused] .workspace-dock")
    const field = dock.locator('[data-composer-field]:not([aria-readonly="true"])')
    const cards = page.locator("[data-toasts]")
    const gap = async () => {
      const [card, writing] = await Promise.all([cards.boundingBox(), dock.boundingBox()])
      assert.ok(card && writing, "the card and the composer are drawn")
      return writing.y - (card.y + card.height)
    }
    const isAbove = (why: string) =>
      waitFor(gap, (space) => space >= 0 && space < 40, abort, why)

    await microphoneIn(dock).click()
    await say(page, "Kept words")
    await refuseSpeech(page)
    await page.getByText("Nessa stopped listening").waitFor()
    await cards.hover()
    await isAbove("the card to stand right above the composer")
    await microphoneIn(dock).click()
    await say(page, "again")
    await heardIn(dock).filter({ hasText: "again" }).waitFor()
    await page.keyboard.press("Enter")

    await field.click()
    for (let line = 0; line < 4; line += 1) {
      await page.keyboard.type("one more line")
      await page.keyboard.press("Shift+Enter")
    }
    await isAbove("the card to rise as the composer grows")
  },
)
