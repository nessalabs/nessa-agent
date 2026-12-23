import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { readFileSync } from "node:fs"
import { gatewayHost } from "../../src/desktop-host.mjs"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

const PANEL_TABS = '.nessa-chrome [data-slot="chat-tabs"]'
const PANEL_CURRENT = '.nessa-chrome [data-slot="chat-tabs-current"]'
const PANEL_DOT = '.nessa-chrome [data-slot="chat-tab-dot"]'
const PANEL_ACTIVE_TAB = '.nessa-chrome [data-slot="chat-tab"][data-active]'
const PANEL_MESSAGES = '[data-slot="chat-tabs-messages"]'
const PANEL_LIST_ROW = "[data-slot=conversation-history-item]"
const PANEL_COMPOSER = '.nessa-panel [data-slot="chat-composer-editor"]'
const PANEL_PLUS = ".nessa-panel [data-composer-tray-trigger]"
const PANEL_TRAY = '.nessa-panel .nessa-composer-tray[role="dialog"]'
const PANEL_MODEL_MARK = ".nessa-panel .nessa-model-hint button"
const PANEL_MODEL_NAME = '.nessa-panel [data-slot="model-hint"]'
const SENT_BUBBLE = '[data-slot="chat-bubble"][data-tone="sent"]'
const UNDO_CARD = '[data-slot="undo-card"]'
const RANDOM_AVATAR = '[data-slot="random-avatar"]'

