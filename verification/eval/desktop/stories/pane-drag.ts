import assert from "node:assert/strict"
import type { Page } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"

const WORKSPACE = "[data-workspace]"
const PANE = "[data-pane-key]"
const PANE_BODY = ".workspace-pane-body"
const PANE_DRAG_HANDLE = "[data-drag-pane]"
const DRAG_GHOST = ".split-panes-ghost"
const DRAG_PLACEHOLDER = ".split-panes-placeholder"
const DRAG_SHIELD = ".split-panes-shield"
const LIFTED = "[data-drag-lifted]"
const DRAGGING = "[data-workspace][data-drag-carrying], [data-workspace][data-drag-card]"
const DROP_ANNOUNCER = "[data-workspace] .split-panes-announcer"

type PaneBox = {
  readonly key: string
  readonly x: number
  readonly y: number
  readonly w: number
  readonly h: number
}

async function paneBoxes(page: Page): Promise<PaneBox[]> {
  return page.evaluate((sel) => {
    return Array.from(document.querySelectorAll(sel))
      .map((el) => {
        const r = el.getBoundingClientRect()
        return {
          key: el.getAttribute("data-pane-key") ?? "",
          x: r.left,
          y: r.top,
          w: r.width,
          h: r.height,
        }
      })
      .sort((a, b) => (Math.abs(a.x - b.x) > 4 ? a.x - b.x : a.y - b.y))
  }, PANE)
}

async function paneOrder(page: Page): Promise<string[]> {
  return (await paneBoxes(page)).map((p) => p.key)
}

async function dragResidueCount(page: Page): Promise<number> {
  return page.evaluate(
    ([ghost, placeholder, shield, lifted, dragging]) => {
      return (
        document.querySelectorAll(ghost).length +
        document.querySelectorAll(placeholder).length +
        document.querySelectorAll(shield).length +
        document.querySelectorAll(lifted).length +
        document.querySelectorAll(dragging).length
      )
    },
    [DRAG_GHOST, DRAG_PLACEHOLDER, DRAG_SHIELD, LIFTED, DRAGGING],
  )
}

async function liftPane(page: Page, index: number, abort: AbortSignal): Promise<void> {
  await waitFor(
    () => page.locator("[data-split-flying]").count(),
    (count) => count === 0,
    abort,
    "panes to finish moving before a lift",
  )
  const handle = page.locator(PANE).nth(index).locator(PANE_DRAG_HANDLE).first()
  const start = await handle.evaluate((header) => {
    const box = header.getBoundingClientRect()
    const y = box.top + box.height / 2
    for (let x = box.left + 24; x < box.right - 8; x += 8) {
      const hit = document.elementFromPoint(x, y)
      if (!hit || !header.contains(hit)) continue
      const control = hit.closest("button, input, textarea, a, [role='menuitem']")
      if (!control || !header.contains(control)) return { x, y }
    }
    return null
  })
  assert.ok(start !== null, `pane ${index} drag handle must have a spot free of controls`)
  await page.mouse.move(start.x, start.y)
  await page.mouse.down()
  await page.mouse.move(start.x + 18, start.y + 12, { steps: 6 })
  await waitFor(
    () => page.locator(DRAGGING).count(),
    (count) => count > 0,
    abort,
    `pane ${index} to lift into drag carry`,
  )
}

