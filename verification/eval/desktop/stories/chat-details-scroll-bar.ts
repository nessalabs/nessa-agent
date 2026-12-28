import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { createChatInWindow } from "../pages/workspace.ts"

const FOCUSED_PANE = "[data-pane-key][data-pane-focused]"

export default story(
  {
    rule: "CHATDET-002",
    scenario: "chat-scroll-bar-leaves-with-the-card",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const opened = await people.owner.window("chromium", { host: "desktop" })
    const { page } = opened
    await page.setViewportSize({ width: 1280, height: 860 })
    const sentences = Array.from(
      { length: 300 },
      (_, at) => `Sentence ${at + 1} of the reply.`,
    )
    await createChatInWindow(
      page,
      client,
      world.agent("codex"),
      "write a long reply",
      sentences.join(" "),
      abort,
    )

    const pane = page.locator(FOCUSED_PANE)
    const transcript = pane.locator(".workspace-transcript")
    const button = pane.locator("[data-chat-context-button]")
    const card = page.locator("[data-chat-details-card]")
    const read = () =>
      pane.evaluate((element) => {
        const scroller = element.querySelector(".workspace-transcript")
        const column = element.querySelector(".workspace-transcript-inner")
        const composer = element.querySelector(".workspace-dock .desktop-composer")
        if (!scroller || !column || !composer) return null
        const messages = column.getBoundingClientRect()
        const field = composer.getBoundingClientRect()
        return {
          bar: getComputedStyle(scroller).scrollbarWidth,
          hidden: scroller.scrollHeight - scroller.clientHeight,
          top: scroller.scrollTop,
          left: Math.abs(messages.left - field.left),
          right: Math.abs(messages.right - field.right),
        }
      })
    const inLine = (
      measured: Awaited<ReturnType<typeof read>>,
      bar: string,
      when: string,
    ) =>
      assert.ok(
        measured !== null &&
          measured.bar === bar &&
          measured.hidden > 200 &&
          measured.left <= 1 &&
          measured.right <= 1,
        `${when}: ${JSON.stringify(measured)}`,
      )

    await waitFor(
      read,
      (measured) => measured !== null && measured.hidden > 200,
      abort,
      "the long reply to overflow the chat",
    )
    inLine(await read(), "thin", "before the card opens")

    await button.click()
    await pane.locator('[data-chat-details-card][data-state="open"]').waitFor()
    inLine(await read(), "none", "with the card open")

    const before = (await read())?.top ?? 0
    await transcript.hover({ position: { x: 200, y: 200 } })
    await page.mouse.wheel(0, before > 200 ? -150 : 150)
    await waitFor(
      read,
      (measured) => measured !== null && Math.abs(measured.top - before) > 50,
      abort,
      "the chat to scroll with the card open",
    )
    assert.equal(await button.getAttribute("aria-expanded"), "true")

    await page.keyboard.press("Escape")
    await waitFor(
      () => card.count(),
      (count) => count === 0,
      abort,
      "Escape to close the card",
    )
    inLine(await read(), "thin", "after the card closes")
    assert.deepEqual(opened.errors(), [])
  },
)
