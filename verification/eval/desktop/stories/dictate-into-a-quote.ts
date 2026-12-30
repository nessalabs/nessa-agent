import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { giveMicrophone, openMicrophones, say, speechModel } from "../pages/dictation.ts"
import { selectWords } from "../pages/transcript.ts"
import { createChatInWindow } from "../pages/workspace.ts"

const FOCUSED = "[data-pane-key][data-pane-focused]"
const REPLY = "The cache lives in the gateway process memory and resets on restart."

export default story(
  {
    rule: "DICTATE-005",
    scenario: "speaks-into-a-quote",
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
    await createChatInWindow(page, client, agent, "where is the cache?", REPLY, abort)
    const pane = page.locator(FOCUSED)
    const pill = pane.locator("[data-quote-selection]")
    const field = pill.getByRole("textbox", { name: "Comment on the selection" })
    const microphone = pill.locator("[data-speak]")
    const comment = async () => {
      await selectWords(pane, REPLY, "The cache lives")
      await pill.getByRole("button", { name: "Comment", exact: true }).click()
      await field.waitFor()
    }
    const shows = (words: string, why: string) =>
      waitFor(
        () => field.inputValue(),
        (text) => text === words,
        abort,
        why,
      )

    await speechModel(page, { kind: "missing", problem: null })
    await comment()
    assert.equal(await microphone.count(), 0, "no microphone before the model is here")
    await speechModel(page, { kind: "ready" })
    await microphone.waitFor()

    await field.fill("Why?")
    await microphone.click()
    await say(page, "Is that", "safe")
    await shows("Why? Is that safe", "the words to show in the box while speaking")
    assert.equal(await openMicrophones(page), 1)
    await page.keyboard.press("Escape")
    await shows("Why?", "Escape to cancel the speaking and leave the box open")
    assert.equal(await openMicrophones(page), 0)

    await microphone.click()
    await say(page, "Dropped words")
    await shows("Why? Dropped words", "the box to listen again")
    await pane.locator('[data-role="agent"] p').filter({ hasText: REPLY }).first().click()
    await pill.waitFor({ state: "detached" })
    await waitFor(
      () => openMicrophones(page),
      (open) => open === 0,
      abort,
      "closing the box to give the microphone back",
    )
    assert.equal(await pane.locator(".desktop-composer-quote").count(), 0)

    await comment()
    await microphone.click()
    await say(page, "Is that safe?")
    await shows("Is that safe?", "a new box to start without the dropped words")
    await page.keyboard.press("Enter")
    await waitFor(
      () => microphone.getAttribute("data-speak"),
      (phase) => phase === "idle",
      abort,
      "Return to be Done while speaking",
    )
    assert.equal(await field.inputValue(), "Is that safe?")
    await page.keyboard.press("Enter")
    const chip = pane.locator(".desktop-composer-quote .desktop-quote-chip")
    await waitFor(
      () => chip.textContent({ timeout: 1_000 }).catch(() => ""),
      (text) => (text ?? "").includes("Is that safe?"),
      abort,
      "the next Return to add the comment to the message",
    )

    await chip.click()
    const card = page.locator("[data-quote-card]")
    const edit = card.getByRole("textbox", { name: "Comment" })
    await card.locator("[data-speak]").click()
    await say(page, "Not these")
    await waitFor(
      () => edit.inputValue(),
      (text) => text === "Is that safe? Not these",
      abort,
      "the added quote's box to listen",
    )
    await card.getByRole("button", { name: "Remove quote" }).focus()
    await page.keyboard.press("Escape")
    await waitFor(
      () => edit.inputValue(),
      (text) => text === "Is that safe?",
      abort,
      "Escape beside the box to cancel the speaking",
    )
    assert.equal(await openMicrophones(page), 0)
    await page.keyboard.press("Escape")
    await card.waitFor({ state: "hidden" })
  },
)