export default story(
  {
    rule: "DRAG-001",
    scenario: "pane-drag-placement-cancel-swap-and-resize",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, abort }) => {
    const windowHandle = await people.owner.window("chromium", { host: "desktop" })
    const { page } = windowHandle

    await page.setViewportSize({ width: 1440, height: 900 })
    await waitFor(
      () => page.locator(PANE).count(),
      (count) => count >= 1,
      abort,
      "initial pane to render",
    )

    const sidebarState = await page.locator(WORKSPACE).getAttribute("data-sidebar")
    if (sidebarState === "open") {
      await page.keyboard.press("ControlOrMeta+b")
      await waitFor(
        async () => {
          const ws = page.locator(WORKSPACE)
          if ((await ws.count()) === 0) return null
          return ws.getAttribute("data-sidebar")
        },
        (val) => val !== "open",
        abort,
        "sidebar to close before drag checks",
      )
    }

    if ((await page.locator(WORKSPACE).getAttribute("data-list")) === "open") {
      await page.keyboard.press("ControlOrMeta+Alt+KeyS")
      await waitFor(
        () => page.locator(WORKSPACE).getAttribute("data-list"),
        (val) => val !== "open",
        abort,
        "session list to close before drag checks",
      )
    }

    while ((await page.locator(PANE).count()) < 4) {
      const next = (await page.locator(PANE).count()) + 1
      await waitFor(
        () => page.locator("[data-split-flying]").count(),
        (count) => count === 0,
        abort,
        "panes to finish moving before the next split",
      )
      const widths = (await paneBoxes(page)).map((box) => box.w)
      const widest = widths.indexOf(Math.max(...widths))
      await page.keyboard.press(`ControlOrMeta+${widest + 1}`)
      await page.keyboard.press(
        next <= 3 ? "ControlOrMeta+Shift+n" : "ControlOrMeta+Shift+Backslash",
      )
      await waitFor(
        () => page.locator(PANE).count(),
        (count) => count === next,
        abort,
        `pane count to reach ${next}`,
      )
    }

    const placement = await page.locator(PANE).evaluateAll(
      (panes, bodySel) =>
        panes.map((pane) => {
          const root = getComputedStyle(pane)
          const body = pane.querySelector(bodySel)
          const child = body ? getComputedStyle(body) : null
          const vars = ["cx", "cw", "ci", "cn", "ry", "rh", "ri", "rn"]
          return {
            key: pane.getAttribute("data-pane-key"),
            root: Object.fromEntries(
              vars.map((v) => [v, root.getPropertyValue(`--${v}`).trim()]),
            ),
            child: child
              ? Object.fromEntries(
                  vars.map((v) => [v, child.getPropertyValue(`--${v}`).trim()]),
                )
              : null,
          }
        }),
      PANE_BODY,
    )
    assert.equal(placement.length, 4)
    assert.ok(
      placement.some((p) => Number(p.root.cx) > 0),
      "at least one placed pane must have nonzero --cx",
    )
    const initialDefaults: Record<string, string> = {
      cx: "0",
      cw: "1",
      ci: "0",
      cn: "1",
      ry: "0",
      rh: "1",
      ri: "0",
      rn: "1",
    }
    for (const p of placement) {
      assert.ok(p.child !== null, `pane ${p.key} must have a body`)
      for (const [name, expected] of Object.entries(initialDefaults)) {
        assert.equal(
          p.child[name],
          expected,
          `pane ${p.key} body must not inherit --${name}`,
        )
      }
    }

    const beforeEscape = await paneOrder(page)
    const boxes4 = await paneBoxes(page)
    await liftPane(page, 0, abort)
    await page.mouse.move(boxes4[2].x + boxes4[2].w / 2, boxes4[2].y + boxes4[2].h / 2, {
      steps: 10,
    })
    await page.keyboard.press("Escape")
    await page.mouse.up()
    await waitFor(
      () => dragResidueCount(page),
      (count) => count === 0,
      abort,
      "drag residue to clear after Escape",
    )
    assert.deepEqual(await paneOrder(page), beforeEscape)

    await page.keyboard.press("ControlOrMeta+w")
    await waitFor(
      () => page.locator(PANE).count(),
      (count) => count === 3,
      abort,
      "pane count to drop to 3 columns",
    )

    const cols = await paneBoxes(page)
    assert.equal(cols.length, 3)
    const beforeSwap = cols.map((c) => c.key)
    await liftPane(page, 0, abort)
    const target = cols[2]
    await page.mouse.move(target.x + target.w / 2, target.y + target.h / 2, { steps: 15 })
    await waitFor(
      async () => {
        const announcer = page.locator(DROP_ANNOUNCER).first()
        if ((await announcer.count()) === 0) return ""
        return (await announcer.textContent()) ?? ""
      },
      (text) => /swap/i.test(text),
      abort,
      "drop announcer to offer Swap over target column",
    )
    await page.mouse.up()
    await waitFor(
      () => dragResidueCount(page),
      (count) => count === 0,
      abort,
      "drag residue to clear after swap commit",
    )
    await waitFor(
      async () => (await paneOrder(page)).join(","),
      (joined) => joined !== beforeSwap.join(","),
      abort,
      "pane order to change after swap commit",
    )

    const colsBeforeResize = await paneBoxes(page)
    await liftPane(page, 0, abort)
    await page.mouse.move(
      colsBeforeResize[2].x + colsBeforeResize[2].w / 2,
      colsBeforeResize[2].y + colsBeforeResize[2].h / 2,
      { steps: 10 },
    )
    await page.setViewportSize({ width: 1240, height: 800 })
    await waitFor(
      () => dragResidueCount(page),
      (count) => count === 0,
      abort,
      "viewport resize to cancel active drag immediately",
    )
    await page.mouse.up()

    const afterResize = await paneBoxes(page)
    for (const p of afterResize) {
      assert.ok(
        p.x >= -2 && p.y >= -2 && p.x + p.w <= 1242 && p.y + p.h <= 802,
        `pane ${p.key} stayed inside resized viewport: ${JSON.stringify(p)}`,
      )
    }

    assert.deepEqual(windowHandle.errors(), [])
  },
)
