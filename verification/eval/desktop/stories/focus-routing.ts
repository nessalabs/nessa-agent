import assert from "node:assert/strict"
import type { Page } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { closeSettings, openSettings } from "../../src/window-settings.ts"
import { createChatInWindow } from "../pages/workspace.ts"
import { sendText } from "../../src/client-steps.ts"

const WORKSPACE = "[data-workspace]"
const PANE = "[data-pane-key]"
const FOCUSED_PANE = "[data-pane-key][data-pane-focused]"
const SWITCHER_FIELD = '[role="dialog"] input'
const OVERVIEW_ITEM = "[data-overview-item]"

async function waitFocusedComposer(
  page: Page,
  abort: AbortSignal,
  label: string,
  match?: { readonly expectedKey?: string; readonly previousKey?: string },
): Promise<string> {
  const result = await waitFor(
    async () =>
      page.evaluate((focusedSel) => {
        const pane = document.querySelector(focusedSel)
        const key = pane?.getAttribute("data-pane-key") ?? ""
        const active = document.activeElement
        const inPane =
          active?.closest("[data-pane-key]")?.getAttribute("data-pane-key") ?? ""
        return {
          key,
          activeTag: active?.tagName ?? null,
          inPane,
          ok:
            Boolean(key) &&
            active?.matches("[data-composer-field]") === true &&
            inPane === key,
        }
      }, FOCUSED_PANE),
    (state) => {
      if (!state.ok) return false
      if (match?.expectedKey !== undefined && state.key !== match.expectedKey)
        return false
      if (match?.previousKey !== undefined && state.key === match.previousKey)
        return false
      return true
    },
    abort,
    `${label}: caret to land in focused pane composer`,
  )
  return result.key
}

