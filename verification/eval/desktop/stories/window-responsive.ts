import assert from "node:assert/strict"
import type { Page } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { closeSettings, openSettings } from "../../src/window-settings.ts"
import { createChatInWindow } from "../pages/workspace.ts"

const WORKSPACE = "[data-workspace]"
const PANE = "[data-pane-key]"
const FOCUSED_PANE = "[data-pane-key][data-pane-focused]"
const PANE_HOME = ".workspace-pane-home"
const SETTINGS = ".settings"
const OVERVIEW = ".workspace-overview-layer"
const OVERVIEW_HEADER = ".agents-overview-header"
const OVERVIEW_SCROLL = ".agents-overview-scroll"
const OVERVIEW_COUNT = ".agents-overview-counts button"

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
    "responsive layout animations to settle",
  )
}

export default story(
  {
    rule: "RESP-001",
    scenario:
      "desktop-responsive-composer-chips-settings-fold-home-shape-and-overview-header",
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
      "responsive layout chat one",
      "responsive reply one",
      abort,
    )
    await createChatInWindow(
      page,
      client,
      agent,
      "responsive layout chat two",
      "responsive reply two",
      abort,
    )

    await page.keyboard.press("ControlOrMeta+KeyN")
    await waitFor(
      () => page.locator(`${FOCUSED_PANE} ${PANE_HOME}`).count(),
      (count) => count === 1,
      abort,
      "new session home to open",
    )
    const homeDraft = "draft survives home shape crossing"
    const homeField = page.locator(`${FOCUSED_PANE} textarea`).first()
    await homeField.fill(homeDraft)

    for (const viewport of [
      { width: 580, height: 560 },
      { width: 1280, height: 860 },
    ]) {
      await page.setViewportSize(viewport)
      await waitAnimationsSettled(page, abort)
      const kept = await page.evaluate((sel) => {
        const field = document.querySelector(sel) as HTMLTextAreaElement | null
        return field?.value ?? ""
      }, `${FOCUSED_PANE} textarea`)
      assert.equal(
        kept,
        homeDraft,
        `home draft preserved across ${viewport.width}x${viewport.height}`,
      )
    }

    await page.setViewportSize({ width: 1280, height: 820 })
    await page.keyboard.press("ControlOrMeta+Shift+KeyN")
    await waitFor(
      () => page.locator(PANE).count(),
      (count) => count === 2,
      abort,
      "two panes to open for composer chip overlap check",
    )
    for (const width of [1280, 960, 760]) {
      await page.setViewportSize({ width, height: 820 })
      await waitAnimationsSettled(page, abort)
      const checked = await page.evaluate((paneSel) => {
        const issues: string[] = []
        const counts: number[] = []
        for (const pane of Array.from(document.querySelectorAll(paneSel))) {
          const controls = Array.from(
            pane.querySelectorAll(".desktop-composer button"),
          ).filter((el) => {
            const box = el.getBoundingClientRect()
            return box.width > 0 && box.height > 0
          })
          counts.push(controls.length)
          for (let i = 0; i < controls.length; i += 1) {
            const a = controls[i].getBoundingClientRect()
            for (let j = i + 1; j < controls.length; j += 1) {
              const b = controls[j].getBoundingClientRect()
              if (
                a.left < b.right - 1 &&
                b.left < a.right - 1 &&
                a.top < b.bottom - 1 &&
                b.top < a.bottom - 1
              ) {
                issues.push(
                  `${controls[i].textContent?.trim()} overlaps ${controls[j].textContent?.trim()}`,
                )
              }
            }
          }
        }
        return { issues, counts }
      }, PANE)
      assert.equal(checked.counts.length, 2, `two panes measured at width ${width}`)
      assert.ok(
        checked.counts.every((count) => count >= 2),
        `each pane must render >= 2 composer controls at width ${width}, got ${JSON.stringify(checked.counts)}`,
      )
      assert.deepEqual(
        checked.issues,
        [],
        `composer controls must not overlap at width ${width}: ${checked.issues.join("; ")}`,
      )
    }

    await page.keyboard.press("ControlOrMeta+KeyW")
    await waitFor(
      () => page.locator(PANE).count(),
      (count) => count === 1,
      abort,
      "close extra split pane",
    )

    await openSettings(page, abort, "Appearance")
    await page.setViewportSize({ width: 580, height: 700 })
    await waitFor(
      () =>
        page.evaluate(
          (sel) => document.querySelector(sel)?.getAttribute("data-sidebar") === "closed",
          SETTINGS,
        ),
      (folded) => folded,
      abort,
      "Settings sidebar to fold at narrow width",
    )
    await page.setViewportSize({ width: 1100, height: 760 })
    await waitFor(
      () =>
        page.evaluate(
          (sel) => document.querySelector(sel)?.getAttribute("data-sidebar") === "open",
          SETTINGS,
        ),
      (open) => open,
      abort,
      "Settings sidebar to unfold at wide width",
    )
    await closeSettings(page, abort)

    await page.keyboard.press("ControlOrMeta+Shift+KeyA")
    await waitFor(
      () =>
        page.evaluate(
          ([overviewSel, workspaceSel]) =>
            Boolean(document.querySelector(`${overviewSel}[data-open]`)) &&
            document.querySelector(workspaceSel)?.getAttribute("data-content") ===
              "agents",
          [OVERVIEW, WORKSPACE],
        ),
      (open) => open,
      abort,
      "Agents overview to open for header check",
    )
    await page.locator(OVERVIEW_HEADER).waitFor()
    await page.getByRole("button", { name: "Show All", exact: true }).click()
    const headerCheck = await page.evaluate(
      ([headerSel, scrollSel]) => {
        const header = document.querySelector(headerSel)?.getBoundingClientRect()
        const scroll = document.querySelector(scrollSel)?.getBoundingClientRect()
        return {
          hasHeader: Boolean(header && header.height > 0),
          hasScroll: Boolean(scroll && scroll.height > 0),
          belowHeader: Boolean(header && scroll && scroll.top >= header.bottom - 1),
        }
      },
      [OVERVIEW_HEADER, OVERVIEW_SCROLL],
    )
    assert.equal(headerCheck.hasHeader, true, "Agents overview header visible")
    assert.equal(headerCheck.hasScroll, true, "Agents overview scroll region visible")
    assert.equal(
      headerCheck.belowHeader,
      true,
      "Agents overview list starts below its header",
    )

    await waitFor(
      () => page.locator(OVERVIEW_COUNT).count(),
      (count) => count >= 1,
      abort,
      "Agents overview count toggle to render",
    )
    await page.locator(OVERVIEW_COUNT).first().click()
    await waitFor(
      () =>
        page.evaluate(
          (sel) => document.querySelector(sel)?.getAttribute("aria-pressed") === "true",
          OVERVIEW_COUNT,
        ),
      (pressed) => pressed,
      abort,
      "overview count filter to press",
    )
    await page.keyboard.press("Escape")
    await waitFor(
      () =>
        page.evaluate(
          (sel) => document.querySelector(sel)?.getAttribute("aria-pressed") !== "true",
          OVERVIEW_COUNT,
        ),
      (cleared) => cleared,
      abort,
      "first Escape in overview to clear active count filter",
    )
    await page.keyboard.press("Escape")
    await waitFor(
      () =>
        page.evaluate(
          (sel) => document.querySelector(sel)?.getAttribute("data-content") === "panes",
          WORKSPACE,
        ),
      (closed) => closed,
      abort,
      "second Escape to leave Agents overview",
    )

    assert.deepEqual(windowHandle.errors(), [])
  },
)
