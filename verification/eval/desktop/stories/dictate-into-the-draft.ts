import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { messageText } from "../pages/composer.ts"
import {
  giveMicrophone,
  heardIn,
  microphoneIn,
  openMicrophones,
  refuseSpeech,
  say,
  soundHeard,
} from "../pages/dictation.ts"
import { createChatInWindow } from "../pages/workspace.ts"

const FOCUSED_DOCK = "[data-pane-key][data-pane-focused] .workspace-dock"

export default story(
  {
    rule: "DICTATE-001",
    scenario: "words-land-at-the-cursor",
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
    const chatId = await createChatInWindow(
      page,
      client,
      world.agent("claude"),
      "open chat for speaking",
      "speaking check ready",
      abort,
    )
    const dock = page.locator(FOCUSED_DOCK)
    const field = dock.locator('[data-composer-field]:not([aria-readonly="true"])')
    const heard = heardIn(dock)
    const shows = (words: string, why: string) =>
      waitFor(
        async () => ((await heard.count()) === 0 ? messageText(field) : null),
        (text) => text === words,
        abort,
        why,
      )
    const preview = (words: string) =>
      waitFor(
        async () => ((await heard.count()) === 1 ? heard.textContent() : null),
        (text) => text === words,
        abort,
        `the composer to show “${words}” while listening`,
      )
    const sentMessages = async () =>
      (await client.sessions.get({ sessionId: chatId })).messages.length
    const before = await sentMessages()

    await field.click()
    await page.keyboard.type("Open the now")
    for (let step = 0; step < 3; step += 1) await page.keyboard.press("ArrowLeft")
    await microphoneIn(dock).click()
    await say(page, "Report", "and")
    await preview("Open the report and now")
    assert.equal(await openMicrophones(page), 1)
    assert.equal(
      await dock.getByRole("button", { name: "Send", exact: true }).count(),
      0,
      "Done takes the place of Send while speaking",
    )
    assert.ok((await soundHeard(page)) > 0, "sound reached the recognizer")

    await say(page, "Report and the totals.")
    await page.keyboard.press("Enter")
    await shows("Open the report and the totals now", "the words to land at the cursor")
    assert.equal(await openMicrophones(page), 0)
    await page.keyboard.type("!")
    await shows(
      "Open the report and the totals !now",
      "the cursor to stand after the words",
    )
    assert.equal(await sentMessages(), before, "speaking sent nothing by itself")

    await page.keyboard.press("Backspace")
    await microphoneIn(dock).click()
    await say(page, "Never mind.")
    await preview("Open the report and the totals never mind now")
    await page.keyboard.press("Tab")
    await page.keyboard.press("Enter")
    await shows(
      "Open the report and the totals now",
      "Return on Cancel to leave the draft as it was",
    )
    await page.keyboard.press("End")
    await page.keyboard.type(", please")
    await shows("Open the report and the totals now, please", "typing to go on")
    for (let step = 0; step < ", please".length; step += 1)
      await page.keyboard.press("ArrowLeft")
    await microphoneIn(dock).click()
    await say(page, "Then.")
    await preview("Open the report and the totals now then, please")
    await page.keyboard.press("Escape")
    await shows(
      "Open the report and the totals now, please",
      "Escape to leave the draft as it was",
    )
    await page.keyboard.press("ControlOrMeta+z")
    await shows(
      "Open the report and the totals now then, please",
      "undo to bring the cancelled words back before it undoes typing",
    )

    await microphoneIn(dock).click()
    await say(page, "Kept words")
    await preview("Open the report and the totals now then kept words, please")
    await refuseSpeech(page)
    await shows(
      "Open the report and the totals now then kept words, please",
      "the words so far to stay when listening fails",
    )
    await page.getByText("Nessa stopped listening").waitFor({ timeout: 5_000 })

    await microphoneIn(dock).click()
    await say(page, "By noon.")
    await preview("Open the report and the totals now then kept words by noon, please")
    await dock.getByRole("button", { name: "Done", exact: true }).click()
    await shows(
      "Open the report and the totals now then kept words by noon, please",
      "Done to land the words",
    )

    await page.keyboard.press("Enter")
    await waitFor(
      sentMessages,
      (count) => count > before,
      abort,
      "the spoken draft to be sent by Return",
    )
  },
)
