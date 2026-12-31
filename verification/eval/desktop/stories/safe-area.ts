import assert from "node:assert/strict"
import type { Page } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { closeSettings } from "../../src/window-settings.ts"
import { createChatInWindow } from "../pages/workspace.ts"

const SAFE_AREA_EXEMPT = [
  ".workspace-titlebar",
  ".desktop-header-image:not([data-adjusting])",
  ".settings-titlebar",
  "[data-slot='app-shell-titlebar']",
  ".desktop-tooltip",
  ".desktop-column-sizer",
  ".desktop-ambient-light",
].join(", ")

type SafeAreaViolation = {
  readonly step: string
  readonly label: string
  readonly safe: number
  readonly bar: number
}

function installSafeAreaSampler(page: Page): Promise<void> {
  return page.evaluate((exempt) => {
    const state = {
      bad: [] as SafeAreaViolation[],
      frames: 0,
      active: false,
      step: "",
    }
    ;(window as unknown as { __evalSafeArea?: typeof state }).__evalSafeArea = state
    const corners = new WeakMap<Element, { safe: number; bar: number }>()
    const cornerOf = (surface: Element) => {
      const held = corners.get(surface)
      if (held) return held
      const px = (token: string) => {
        const probe = document.createElement("div")
        probe.style.cssText = `position:absolute;visibility:hidden;width:var(${token})`
        surface.append(probe)
        const width = probe.getBoundingClientRect().width
        probe.remove()
        return width
      }
      const measured = {
        safe: px("--desktop-titlebar-safe-start"),
        bar: px("--desktop-titlebar-height"),
      }
      corners.set(surface, measured)
      return measured
    }
    const sample = () => {
      if (!state.active) return
      state.frames += 1
      const surfaces = Array.from(document.querySelectorAll("[data-surface]"))
      const surface = surfaces[surfaces.length - 1]
      if (surface) {
        const { safe, bar } = cornerOf(surface)
        if (safe > 0 && bar > 0) {
          for (const el of Array.from(document.body.querySelectorAll("*"))) {
            const r = el.getBoundingClientRect()
            if (r.right <= 0 || r.left >= safe || r.top >= bar || r.bottom <= 0) continue
            if (r.width === 0 && r.height === 0) continue
            const replaced = /^(IMG|CANVAS|VIDEO|svg|PRE|INPUT|TEXTAREA|BUTTON)$/.test(
              el.tagName,
            )
            const text = Array.from(el.childNodes).some(
              (n) => n.nodeType === 3 && (n.textContent ?? "").trim().length > 0,
            )
            if (!replaced && !text) continue
            if (el.parentElement?.closest("svg")) continue
            if (el.closest(exempt)) continue
            if (
              typeof el.checkVisibility === "function" &&
              !el.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true })
            ) {
              continue
            }
            let box = { l: r.left, t: r.top, r: r.right, b: r.bottom }
            for (
              let parent = el.parentElement;
              parent && box.r > box.l && box.b > box.t;
              parent = parent.parentElement
            ) {
              const style = getComputedStyle(parent)
              if (
                style.overflowX !== "visible" ||
                style.overflowY !== "visible" ||
                style.clipPath !== "none"
              ) {
                const ar = parent.getBoundingClientRect()
                box = {
                  l: Math.max(box.l, ar.left),
                  t: Math.max(box.t, ar.top),
                  r: Math.min(box.r, ar.right),
                  b: Math.min(box.b, ar.bottom),
                }
              }
            }
            const inWidth = Math.min(box.r, safe) - Math.max(box.l, 0)
            const inHeight = Math.min(box.b, bar) - Math.max(box.t, 0)
            if (inWidth > 1 && inHeight > 1) {
              const said = el.textContent || el.getAttribute("aria-label") || ""
              const label =
                said.trim().slice(0, 24) || el.outerHTML.slice(0, 120).trim()
              state.bad.push({ step: state.step, label, safe, bar })
            }
          }
        }
      }
      requestAnimationFrame(sample)
    }
    ;(
      window as unknown as {
        __evalSafeWatch?: (name: string) => void
        __evalSafeStop?: () => SafeAreaViolation[]
      }
    ).__evalSafeWatch = (name: string) => {
      state.step = name
      state.active = true
      requestAnimationFrame(sample)
    }
    ;(
      window as unknown as {
        __evalSafeStop?: () => SafeAreaViolation[]
      }
    ).__evalSafeStop = () => {
      state.active = false
      const found = state.bad.slice()
      state.bad = []
      return found
    }
  }, SAFE_AREA_EXEMPT)
}

