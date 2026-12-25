import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { messageText } from "../pages/composer.ts"
import { createChatInWindow } from "../pages/workspace.ts"

const DOCK = "[data-pane-key][data-pane-focused] .workspace-dock"
const LINK = "https://github.com/nessalabs/nessa-agent/pull/2430"

export default story(
  {
    rule: "COMPPILL-002",
    scenario: "window-draft-becomes-pills",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const { page } = await people.owner.window("chromium")
    const chatId = await createChatInWindow(
      page,
      client,
      agent,
      "open chat for pills",
      "pills ready",
      abort,
    )

    let release = () => {}
    const held = new Promise<void>((resolve) => {
      release = resolve
    })
    await page.route(/composer-editor/, async (route) => {
      await held
      await route.continue()
    })
    await page.reload({ waitUntil: "domcontentloaded" })
    const composer = page.locator(`${DOCK} .desktop-composer`)
    const box = composer.locator("textarea[data-composer-field]")
    const editor = composer.locator("[data-composer-field][contenteditable=true]")
    const field = composer.locator("[data-composer-field]")
    const says = (text: string, what: string) =>
      waitFor(
        () => messageText(field),
        (now) => now === text,
        abort,
        what,
      )

    const arrived = () =>
      waitFor(
        () =>
          page.evaluate(() =>
            performance
              .getEntriesByType("resource")
              .some(({ name }) => /composer-editor/.test(name)),
          ),
        Boolean,
        abort,
        "the editor to arrive",
      )
    const pills = () => editor.locator("[data-chip-id]").allTextContents()
    const height = async () => (await field.boundingBox())?.height ?? 0
    const send = async (text: string) => {
      const before = await client.sessions.get({ sessionId: chatId })
      const seen = new Set(before.messages.map((message) => message.turnId))
      await agent.queueTurn({
        steps: [{ do: "text", chunks: ["got: ${prompt.text}"] }, { do: "end" }],
      })
      await page.keyboard.press("Enter")
      const answered = await waitFor(
        () => client.sessions.get({ sessionId: chatId }),
        (view) =>
          view.messages.some(
            (message) => !seen.has(message.turnId) && message.status === "completed",
          ),
        abort,
        "the message to be answered",
      )
      const said = answered.messages
        .filter((message) => !seen.has(message.turnId))
        .flatMap((message) => message.parts ?? [])
        .map((part) => part.text ?? "")
        .join("")
      assert.ok(said.includes(`got: ${text}`), `the agent received: ${said}`)
      await says("", "the composer to empty after Send")
    }

    await box.click()
    const plainHeight = await height()
    await page.keyboard.type("begun early")
    release()
    await arrived()
    await page.keyboard.press("ControlOrMeta+k")
    await page.locator('[role="dialog"]').first().waitFor()
    await page.keyboard.press("Escape")
    await waitFor(
      () => box.evaluate((node) => node === document.activeElement),
      Boolean,
      abort,
      "the quick switcher to give the box its focus back",
    )
    await page.keyboard.type(", goes on")
    await send("begun early, goes on")
    await waitFor(
      () => editor.count(),
      (count) => count === 1,
      abort,
      "the editor to take the text box's place",
    )
    assert.equal(await height(), plainHeight, "the composer keeps its height")

    const draft = `/code-review @src/__init__.py against ${LINK}\n- **as typed** <b>`
    await page.keyboard.type(`/code-review @src/__init__.py against ${LINK}`)
    await page.keyboard.press("Shift+Enter")
    await page.keyboard.type("- **as typed** <b>")
    await says(draft, "the draft as it was typed")
    assert.deepEqual(await pills(), ["code-review", "__init__.py", "nessa-agent #2430"])
    await send(draft)
    await page.keyboard.type("next")
    await says("next", "typing to go on after Send")
  },
)