export default story(
  {
    rule: "FOCUS-001",
    scenario: "desktop-focus-follows-focused-pane-switcher-settings-and-overview",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const windowHandle = await people.owner.window("chromium", { host: "desktop" })
    const { page } = windowHandle

    await page.setViewportSize({ width: 1440, height: 900 })
    const chatOneId = await createChatInWindow(
      page,
      client,
      agent,
      "focus routing chat one",
      "focus reply one",
      abort,
    )
    const chatTwoId = await createChatInWindow(
      page,
      client,
      agent,
      "focus routing chat two",
      "focus reply two",
      abort,
    )

    const firstComposer = page.locator(`${FOCUSED_PANE} [data-composer-field]`).first()
    await firstComposer.click()
    await waitFocusedComposer(page, abort, "initial composer click")

    await page.keyboard.press("ControlOrMeta+KeyN")
    await waitFor(
      () => page.locator(`${FOCUSED_PANE} .workspace-pane-home`).count(),
      (count) => count === 1,
      abort,
      "ControlOrMeta+N to show new session home",
    )
    const afterNewKey = await waitFocusedComposer(
      page,
      abort,
      "ControlOrMeta+N new session",
    )

    await page.keyboard.press("ControlOrMeta+Shift+KeyN")
    await waitFor(
      () => page.locator(PANE).count(),
      (count) => count === 2,
      abort,
      "ControlOrMeta+Shift+N to open second pane",
    )
    const paneTwoKey = await waitFocusedComposer(
      page,
      abort,
      "ControlOrMeta+Shift+N new session beside",
      { previousKey: afterNewKey },
    )

    await page.keyboard.press("ControlOrMeta+Shift+Backslash")
    await waitFor(
      () => page.locator(PANE).count(),
      (count) => count === 3,
      abort,
      "ControlOrMeta+Shift+Backslash to split down",
    )
    const paneThreeKey = await waitFocusedComposer(
      page,
      abort,
      "ControlOrMeta+Shift+Backslash split down",
      { previousKey: paneTwoKey },
    )

    await page.keyboard.press("ControlOrMeta+Digit1")
    const paneOneKey = await waitFocusedComposer(page, abort, "ControlOrMeta+1", {
      previousKey: paneThreeKey,
    })
    assert.notEqual(paneOneKey, paneTwoKey)

    await page.keyboard.press("ControlOrMeta+Digit2")
    const backToTwo = await waitFocusedComposer(page, abort, "ControlOrMeta+2", {
      expectedKey: paneTwoKey,
    })
    assert.equal(backToTwo, paneTwoKey)

    await page.keyboard.press("ControlOrMeta+Shift+BracketRight")
    await waitFocusedComposer(page, abort, "ControlOrMeta+Shift+] next pane", {
      previousKey: backToTwo,
    })

    await page.keyboard.press("ControlOrMeta+Shift+BracketLeft")
    await waitFocusedComposer(page, abort, "ControlOrMeta+Shift+[ previous pane")

    await page.keyboard.press("ControlOrMeta+KeyW")
    await waitFor(
      () => page.locator(PANE).count(),
      (count) => count === 2,
      abort,
      "ControlOrMeta+W to close pane",
    )
    await waitFocusedComposer(page, abort, "ControlOrMeta+W close pane")

    await page.keyboard.press("ControlOrMeta+KeyK")
    await waitFor(
      () => page.locator(SWITCHER_FIELD).isVisible(),
      (visible) => visible,
      abort,
      "ControlOrMeta+K quick switcher to open",
    )
    await page.keyboard.press("Escape")
    await waitFocusedComposer(page, abort, "ControlOrMeta+K closed with Escape")

    await openSettings(page, abort, "Appearance")
    await closeSettings(page, abort)
    await waitFocusedComposer(page, abort, "Settings opened and closed")

    await page.keyboard.press("ControlOrMeta+Shift+KeyA")
    await page.keyboard.press("Escape")
    await waitFor(
      () =>
        page.evaluate(
          (sel) => document.querySelector(sel)?.getAttribute("data-content") === "panes",
          WORKSPACE,
        ),
      (onPanes) => onPanes,
      abort,
      "immediate Escape from overview to return to panes",
    )
    await waitFocusedComposer(page, abort, "ControlOrMeta+Shift+A then Escape")

    for (const [chatId, label] of [
      [chatOneId, "working one"],
      [chatTwoId, "working two"],
    ] as const) {
      await agent.queueTurn({
        steps: [
          { do: "text", chunks: [label] },
          { do: "pause", ms: 60_000 },
          { do: "end" },
        ],
      })
      await sendText(client, chatId, label)
      await waitFor(
        async () => {
          const view = await client.sessions.get({ sessionId: chatId })
          return view.messages.some(
            (message) => message.userText === label && message.status === "running",
          )
        },
        (running) => running,
        abort,
        `ongoing turn ${label} to start`,
      )
    }

    await page.keyboard.press("ControlOrMeta+Shift+KeyA")
    await waitFor(
      () =>
        page.evaluate(
          ([workspaceSel, itemSel]) =>
            document.querySelector(workspaceSel)?.getAttribute("data-content") ===
              "agents" &&
            document.querySelectorAll(itemSel).length >= 2 &&
            document.activeElement?.closest(itemSel) !== null,
          [WORKSPACE, OVERVIEW_ITEM],
        ),
      (ready) => ready,
      abort,
      "Agents overview to focus an overview row",
    )
    const beforeWalk = await page.evaluate((itemSel) => {
      const items = Array.from(document.querySelectorAll(itemSel))
        .map((element) => element.getAttribute("data-overview-item"))
        .filter((id): id is string => id !== null)
      const active =
        document.activeElement?.closest(itemSel)?.getAttribute("data-overview-item") ??
        null
      return { items, active }
    }, OVERVIEW_ITEM)
    assert.ok(beforeWalk.active, "overview focused a row")
    const atIndex = beforeWalk.items.indexOf(beforeWalk.active)
    assert.ok(atIndex >= 0, "focused overview row is listed")
    const walkKey = atIndex < beforeWalk.items.length - 1 ? "ArrowDown" : "ArrowUp"

    await page.keyboard.press(walkKey)
    await waitFor(
      () =>
        page.evaluate(
          (itemSel) =>
            document.activeElement
              ?.closest(itemSel)
              ?.getAttribute("data-overview-item") ?? null,
          OVERVIEW_ITEM,
        ),
      (current) => Boolean(current) && current !== beforeWalk.active,
      abort,
      `${walkKey} to walk to adjacent overview row`,
    )

    await page.keyboard.press("Escape")
    await waitFor(
      () =>
        page.evaluate(
          (sel) => document.querySelector(sel)?.getAttribute("data-content") === "panes",
          WORKSPACE,
        ),
      (onPanes) => onPanes,
      abort,
      "Escape to leave Agents overview",
    )
    await waitFocusedComposer(page, abort, "Escape from Agents overview")

    await page.keyboard.press("ControlOrMeta+KeyW")
    await waitFor(
      () => page.locator(PANE).count(),
      (count) => count === 1,
      abort,
      "close remaining split pane",
    )
    assert.deepEqual(windowHandle.errors(), [])
  },
)
