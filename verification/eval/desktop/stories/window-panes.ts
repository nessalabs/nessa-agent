import assert from "node:assert/strict"
import type { Page } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chatRow } from "../pages/rows.ts"
import { createChatInWindow } from "../pages/workspace.ts"

const WORKSPACE = "[data-workspace]"
const SIDEBAR = ".workspace-sidebar"
const CHAT = ".workspace-chat"
const PANE = "[data-pane-key]"
const FOCUSED_PANE = "[data-pane-key][data-pane-focused]"
const PANE_HEADER = ".workspace-pane-header"
const PANE_HOME = ".workspace-pane-home"
const PANE_EDGE = ".split-panes-pane-edge"
const TITLEBAR = ".workspace-titlebar"

const AT_REST = 2

function headersNow(page: Page) {
  return page.evaluate(
    ({ titlebarSel, paneSel, headerSel }) => {
      const laidOutLeft = (el: HTMLElement) => {
        let left = el.offsetLeft
        for (
          let parent = el.offsetParent as HTMLElement | null;
          parent;
          parent = parent.offsetParent as HTMLElement | null
        )
          left += parent.offsetLeft + parent.clientLeft
        return left
      }
      const awayFromLayout = (el: HTMLElement) => {
        const drawn = el.getBoundingClientRect()
        return Math.max(
          Math.abs(drawn.left - laidOutLeft(el)),
          Math.abs(drawn.width - el.offsetWidth),
        )
      }
      const box = (el: Element) => {
        const b = el.getBoundingClientRect()
        return { left: b.left, top: b.top, right: b.right, bottom: b.bottom }
      }
      const shown = (el: Element) => el.getClientRects().length > 0
      const barEl = document.querySelector(titlebarSel)
      const barStyle = barEl ? getComputedStyle(barEl) : null
      return {
        away: Math.max(
          ...Array.from(
            document.querySelectorAll<HTMLElement>(
              `${paneSel}, ${paneSel} ${headerSel} :is(button, .workspace-pane-name)`,
            ),
          )
            .filter(shown)
            .map(awayFromLayout),
        ),
        barHeight: barEl?.getBoundingClientRect().height ?? 0,
        barFill: barStyle?.backgroundColor ?? "",
        barRule: barStyle?.boxShadow ?? "",
        tabStrips: Array.from(document.querySelectorAll('[role="tablist"]')).filter(
          (list) => !list.closest("#workspace-panel"),
        ).length,
        controls: Array.from(
          document.querySelectorAll(
            `${titlebarSel} .workspace-titlebar-navigation button, ${titlebarSel} .workspace-titlebar-trailing button`,
          ),
        )
          .filter(shown)
          .map(box),
        panes: Array.from(document.querySelectorAll(paneSel)).map((each) => ({
          scrollTop: each.scrollTop,
          scrollLeft: each.scrollLeft,
          headers: Array.from(each.querySelectorAll(headerSel)).map((h) => ({
            box: box(h),
            parts: Array.from(h.querySelectorAll("button, .workspace-pane-name"))
              .filter(shown)
              .map(box),
          })),
        })),
      }
    },
    { titlebarSel: TITLEBAR, paneSel: PANE, headerSel: PANE_HEADER },
  )
}

async function assertOneHeaderPerChat(
  page: Page,
  when: string,
  abort: AbortSignal,
): Promise<void> {
  const state = await waitFor(
    () => headersNow(page),
    ({ panes, away }) => panes.length > 0 && away < AT_REST,
    abort,
    `${when}: panes and headers to be drawn where they are laid out`,
  )
  assert.equal(state.tabStrips, 0, `${when}: no tab strip drawn for chats`)
  assert.equal(state.barFill, "rgba(0, 0, 0, 0)", `${when}: titlebar transparent`)
  assert.equal(state.barRule, "none", `${when}: titlebar has no rule`)
  for (const [index, pane] of state.panes.entries()) {
    assert.equal(pane.scrollTop, 0, `${when}: pane ${index + 1} scrollTop 0`)
    assert.equal(pane.scrollLeft, 0, `${when}: pane ${index + 1} scrollLeft 0`)
    assert.equal(pane.headers.length, 1, `${when}: pane ${index + 1} has 1 header`)
    const header = pane.headers[0]
    assert.ok(
      header.box.top >= -1 && header.box.bottom <= state.barHeight + 1,
      `${when}: pane ${index + 1} header in titlebar row`,
    )
    for (const part of header.parts) {
      for (const control of state.controls) {
        const overlaps =
          part.left < control.right - 1 &&
          control.left < part.right - 1 &&
          part.top < control.bottom - 1 &&
          control.top < part.bottom - 1
        assert.equal(overlaps, false, `${when}: pane ${index + 1} header clears controls`)
      }
    }
  }
}