export default story(
  {
    rule: "MENUPNL-001",
    scenario: "menu-panel-dots-bubble-controls-details-and-archive-undo",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const served = world.gateway
    assert.ok(served, "local gateway is running")
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const hostWindow = await people.owner.window("chromium", { host: "desktop" })

    const mainId = randomUUID()
    const mainTitle = "Menu panel main chat"
    await agent.queueTurn({
      steps: [{ do: "text", chunks: ["menu panel main ready"] }, { do: "end" }],
    })
    await newChat(client, { conversationId: mainId, agent: agent.kind })
    await sendText(client, mainId, "seed menu panel main chat")
    await waitFor(
      async () => {
        const view = await client.calls.sessions.get({ conversationId: mainId })
        return view.messages.some((message) => message.status === "completed")
      },
      (done) => done,
      abort,
      "menu panel main chat to settle",
    )
    await client.calls.sessions.rename({ conversationId: mainId, title: mainTitle })

    const credential = readFileSync(served.appTokenFile, "utf8").trim()
    const panelPage = await hostWindow.page.context().newPage()
    const panelErrors: string[] = []
    panelPage.on("pageerror", (error) => panelErrors.push(`pageerror: ${error.message}`))
    panelPage.on("console", (msg) => {
      if (msg.type() === "error") panelErrors.push(`console.error: ${msg.text()}`)
    })
    try {
      await panelPage.setViewportSize({ width: 420, height: 760 })
      await panelPage.addInitScript(gatewayHost, {
        endpoint: served.url.replace(/^http/, "ws"),
        credential,
        panel: true,
      })
      await panelPage.goto(`${new URL(hostWindow.page.url()).origin}/index.html`, {
        waitUntil: "domcontentloaded",
        timeout: 60_000,
      })

      const strip = panelPage.locator(PANEL_TABS)
      await waitFor(
        () => strip.count(),
        (count) => count > 0,
        abort,
        "menu-bar panel tab strip to mount",
      )
      assert.equal(
        await strip.getAttribute("data-variant"),
        "dots",
        "panel tabs render as page dots",
      )

      await panelPage.locator(PANEL_MESSAGES).click()
      const rowFor = (title: string) =>
        panelPage.locator(PANEL_LIST_ROW).filter({ hasText: title }).first()
      await waitFor(
        () => rowFor(mainTitle).count(),
        (count) => count > 0,
        abort,
        `panel Messages to list ${mainTitle}`,
      )

      const dotsBefore = await panelPage.locator(PANEL_DOT).count()
      await rowFor(mainTitle).click()
      await waitFor(
        async () =>
          (await panelPage.locator(PANEL_CURRENT).count()) > 0
            ? panelPage.locator(PANEL_CURRENT).innerText()
            : "",
        (text) => text.includes(mainTitle),
        abort,
        `panel strip to show ${mainTitle}`,
      )
      assert.equal(
        await panelPage.locator(PANEL_DOT).count(),
        dotsBefore + 1,
        "opening a chat from Messages adds a page dot",
      )

      await waitFor(
        async () => {
          const all = await panelPage.locator(PANEL_DOT).evaluateAll((dots) =>
            dots.map((dot) => ({
              width: dot.getBoundingClientRect().width,
              selected: dot.closest("[data-active]") !== null,
            })),
          )
          const bars = all.filter((each) => each.selected)
          return (
            bars.length === 1 &&
            all.every((each) => each.selected || each.width + 6 <= bars[0].width)
          )
        },
        (oneBar) => oneBar,
        abort,
        "selected page dot to expand into the active bar",
      )

      const sentText = "hello from menu bar panel"
      const replyText = "echo from menu bar panel"
      const beforeView = await client.calls.sessions.get({ conversationId: mainId })
      const seenTurns = new Set(beforeView.messages.map((message) => message.executionId))
      await agent.queueTurn({
        steps: [{ do: "text", chunks: [replyText] }, { do: "end" }],
      })
      await panelPage.locator(PANEL_COMPOSER).click()
      await panelPage.keyboard.type(sentText)
      await panelPage.keyboard.press("Enter")
      await waitFor(
        () => client.calls.sessions.get({ conversationId: mainId }),
        (view) =>
          view.messages.some(
            (message) =>
              !seenTurns.has(message.executionId) && message.status === "completed",
          ),
        abort,
        "panel message turn to settle",
      )

      const bubble = panelPage.locator(SENT_BUBBLE).filter({ hasText: sentText }).first()
      await waitFor(
        () => bubble.count(),
        (count) => count > 0,
        abort,
        "sent bubble to render in panel",
      )
      const paint = await bubble.evaluate((node) => {
        const probe = document.createElement("span")
        probe.style.background = "var(--nessa-chat-accent)"
        probe.style.boxShadow = "var(--nessa-chat-accent-rim)"
        node.parentElement?.append(probe)
        const want = getComputedStyle(probe)
        const style = getComputedStyle(node)
        const result = {
          background: style.backgroundColor,
          accent: want.backgroundColor,
          shadow: style.boxShadow,
          rim: want.boxShadow,
        }
        probe.remove()
        return result
      })
      assert.notEqual(paint.accent, "rgba(0, 0, 0, 0)")
      assert.notEqual(paint.rim, "none")
      assert.equal(paint.background, paint.accent, "sent bubble wears chat accent fill")
      assert.ok(paint.shadow.includes(paint.rim), "sent bubble wears chat accent rim")

      await waitFor(
        () => panelPage.getByText(replyText).count(),
        (count) => count > 0,
        abort,
        "panel to render agent reply",
      )

      const mark = panelPage.locator(PANEL_MODEL_MARK).first()
      const modelName = panelPage.locator(PANEL_MODEL_NAME).first()
      assert.ok(
        (await mark.count()) > 0 && (await modelName.count()) > 0,
        "panel composer renders model mark and hint",
      )
      const modelOpacity = async () =>
        (await modelName.count()) > 0
          ? modelName.evaluate((node) => Number(getComputedStyle(node).opacity))
          : 0
      await panelPage.mouse.move(1, 1)
      await mark.hover()
      assert.ok(
        (await modelOpacity()) <= 0.01,
        "model name stays hidden initially on hover",
      )
      await waitFor(
        modelOpacity,
        (opacity) => opacity >= 0.99,
        abort,
        "model name to appear after resting hover",
      )
      await panelPage.mouse.move(1, 1)
      await waitFor(
        modelOpacity,
        (opacity) => opacity <= 0.01,
        abort,
        "model name to fade out when pointer leaves",
      )

      const plus = panelPage.locator(PANEL_PLUS).first()
      await plus.click()
      const tray = panelPage.locator(PANEL_TRAY)
      await waitFor(
        () => tray.count(),
        (count) => count > 0,
        abort,
        "+ button to open composer tray",
      )
      const grown = await waitFor(
        () =>
          panelPage.evaluate(
            ({ traySelector, plusSelector }) => {
              const trayNode = document.querySelector(traySelector)
              const plusNode = document.querySelector(plusSelector)
              if (!trayNode || !plusNode) return null
              const panelNode = trayNode.closest(".nessa-panel")
              const compositor = panelNode?.getAttribute("data-compositor") ?? "layer"
              const style = getComputedStyle(trayNode)
              const [x, y] = style.transformOrigin.split(" ").map(parseFloat)
              const box = trayNode.getBoundingClientRect()
              const button = plusNode.getBoundingClientRect()
              return {
                compositor,
                animation: style.animationName,
                dx: Math.round(box.left + x - (button.left + button.width / 2)),
                dy: Math.round(box.top + y - (button.top + button.height / 2)),
              }
            },
            { traySelector: PANEL_TRAY, plusSelector: PANEL_PLUS },
          ),
        (state) =>
          state !== null &&
          (state.compositor === "layout"
            ? state.animation === "none"
            : state.animation.includes("nessa-composer-tray-rise")) &&
          Math.abs(state.dx) <= 2 &&
          Math.abs(state.dy) <= 2,
        abort,
        "composer tray to grow from + button center",
      )
      assert.ok(grown, "tray grew out of + center")

      assert.equal(
        await tray.getByRole("button", { name: /^Agent downloads/ }).count(),
        0,
        "tray offers no Agent downloads",
      )

      const rowFocus = await waitFor(
        () =>
          panelPage.evaluate((traySelector) => {
            const trayNode = document.querySelector(traySelector)
            const focused = document.activeElement
            if (
              !trayNode ||
              !(focused instanceof HTMLElement) ||
              !trayNode.contains(focused)
            )
              return null
            return {
              outline: getComputedStyle(focused).outlineStyle,
              sideways: trayNode.scrollWidth - trayNode.clientWidth,
              overflowX: getComputedStyle(trayNode).overflowX,
            }
          }, PANEL_TRAY),
        (state) => state !== null,
        abort,
        "tray to focus its first row",
      )
      assert.equal(
        rowFocus?.outline,
        "none",
        "a tray opened by pointer draws no focus ring",
      )
      assert.equal(rowFocus?.overflowX, "hidden", "the tray never scrolls sideways")
      await panelPage.keyboard.press("ArrowDown")
      await panelPage.keyboard.press("Tab")
      await panelPage.keyboard.press("Shift+Tab")
      assert.notEqual(
        await panelPage.evaluate(() =>
          document.activeElement instanceof HTMLElement
            ? getComputedStyle(document.activeElement).outlineStyle
            : "none",
        ),
        "none",
        "keyboard focus in the tray stays visible",
      )
      await tray.getByRole("button", { name: "Open Nessa app" }).click()
      await waitFor(
        () =>
          panelPage.evaluate(
            () =>
              (window as unknown as { __fakeHostNessaOpens: number })
                .__fakeHostNessaOpens,
          ),
        (opens) => opens === 1,
        abort,
        "Open Nessa app to ask the host to open the main app",
      )
      await waitFor(
        () =>
          panelPage.evaluate(
            () => document.querySelector(".nessa-composer-tray") === null,
          ),
        (gone) => gone,
        abort,
        "Open Nessa app to close the tray",
      )
      await plus.click()
      await waitFor(
        () => tray.count(),
        (count) => count > 0,
        abort,
        "+ button to open composer tray again",
      )

      await panelPage.evaluate(() => {
        ;(window as unknown as { __trayLeft?: boolean }).__trayLeft = false
        const observer = new MutationObserver(() => {
          if (document.querySelector(".nessa-composer-tray[data-leaving]")) {
            ;(window as unknown as { __trayLeft?: boolean }).__trayLeft = true
            observer.disconnect()
          }
        })
        observer.observe(document.body, {
          subtree: true,
          childList: true,
          attributes: true,
        })
      })
      await panelPage.keyboard.press("Escape")
      await waitFor(
        () =>
          panelPage.evaluate(
            () => document.querySelector(".nessa-composer-tray") === null,
          ),
        (gone) => gone,
        abort,
        "Escape to close composer tray",
      )
      assert.equal(
        await panelPage.evaluate(
          () => (window as unknown as { __trayLeft?: boolean }).__trayLeft === true,
        ),
        true,
        "composer tray shrinks with data-leaving on close",
      )
      assert.equal(
        await plus.evaluate(
          (node) =>
            document.activeElement === node &&
            node.getAttribute("aria-expanded") === "false",
        ),
        true,
        "Escape returns focus to + button",
      )

      await panelPage.locator(PANEL_ACTIVE_TAB).first().click({ button: "right" })
      const viewDetails = panelPage.getByRole("menuitem", { name: "View details" })
      await waitFor(
        () => viewDetails.count(),
        (count) => count > 0,
        abort,
        "tab context menu to offer View details",
      )
      await viewDetails.click()
      const sheet = panelPage.getByRole("dialog", { name: "Conversation details" })
      await waitFor(
        () => sheet.count(),
        (count) => count > 0,
        abort,
        "Conversation details dialog to open",
      )
      const groups = await sheet.locator("section > h3").allInnerTexts()
      assert.ok(groups.includes("Model"), "Details sheet includes Model group")
      assert.equal(groups.includes("Approvals"), false, "Details sheet omits Approvals")
      const sheetText = await sheet.innerText()
      for (const gone of [
        "Tool calls",
        "Deny a request",
        "Answer later",
        "Native hooks",
      ]) {
        assert.equal(sheetText.includes(gone), false, `Details sheet omits ${gone}`)
      }
      await sheet.getByRole("button", { name: "Done" }).click()
      await waitFor(
        () => sheet.count(),
        (count) => count === 0,
        abort,
        "Done to close Conversation details sheet",
      )

      const archiveId = randomUUID()
      const archiveTitle = "Panel chat to archive"
      await agent.queueTurn({
        steps: [{ do: "text", chunks: ["archive ready"] }, { do: "end" }],
      })
      await newChat(client, { conversationId: archiveId, agent: agent.kind })
      await sendText(client, archiveId, "seed archive chat")
      await waitFor(
        async () => {
          const view = await client.calls.sessions.get({ conversationId: archiveId })
          return view.messages.some((message) => message.status === "completed")
        },
        (done) => done,
        abort,
        "archive target chat to settle",
      )
      await client.calls.sessions.rename({
        conversationId: archiveId,
        title: archiveTitle,
      })

      await panelPage.locator(PANEL_MESSAGES).click()
      const row = rowFor(archiveTitle)
      await waitFor(
        () => row.count(),
        (count) => count > 0,
        abort,
        `panel Messages to list ${archiveTitle}`,
      )
      const rowRectKey = async () => {
        const box = await row.boundingBox()
        return box ? `${Math.round(box.x)},${Math.round(box.width)}` : null
      }
      const startKey = await rowRectKey()
      for (const deltaX of [40, -40]) {
        await row.hover()
        await row.evaluate((element, dx) => {
          for (let i = 0; i < 6; i += 1) {
            element.dispatchEvent(
              new WheelEvent("wheel", { deltaX: dx, bubbles: true, cancelable: true }),
            )
          }
        }, deltaX)
        await panelPage.evaluate(
          () =>
            new Promise<void>((resolve) =>
              requestAnimationFrame(() => requestAnimationFrame(() => resolve())),
            ),
        )
        assert.equal(await rowRectKey(), startKey, "Messages row does not slide on swipe")
        assert.equal(
          await panelPage.locator('[data-slot*="swipe"], [role="menu"]').count(),
          0,
          "Messages row swipe uncovers no tray or menu",
        )
      }

      await row.focus()
      await panelPage.keyboard.press("Shift+F10")
      const archiveItem = panelPage
        .getByRole("menu", { name: `Actions for ${archiveTitle}` })
        .getByRole("menuitem", { name: "Archive" })
      await waitFor(
        () => archiveItem.count(),
        (count) => count > 0,
        abort,
        "Shift+F10 to open row menu with Archive",
      )
      await archiveItem.click()

      const undoCard = panelPage.locator(UNDO_CARD)
      await waitFor(
        () => undoCard.count(),
        (count) => count > 0,
        abort,
        "archiving from Messages to show Undo card",
      )
      assert.ok((await undoCard.innerText()).includes(archiveTitle))
      assert.equal(
        await undoCard.locator(RANDOM_AVATAR).count(),
        1,
        "Undo card leads with conversation avatar",
      )
      await waitFor(
        async () => {
          const { conversations } = await client.calls.sessions.list({ archived: true })
          return conversations.some((each) => each.conversationId === archiveId)
        },
        (isArchived) => isArchived,
        abort,
        "gateway to archive conversation",
      )
      await undoCard.getByRole("button", { name: /^Undo/ }).click()
      await waitFor(
        async () => {
          const { conversations } = await client.calls.sessions.list({ archived: true })
          return conversations.some((each) => each.conversationId === archiveId)
        },
        (isArchived) => !isArchived,
        abort,
        "Undo to unarchive conversation",
      )
      await waitFor(
        () => row.count(),
        (count) => count > 0,
        abort,
        "Undo to restore row in panel Messages",
      )
      await waitFor(
        () => undoCard.count(),
        (count) => count === 0,
        abort,
        "Undo card to dismiss after Undo",
      )
      assert.deepEqual(panelErrors, [], "menu-bar panel logged no page or console errors")
    } finally {
      await panelPage.close()
    }

    assert.deepEqual(hostWindow.errors(), [])
  },
)
