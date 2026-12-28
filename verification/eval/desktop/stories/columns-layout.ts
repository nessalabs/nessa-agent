import assert from "node:assert/strict"
import type { Page } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { createChatInWindow } from "../pages/workspace.ts"

const SIDEBAR = ".workspace-sidebar"
const SESSION_LIST = ".workspace-list"
const CHAT = ".workspace-chat"
const OVERVIEW = ".workspace-overview-layer[data-open]"
const PANE = "[data-pane-key]"
const PANE_HEADER = ".workspace-pane-header"
const TITLEBAR = ".workspace-titlebar"
const WORKSPACE_WINDOW = ".workspace-window"
const WORKSPACE = "[data-workspace]"
const COMPOSER = "[data-pane-key] [data-composer-field]"
const STUDIO = '[aria-label="nessa Studio Settings"]'

const COLUMN_SELECTORS = [
  ["sidebar", SIDEBAR],
  ["list", SESSION_LIST],
  ["chat", CHAT],
  ["overview", OVERVIEW],
] as const

const SIZES = [
  { width: 1440, height: 900 },
  { width: 1000, height: 700 },
  { width: 760, height: 700 },
] as const

async function measureColumns(page: Page) {
  return page.evaluate((columns) => {
    const drawn: Array<{ name: string; left: number; right: number }> = []
    for (const [name, selector] of columns) {
      const element = document.querySelector(selector)
      if (!element) continue
      const style = getComputedStyle(element)
      const box = element.getBoundingClientRect()
      if (style.display === "none" || style.visibility === "hidden") continue
      if (element.closest("[inert]")) continue
      if (
        (name === "list" || name === "chat") &&
        element.closest("[data-overview-covered]")
      )
        continue
      if (Number(style.opacity) === 0 || box.width < 2 || box.right <= 0) continue
      if (box.left >= window.innerWidth) continue
      drawn.push({ name, left: Math.round(box.left), right: Math.round(box.right) })
    }
    return { drawn, width: window.innerWidth }
  }, COLUMN_SELECTORS)
}

function assertNoColumnOverlap(
  seen: {
    readonly drawn: ReadonlyArray<{
      readonly name: string
      readonly left: number
      readonly right: number
    }>
    readonly width: number
  },
  label: string,
): void {
  const overviewOpen = seen.drawn.some((column) => column.name === "overview")
  const ordered = seen.drawn.filter(
    (column) => !overviewOpen || (column.name !== "chat" && column.name !== "list"),
  )
  for (let i = 1; i < ordered.length; i += 1) {
    const before = ordered[i - 1]
    const after = ordered[i]
    assert.ok(
      after.left >= before.right - 1,
      `${label}: ${after.name} begins at ${after.left}, inside ${before.name} (ends ${before.right})`,
    )
  }
  for (const column of ordered) {
    assert.ok(
      column.left >= -1 && column.right <= seen.width + 1,
      `${label}: ${column.name} [${column.left}, ${column.right}] leaves window (${seen.width})`,
    )
  }
}

async function waitAnimationsSettled(page: Page, abort: AbortSignal): Promise<void> {
  await waitFor(
    () =>
      page.evaluate(
        () =>
          document
            .getAnimations()
            .filter(
              (animation) =>
                animation.playState === "running" &&
                Number.isFinite(Number(animation.effect?.getComputedTiming().endTime)),
            ).length,
      ),
    (running) => running === 0,
    abort,
    "layout animations to settle",
  )
}