export default story(
  {
    rule: "WINPANE-001",
    scenario: "window-beside-panes-sidebar-parking-flat-surface-and-headers",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const windowHandle = await people.owner.window("chromium", { host: "desktop" })
    const { page } = windowHandle

    await page.setViewportSize({ width: 1440, height: 900 })
    await createChatInWindow(
      page,
      client,
      agent,
      "window panes main chat",
      "window panes main reply",
      abort,
    )
    const secondId = await createChatInWindow(
      page,
      client,
      agent,
      "window panes beside chat",
      "window panes beside reply",
      abort,
    )

    await page.keyboard.press("ControlOrMeta+KeyB")
    await waitFor(
      () =>
        page.evaluate(
          (sidebarSel) =>
            document.querySelector(sidebarSel)?.getAttribute("aria-hidden") === "true",
          SIDEBAR,
        ),
      (hidden) => hidden,
      abort,
      "sidebar to fold and hide from assistive tech",
    )

    const secondRow = chatRow(page, secondId).first()
    await waitFor(
      () => secondRow.isVisible(),
      (visible) => visible,
      abort,
      "second chat row to be visible for beside open",
    )
    await page.keyboard.press("ControlOrMeta+Shift+KeyN")
    await waitFor(
      () => page.locator(PANE).count(),
      (count) => count === 2,
      abort,
      "two panes to open side by side",
    )
    await waitFor(
      () => page.locator(`${CHAT} ${PANE_EDGE}[data-axis="x"]`).count(),
      (count) => count === 1,
      abort,
      "vertical hairline edge between two side-by-side panes",
    )

    const gutters = await waitFor(
      () =>
        page.evaluate(
          (paneSel) =>
            Array.from(document.querySelectorAll(paneSel)).map((pane) => {
              const composer = pane.querySelector(".desktop-composer")
              return composer
                ? Math.round(
                    pane.getBoundingClientRect().right -
                      composer.getBoundingClientRect().right,
                  )
                : null
            }),
          PANE,
        ),
      (each) => each.length === 2 && each.every((gutter) => gutter !== null),
      abort,
      "both panes to draw their composers",
    )
    assert.equal(gutters.length, 2, "both side-by-side panes measured for gutters")
    for (const gutter of gutters) {
      assert.ok(
        gutter !== null && gutter >= 16,
        `pane composer right gutter ${String(gutter)}px >= 16px`,
      )
    }

    await assertOneHeaderPerChat(page, "beside the session list", abort)

    const home = page.locator(FOCUSED_PANE)
    await waitFor(
      () =>
        page.evaluate(
          ([focusedSel, homeSel]) => {
            const pane = document.querySelector(focusedSel)
            if (!pane?.querySelector(homeSel)) return false
            const title = pane
              .querySelector("[data-shown] .workspace-pane-title")
              ?.textContent?.trim()
            return title === "New chat"
          },
          [FOCUSED_PANE, PANE_HOME],
        ),
      (named) => named,
      abort,
      "new session beside to name itself in its header",
    )
    assert.equal(await home.locator(PANE_HOME).count(), 1)

    await page.keyboard.press("ControlOrMeta+Alt+KeyS")
    await waitFor(
      () => page.locator(`${WORKSPACE}[data-panes-alone]`).count(),
      (count) => count === 1,
      abort,
      "session list to hide so panes stand alone",
    )
    await assertOneHeaderPerChat(page, "with the panes alone", abort)

    await page.keyboard.press("ControlOrMeta+KeyW")
    await waitFor(
      () => page.locator(PANE).count(),
      (count) => count === 1,
      abort,
      "ControlOrMeta+W to close the pane beside",
    )

    await page.keyboard.press("ControlOrMeta+KeyB")
    await waitFor(
      () =>
        page.evaluate(
          (sidebarSel) =>
            document.querySelector(sidebarSel)?.getAttribute("aria-hidden") !== "true",
          SIDEBAR,
        ),
      (shown) => shown,
      abort,
      "sidebar to unfold and become reachable again",
    )

    await page
      .locator(`${SIDEBAR} nav`)
      .getByText("Conversations", { exact: true })
      .first()
      .click()
    await waitFor(
      () => page.locator(`${WORKSPACE}[data-list="open"]`).count(),
      (count) => count === 1,
      abort,
      "choosing Conversations channel to show session list again",
    )
    assert.equal(await page.locator(PANE).count(), 1)

    assert.deepEqual(windowHandle.errors(), [])
  },
)
