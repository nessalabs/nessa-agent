import assert from "node:assert/strict"
import { gateway, story, waitFor } from "../../src/index.ts"

const SIZES: Readonly<Record<string, number>> = { tab: 22, sm: 26, md: 28, lg: 32 }

export default story(
  {
    rule: "ICONBTN-001",
    scenario: "icon-buttons-contract-hover-and-focus",
    needs: ["world.local", "world.window.chromium"],
    world: { gateway: gateway.local() },
  },
  async ({ people, abort }) => {
    const window = await people.owner.window("chromium")
    const page = window.page

    await waitFor(
      () => page.locator(".desktop-icon-button:visible").count(),
      (count) => count > 0,
      abort,
      "visible desktop icon buttons to mount",
    )

    const contract = await page.evaluate((expected) => {
      const failures: string[] = []
      const buttons = Array.from(document.querySelectorAll(".desktop-icon-button"))
      for (const node of buttons) {
        const button = node as HTMLButtonElement
        const box = button.getBoundingClientRect()
        if (box.width === 0 && box.height === 0) continue
        const name = button.getAttribute("aria-label") ?? ""
        const sizeKey = button.dataset.size ?? ""
        const want = Object.hasOwn(expected, sizeKey) ? expected[sizeKey] : undefined
        if (want === undefined) {
          failures.push(`${name}: unknown size ${sizeKey}`)
          continue
        }
        const shape = button.dataset.shape ?? ""
        if (shape !== "rounded" && shape !== "pill") {
          failures.push(`${name}: unknown shape ${shape}`)
          continue
        }
        if (Math.abs(box.width - want) > 0.5 || Math.abs(box.height - want) > 0.5) {
          failures.push(`${name}: ${box.width}x${box.height}, not ${want} (${sizeKey})`)
        }
        const radius = Number.parseFloat(getComputedStyle(button).borderTopLeftRadius)
        const round = radius >= box.width / 2 - 0.5
        if ((shape === "pill") !== round) {
          failures.push(`${name}: ${shape} with radius ${radius}`)
        }
        const text = button.dataset.tooltip ?? ""
        const chord = button.dataset.tooltipShortcut ?? ""
        const named = chord ? `${text} (${chord})` : text
        const [action] = text.split(" ")
        const owner = button.closest(".project-tab, .project-park-row")
        const item = owner
          ?.querySelector(".project-tab-label, .project-park-row-title")
          ?.textContent?.trim()
        const namesItem = !!item && name.startsWith(`${action} `) && name.includes(item)
        if (!button.disabled && name !== named && !namesItem) {
          failures.push(`${name || "(unnamed)"}: tooltip ${text}, shortcut ${chord}`)
        }
      }
      const legacy = document.querySelectorAll(
        ".workspace-icon-button, .desktop-titlebar-button, .desktop-footer-button, .desktop-header-tool",
      ).length
      if (legacy > 0) failures.push(`${legacy} buttons still use a replaced class`)
      return { failures, count: buttons.length }
    }, SIZES)

    assert.ok(contract.count > 0, "at least one icon button checked")
    assert.deepEqual(contract.failures, [], "icon button contract holds")

    const hoverButtons = page.locator(
      ".desktop-icon-button:visible:not(:disabled):not([aria-disabled]):not([aria-hidden=true])",
    )
    const hoverCount = await hoverButtons.count()
    assert.ok(hoverCount > 0, "at least one enabled icon button for hover check")
    for (let index = 0; index < hoverCount; index += 1) {
      const button = hoverButtons.nth(index)
      const row = button.locator(
        'xpath=ancestor::*[@data-slot="sidebar-menu-item-row"][.//*[@data-show-on-hover]][1]',
      )
      if ((await row.count()) > 0) await row.hover()
      await button.hover()
      await button.evaluate((element) =>
        Promise.all(element.getAnimations().map((animation) => animation.finished)),
      )
      const result = await button.evaluate((element) => {
        const probe = document.createElement("div")
        probe.style.background = "var(--desktop-hover-strong)"
        element.parentElement?.append(probe)
        const want = getComputedStyle(probe).backgroundColor
        probe.remove()
        return {
          label: element.getAttribute("aria-label"),
          got: getComputedStyle(element).backgroundColor,
          want,
        }
      })
      assert.equal(
        result.got,
        result.want,
        `${result.label ?? index}: hover fills ${result.got}, not ${result.want}`,
      )
    }

    const focusButtons = page.locator(
      ".desktop-icon-button:visible:not(:disabled):not([aria-hidden=true])",
    )
    const focusCount = await focusButtons.count()
    assert.ok(focusCount > 0, "at least one enabled icon button for focus check")
    for (let index = 0; index < focusCount; index += 1) {
      await page.keyboard.press("Shift")
      await focusButtons.nth(index).focus()
      const outline = await page.evaluate(() => {
        const element = document.activeElement
        if (!element?.matches(".desktop-icon-button")) return null
        const style = getComputedStyle(element)
        return {
          label: element.getAttribute("aria-label"),
          style: style.outlineStyle,
          width: style.outlineWidth,
        }
      })
      assert.ok(outline !== null, `icon button ${index} receives focus`)
      assert.ok(
        outline.style !== "none" && Number.parseFloat(outline.width) > 0,
        `${outline.label ?? index}: focused icon button draws an outline`,
      )
    }

    assert.deepEqual(window.errors(), [])
  },
)