async function watchStep(
  page: Page,
  name: string,
  act: () => Promise<void>,
): Promise<readonly SafeAreaViolation[]> {
  await page.evaluate(
    (stepName) =>
      (window as unknown as { __evalSafeWatch?: (n: string) => void }).__evalSafeWatch?.(
        stepName,
      ),
    name,
  )
  await act()
  await page.evaluate(
    () =>
      new Promise<void>((resolve) => {
        let count = 0
        const tick = () => {
          count += 1
          const moving = document
            .getAnimations()
            .some(
              (a) =>
                (a.playState === "running" || a.pending) &&
                a.effect?.getTiming?.().iterations !== Infinity,
            )
          if (count < 10 || (moving && count < 45)) requestAnimationFrame(tick)
          else resolve()
        }
        requestAnimationFrame(tick)
      }),
  )
  return page.evaluate(
    () =>
      (
        window as unknown as { __evalSafeStop?: () => SafeAreaViolation[] }
      ).__evalSafeStop?.() ?? [],
  )
}

export default story(
  {
    rule: "SAFEAREA-001",
    scenario: "titlebar-safe-area-protected-across-transitions",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const opened = await people.owner.window("chromium")
    const page = opened.page

    await page.setViewportSize({ width: 1440, height: 900 })
    await createChatInWindow(
      page,
      client,
      agent,
      "open chat for safe area check",
      "safe area check ready",
      abort,
    )
    await page.evaluate(() => {
      document.documentElement.dataset.platform = "macos"
    })
    await installSafeAreaSampler(page)

    const controlBad = await watchStep(page, "positive-control", async () => {
      await page.evaluate(() => {
        const probe = document.createElement("div")
        probe.textContent = "verify-control"
        probe.style.cssText =
          "position:fixed;left:8px;top:8px;z-index:99999;font:12px sans-serif"
        document.body.append(probe)
        requestAnimationFrame(() =>
          requestAnimationFrame(() => requestAnimationFrame(() => probe.remove())),
        )
      })
    })
    assert.ok(
      controlBad.some((entry) => entry.label === "verify-control"),
      "safe-area sampler catches a probe placed at (8, 8)",
    )

    for (const size of [
      { width: 1440, height: 900 },
      { width: 1000, height: 700 },
    ]) {
      await page.setViewportSize(size)
      const violations: SafeAreaViolation[] = []
      const run = async (label: string, act: () => Promise<void>) => {
        violations.push(
          ...(await watchStep(page, `${size.width}x${size.height} ${label}`, act)),
        )
      }

      await run("sidebar hide", () => page.keyboard.press("ControlOrMeta+KeyB"))
      await run("sidebar show", () => page.keyboard.press("ControlOrMeta+KeyB"))
      await run("session list hide", () => page.keyboard.press("ControlOrMeta+Alt+KeyS"))
      await run("session list show", () => page.keyboard.press("ControlOrMeta+Alt+KeyS"))
      await run("split beside", () => page.keyboard.press("ControlOrMeta+Shift+KeyN"))
      await run("close split", () => page.keyboard.press("ControlOrMeta+KeyW"))
      await run("open settings", () => page.keyboard.press("ControlOrMeta+Comma"))
      await run("settings sidebar hide", () => page.keyboard.press("ControlOrMeta+KeyB"))
      await run("settings sidebar show", () => page.keyboard.press("ControlOrMeta+KeyB"))
      await run("close settings", () => closeSettings(page, abort))
      await run("open overview", async () => {
        await page.locator(".desktop-composer [data-composer-field]").first().click()
        await page.keyboard.press("ControlOrMeta+Shift+KeyA")
      })
      await run("leave overview", () => page.keyboard.press("Escape"))

      assert.deepEqual(
        violations,
        [],
        `safe-area violations at ${size.width}x${size.height}: ${JSON.stringify(violations.slice(0, 3))}`,
      )
    }

    await waitFor(
      () => page.locator("[data-pane-key]").count(),
      (count) => count > 0,
      abort,
      "workspace panes to remain mounted after safe-area transitions",
    )
    assert.deepEqual(opened.errors(), [])
  },
)
