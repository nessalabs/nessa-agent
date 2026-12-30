import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { gatewayHost } from "../../src/desktop-host.mjs"
import { messageText } from "../pages/composer.ts"
import {
  giveMicrophone,
  heardIn,
  microphoneIn,
  nessaInFront,
  openMicrophones,
  say,
} from "../pages/dictation.ts"
import { chatRow } from "../pages/rows.ts"
import { createChatInWindow } from "../pages/workspace.ts"

const FOCUSED_DOCK = "[data-pane-key][data-pane-focused] .workspace-dock"

export default story(
  {
    rule: "DICTATE-002",
    scenario: "keeps-listening-in-another-chat-and-app",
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
    const agent = world.agent("claude")
    const window = await people.owner.window("chromium", { host: "desktop" })
    const page = window.page
    await giveMicrophone(page)
    const other = await createChatInWindow(
      page,
      client,
      agent,
      "the other chat",
      "other ready",
      abort,
    )
    const spoken = await createChatInWindow(
      page,
      client,
      agent,
      "the chat spoken to",
      "spoken ready",
      abort,
    )
    const dock = page.locator(FOCUSED_DOCK)
    const field = dock.locator('[data-composer-field]:not([aria-readonly="true"])')
    const bars = chatRow(page, spoken)
      .first()
      .getByRole("img", { name: "Listening", exact: true })
    await chatRow(page, spoken).first().click()
    await microphoneIn(dock).click()
    await say(page, "First words")
    await heardIn(dock).waitFor()
    await waitFor(
      () => bars.count(),
      (count) => count === 1,
      abort,
      "bars on the chat’s row",
    )

    await chatRow(page, other).first().click()
    const back = dock.getByRole("button", { name: /^Listening in .*\. Go back$/ })
    await back.waitFor()
    assert.equal(await openMicrophones(page), 1, "another chat does not stop listening")
    assert.equal(await messageText(field), "", "the other chat’s draft stays empty")
    await back.click()
    await waitFor(
      () => heardIn(dock).textContent(),
      (text) => text === "First words",
      abort,
      "the button to lead back to the chat being spoken to",
    )

    await chatRow(page, other).first().click()
    await back.waitFor()
    const pill = await page.context().newPage()
    await pill.addInitScript(gatewayHost, { endpoint: null, credential: null })
    await pill.goto(new URL("/call.html", page.url()).href)
    const group = pill.getByRole("group", { name: "Speaking to a chat" })
    assert.equal(await group.count(), 0, "no pill while Nessa is in front")
    await nessaInFront(page, false)
    await group.waitFor()
    await say(page, "First words, then more.")
    await group.getByRole("button", { name: "Done", exact: true }).click()
    await waitFor(
      () => group.count(),
      (count) => count === 0,
      abort,
      "the pill to go",
    )
    assert.equal(await openMicrophones(page), 0)
    assert.equal(await messageText(field), "", "the words are not put in the other chat")
    await chatRow(page, spoken).first().click()
    await waitFor(
      () => messageText(field),
      (text) => text === "First words, then more.",
      abort,
      "the words to be in the chat they were spoken to",
    )
    assert.equal(await bars.count(), 0)
  },
)