export default story(
  {
    rule: "COLUMNS-001",
    scenario: "desktop-columns-no-overlap-no-rail-pane-clipping-and-chat-layout",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const windowHandle = await people.owner.window("chromium", { host: "desktop" })
    const { page } = windowHandle

    await createChatInWindow(
      page,
      client,
      agent,
      "columns layout chat one",
      "columns reply one",
      abort,
    )
    await createChatInWindow(
      page,
      client,
      agent,
      "columns layout chat two",
      "columns reply two",
      abort,
    )

    const noRail = await page.evaluate(
      ({ windowSel, workspaceSel, studioSel }) => {
        const win = document.querySelector(windowSel)
        const ws = document.querySelector(workspaceSel)
        const studio = document.querySelector(studioSel)
        return {
          hasRailAttr: win?.hasAttribute("data-rail") ?? false,
          workspaceLeft: ws ? Math.round(ws.getBoundingClientRect().left) : -1,
          studioText: studio?.textContent?.trim() ?? "",
        }
      },
      { windowSel: WORKSPACE_WINDOW, workspaceSel: WORKSPACE, studioSel: STUDIO },
    )
    assert.equal(noRail.hasRailAttr, false, "window frame must not carry data-rail")
    assert.equal(noRail.workspaceLeft, 0, "workspace starts at window left edge")
    assert.ok(
      noRail.studioText.includes("nessa Studio"),
      `sidebar foot shows nessa Studio, got ${JSON.stringify(noRail.studioText)}`,
    )

    for (const size of SIZES) {
      await page.setViewportSize(size)
      await waitAnimationsSettled(page, abort)

      for (const sidebar of [true, false]) {
        const openNow = await page.evaluate(
          (sel) => document.querySelector(sel)?.getAttribute("data-sidebar") === "open",
          WORKSPACE_WINDOW,
        )
        if (openNow !== sidebar) {
          await page.keyboard.press("ControlOrMeta+KeyB")
          await waitAnimationsSettled(page, abort)
        }
        const seen = await measureColumns(page)
        assertNoColumnOverlap(
          seen,
          `${size.width}x${size.height} sidebar=${String(sidebar)}`,
        )

        const titlebarCentres = await page.evaluate((barSel) => {
          const buttons = Array.from(
            document.querySelectorAll(`${barSel} button`),
          ).filter((el) => el.getClientRects().length > 0)
          return buttons.map((el) => {
            const box = el.getBoundingClientRect()
            return box.top + box.height / 2
          })
        }, TITLEBAR)
        assert.ok(titlebarCentres.length > 0, "titlebar controls rendered")
        for (const centre of titlebarCentres) {
          assert.ok(
            Math.abs(centre - 24) <= 4,
            `${size.width}x${size.height}: titlebar control centre ${centre}px not near 24px`,
          )
        }
      }

      await page.keyboard.press("ControlOrMeta+Shift+KeyA")
      await waitFor(
        () =>
          page.evaluate(
            ([overviewSel, workspaceSel]) =>
              Boolean(document.querySelector(overviewSel)) &&
              document.querySelector(workspaceSel)?.getAttribute("data-content") ===
                "agents",
            [OVERVIEW, WORKSPACE],
          ),
        (open) => open,
        abort,
        "Agents overview to open",
      )
      await waitFor(
        () =>
          page.evaluate((chatSel) => {
            const chat = document.querySelector(chatSel)
            return Boolean(
              chat?.closest("[inert]") || chat?.closest("[data-overview-covered]"),
            )
          }, CHAT),
        (covered) => covered,
        abort,
        "panes under open Agents overview to become covered/inert",
      )
      await waitAnimationsSettled(page, abort)
      const withOverview = await measureColumns(page)
      assertNoColumnOverlap(withOverview, `${size.width}x${size.height} overview=open`)
      await page.keyboard.press("Escape")
      await waitFor(
        () =>
          page.evaluate(
            (sel) =>
              document.querySelector(sel)?.getAttribute("data-content") === "panes",
            WORKSPACE,
          ),
        (onPanes) => onPanes,
        abort,
        "Escape to close Agents overview",
      )
    }

    await page.setViewportSize({ width: 1440, height: 900 })
    const sidebarOpen = await page.evaluate(
      (sel) => document.querySelector(sel)?.getAttribute("data-sidebar") === "open",
      WORKSPACE_WINDOW,
    )
    if (sidebarOpen) {
      await page.keyboard.press("ControlOrMeta+KeyB")
      await waitAnimationsSettled(page, abort)
    }
    await page.keyboard.press("ControlOrMeta+Shift+KeyN")
    await waitFor(
      () => page.locator(PANE).count(),
      (count) => count === 2,
      abort,
      "two panes to open side by side",
    )
    await waitAnimationsSettled(page, abort)

    const chatLayout = await page.evaluate(
      ({ titlebarSel, paneSel, paneHeaderSel }) => {
        const box = (el: Element) => {
          const r = el.getBoundingClientRect()
          return { left: r.left, top: r.top, right: r.right, bottom: r.bottom }
        }
        const barHeight =
          document.querySelector(titlebarSel)?.getBoundingClientRect().height ?? 0
        const controls = Array.from(
          document.querySelectorAll(
            `${titlebarSel} .workspace-titlebar-navigation button, ${titlebarSel} .workspace-titlebar-trailing button`,
          ),
        )
          .filter((el) => el.getClientRects().length > 0)
          .map(box)
        const panes = Array.from(document.querySelectorAll(paneSel)).map((pane) => ({
          headers: Array.from(pane.querySelectorAll(paneHeaderSel)).map((header) => ({
            box: box(header),
            parts: Array.from(
              header.querySelectorAll("button, [data-slot], .workspace-pane-name"),
            )
              .filter((el) => el.getClientRects().length > 0)
              .map(box),
          })),
        }))
        const tabStrips = Array.from(
          document.querySelectorAll('[role="tablist"]'),
        ).filter((list) => !list.closest("#workspace-panel")).length
        return { barHeight, controls, panes, tabStrips }
      },
      { titlebarSel: TITLEBAR, paneSel: PANE, paneHeaderSel: PANE_HEADER },
    )
    assert.equal(chatLayout.tabStrips, 0, "no tab strip drawn for chat panes")
    assert.equal(chatLayout.panes.length, 2)
    for (const [index, pane] of chatLayout.panes.entries()) {
      assert.equal(pane.headers.length, 1, `pane ${index + 1} has exactly one header`)
      const header = pane.headers[0]
      assert.ok(
        header.box.top >= -1 && header.box.bottom <= chatLayout.barHeight + 1,
        `pane ${index + 1} header sits inside titlebar row`,
      )
      for (const part of header.parts) {
        for (const control of chatLayout.controls) {
          const overlaps =
            part.left < control.right - 1 &&
            control.left < part.right - 1 &&
            part.top < control.bottom - 1 &&
            control.top < part.bottom - 1
          assert.equal(
            overlaps,
            false,
            `pane ${index + 1} header overlaps window control`,
          )
        }
      }
    }

    const clipResults = await page.evaluate(
      async ([paneSel, headerSel]) => {
        const results: Array<{
          outside: boolean
          focused: boolean
          top: number
          left: number
          headerShift: number
        }> = []
        for (const element of Array.from(document.querySelectorAll(paneSel))) {
          const header = element.querySelector(headerSel)
          if (!header) continue
          const before = header.getBoundingClientRect().top
          const fixture = document.createElement("button")
          fixture.textContent = "Pane overflow focus fixture"
          fixture.style.position = "absolute"
          fixture.style.top = `${element.clientHeight * 3}px`
          element.append(fixture)
          try {
            const outside =
              fixture.getBoundingClientRect().top > element.getBoundingClientRect().bottom
            fixture.focus()
            await new Promise((resolve) => requestAnimationFrame(resolve))
            results.push({
              outside,
              focused: document.activeElement === fixture,
              top: element.scrollTop,
              left: element.scrollLeft,
              headerShift: header.getBoundingClientRect().top - before,
            })
          } finally {
            fixture.remove()
          }
        }
        return results
      },
      [PANE, PANE_HEADER],
    )
    assert.equal(clipResults.length, 2, "pane clipping verified on both open panes")
    for (const result of clipResults) {
      assert.equal(result.outside, true)
      assert.equal(result.focused, true)
      assert.equal(result.top, 0)
      assert.equal(result.left, 0)
      assert.ok(Math.abs(result.headerShift) <= 0.5)
    }

    const composer = page.locator(COMPOSER).last()
    await composer.fill("unsent draft held on close")
    await page.keyboard.press("ControlOrMeta+KeyW")
    await waitFor(
      () => page.locator(PANE).count(),
      (count) => count === 1,
      abort,
      "ControlOrMeta+W to close the split draft pane",
    )

    assert.deepEqual(windowHandle.errors(), [])
  },
)
