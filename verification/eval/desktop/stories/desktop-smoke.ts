import assert from "node:assert/strict"
import { closeSettings, gateway, mock, story, waitFor } from "../../src/index.ts"
import { openFilePicker, sendAndExpectReply } from "../pages/workspace.ts"

const PANE = "[data-pane-key]"
const FOCUSED_PANE = "[data-pane-key][data-pane-focused]"
const FIELD = 'textarea[aria-label="Message"]'
const AMBIENT_GRAIN = ".desktop-grain"
const SESSION_ROW = "[data-session-row]"
const SETTINGS = ".settings"
const SETTINGS_CATEGORY = ".settings-nav-item"
const SETTINGS_HEADING = "#settings-heading"
const SETTINGS_TAB = '.settings-tabs [role="tab"]'
const SETTINGS_PANEL = "#settings-panel"
const WORKSPACE = "[data-workspace]"
const OVERVIEW_ENTRY = ".workspace-sidebar .agents-overview-entry"
const OVERVIEW_ITEM = "[data-overview-item]"
const ATTACHMENT_CHIP = ".desktop-composer-image"
const CONVERSATION_TITLE = ".workspace-heading h2"

export default story(
  {
    rule: "SMOKE-001",
    scenario: "desktop-workspace-smoke",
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
    const windowHandle = await people.owner.window("chromium", { host: "desktop" })
    const { page } = windowHandle

    const waitForReplyCompleted = async (replyText: string) => {
      await waitFor(
        async () => {
          const listed = await client.conversation.list()
          for (const item of listed.conversations) {
            const view = await client.conversation.read(item.conversationId)
            if (
              view.messages.at(-1)?.status === "completed" &&
              JSON.stringify(view.messages).includes(replyText)
            ) {
              return true
            }
          }
          return false
        },
        (done) => done,
        abort,
        `gateway turn to complete with "${replyText}"`,
      )
    }

    const raceAbort = <T>(promise: Promise<T>): Promise<T> => {
      if (abort.aborted) return Promise.reject(abort.reason)
      return new Promise<T>((resolve, reject) => {
        const onAbort = () => reject(abort.reason)
        abort.addEventListener("abort", onAbort, { once: true })
        promise.then(
          (value) => {
            abort.removeEventListener("abort", onAbort)
            resolve(value)
          },
          (error) => {
            abort.removeEventListener("abort", onAbort)
            reject(error)
          },
        )
      })
    }

    await waitFor(
      () => page.locator(PANE).count(),
      (count) => count >= 1,
      abort,
      "at least one pane to render",
    )

    const grain = await page.evaluate(async (selector) => {
      const element = document.querySelector(selector)
      if (!element) return null
      const style = getComputedStyle(element)
      const url = /^url\("(.*)"\)$/.exec(style.backgroundImage)?.[1]
      if (!url) return null
      const response = await fetch(url)
      const blob = await response.blob()
      const image = new Image()
      image.src = url
      await image.decode()
      return {
        type: blob.type,
        width: image.naturalWidth,
        height: image.naturalHeight,
        opacity: style.opacity,
        blend: style.mixBlendMode,
        repeat: style.backgroundRepeat,
      }
    }, AMBIENT_GRAIN)

    assert.ok(grain !== null, "ambient grain layer must render with an image URL")
    assert.equal(grain.type, "image/png")
    assert.equal(grain.width, 160)
    assert.equal(grain.height, 160)
    assert.equal(grain.opacity, "0.06")
    assert.equal(grain.blend, "normal")
    assert.equal(grain.repeat, "repeat")

    const rowsBefore = await page.locator(SESSION_ROW).count()
    await page.keyboard.press("ControlOrMeta+n")
    await waitFor(
      () => page.locator(`${FOCUSED_PANE} ${FIELD}`).isVisible(),
      (visible) => visible,
      abort,
      "new draft composer to be visible",
    )
    assert.equal(
      await page.locator(SESSION_ROW).count(),
      rowsBefore,
      "empty draft must not add a session row",
    )

    const smokeWords = `smoke-${world.clock.wallNow()}`
    await sendAndExpectReply(page, agent, smokeWords, "smoke reply ok", abort)
    await waitForReplyCompleted("smoke reply ok")

    await page.keyboard.press("ControlOrMeta+n")
    const focused = page.locator(FOCUSED_PANE)
    const field = focused.locator(FIELD)
    await waitFor(
      () => field.isVisible(),
      (visible) => visible,
      abort,
      "attachment draft composer to be visible",
    )
    const sendButton = focused.getByRole("button", { name: "Send" })
    await field.fill("   ")
    assert.equal(await sendButton.isDisabled(), true)

    await agent.queueTurn({
      steps: [{ do: "text", chunks: ["attachment reply ok"] }, { do: "end" }],
    })
    const fileName = "smoke-attachment.txt"
    const chooser = await raceAbort(openFilePicker(page, focused))
    await chooser.setFiles({
      name: fileName,
      mimeType: "text/plain",
      buffer: Buffer.from(fileName),
    })
    await waitFor(
      () => focused.locator(ATTACHMENT_CHIP).getByText(fileName, { exact: true }).count(),
      (count) => count === 1,
      abort,
      "attachment chip to appear in composer",
    )
    await sendButton.click()
    await waitFor(
      () => focused.locator(CONVERSATION_TITLE).filter({ hasText: fileName }).count(),
      (count) => count === 1,
      abort,
      "attachment-only conversation title to appear",
    )
    await waitForReplyCompleted("attachment reply ok")
    assert.equal((await field.inputValue()).length, 0)
    assert.equal(await focused.locator(ATTACHMENT_CHIP).count(), 0)

    const panesBeforeSplit = await page.locator(PANE).count()
    await page.keyboard.press("ControlOrMeta+Shift+n")
    await waitFor(
      () => page.locator(PANE).count(),
      (count) => count === panesBeforeSplit + 1,
      abort,
      "split shortcut to add a pane",
    )

    await page.keyboard.press("ControlOrMeta+,")
    await waitFor(
      () => page.locator(SETTINGS).isVisible(),
      (visible) => visible,
      abort,
      "Settings to open",
    )
    await page.locator(SETTINGS_CATEGORY, { hasText: "Advanced" }).click()
    await waitFor(
      () => page.locator(SETTINGS_HEADING, { hasText: "Advanced" }).isVisible(),
      (visible) => visible,
      abort,
      "Advanced settings heading to show",
    )
    await page.locator(SETTINGS_TAB, { hasText: "Experimental" }).click()
    await waitFor(
      async () => {
        const panel = page.locator(SETTINGS_PANEL)
        if ((await panel.count()) === 0) return ""
        return (await panel.textContent()) ?? ""
      },
      (text) => text.includes("Subagents"),
      abort,
      "Experimental tab to list Subagents",
    )
    await closeSettings(page, abort)

    const entry = page.locator(OVERVIEW_ENTRY)
    assert.equal(await entry.count(), 1)
    assert.equal(await entry.isVisible(), true)
    await page.locator(`${FOCUSED_PANE} ${FIELD}`).click()
    await page.keyboard.press("ControlOrMeta+Shift+a")
    await waitFor(
      async () => {
        const ws = page.locator(WORKSPACE)
        if ((await ws.count()) === 0) return null
        return ws.getAttribute("data-content")
      },
      (content) => content === "agents",
      abort,
      "Agents overview to open",
    )
    await waitFor(
      () =>
        page.evaluate(
          ({ itemSel, overviewSel }) => {
            const hasItems = document.querySelectorAll(itemSel).length > 0
            return hasItems
              ? document.activeElement?.closest(itemSel) !== null
              : document.activeElement?.closest(overviewSel) !== null
          },
          { itemSel: OVERVIEW_ITEM, overviewSel: ".agents-overview" },
        ),
      (landed) => landed,
      abort,
      "focus to land on an overview item (or inside Agents overview when empty)",
    )
    await page.keyboard.press("Escape")
    await waitFor(
      async () => {
        const ws = page.locator(WORKSPACE)
        if ((await ws.count()) === 0) return null
        return ws.getAttribute("data-content")
      },
      (content) => content === "panes",
      abort,
      "Escape to return from Agents overview to panes",
    )

    assert.deepEqual(windowHandle.errors(), [])
  },
)
