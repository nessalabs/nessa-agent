import assert from "node:assert/strict"
import type { Page } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { closeSettings, openSettings } from "../../src/window-settings.ts"
import { createChatInWindow } from "../pages/workspace.ts"

const SIDEBAR = ".workspace-sidebar"
const SESSION_LIST_ROW = ".workspace-list [data-session-row]"
const KIT_ROW = '[data-slot="sidebar-menu-item-row"] > [data-size]'
const LIST_ROW = ".desktop-list-row"
const ROW_LABEL = '[data-slot="sidebar-menu-item-label"], .desktop-list-row-label'
const SETTINGS = ".settings"
const STUDIO = '[aria-label="nessa Studio Settings"]'
const IDENTITY_BUTTON = ".desktop-identity-button"
const IDENTITY_ROW = ".desktop-identity"
const IDENTITY_PRODUCT = ".desktop-identity-words > span"
const EMPTY_STATE = '[data-slot="empty-state"]'
const EMPTY_TITLE = '[data-slot="empty-state-title"]'
const KEY_CAP = "kbd"
const SWITCHER_RESULTS = "#workspace-switcher-results"
const OVERVIEW_COUNT = ".agents-overview-counts button"
const SEGMENTED_CONTROL = '[data-slot="segmented-control"]'

async function readWindowScale(page: Page) {
  return page.evaluate(() => {
    const surface = document.querySelector("[data-surface]")
    if (!surface) return null
    const probe = document.createElement("div")
    surface.append(probe)
    const read = (value: string) => {
      probe.style.background = value
      return getComputedStyle(probe).backgroundColor
    }
    probe.style.fontWeight = "var(--desktop-unread-weight)"
    const scale = {
      hover: read("var(--desktop-hover)"),
      press: read("var(--desktop-press)"),
      selected: read("var(--desktop-selected)"),
      unread: getComputedStyle(probe).fontWeight,
    }
    probe.remove()
    return scale
  })
}

async function measureIdentity(page: Page, selector: string) {
  return page.evaluate(
    ([buttonSel, rowSel, productSel]) => {
      const button = Array.from(document.querySelectorAll(buttonSel)).find(
        (candidate) => {
          const box = candidate.getBoundingClientRect()
          return (
            candidate.getClientRects().length > 0 &&
            box.right > 0 &&
            box.left < innerWidth
          )
        },
      )
      if (!button) return null
      const surface = document.querySelector("[data-surface]")
      if (!surface) return null
      const probe = document.createElement("div")
      surface.append(probe)
      probe.style.position = "absolute"
      probe.style.width = "var(--desktop-control-size)"
      probe.style.borderRadius = "var(--desktop-control-radius)"
      probe.style.color = "var(--desktop-muted)"
      const want = getComputedStyle(probe)
      const scale = {
        size: Number.parseFloat(want.width),
        radius: want.borderTopLeftRadius,
        muted: want.color,
      }
      probe.remove()
      const style = getComputedStyle(button)
      const box = button.getBoundingClientRect()
      const product = button.querySelector(productSel)
      const words = button
        .querySelector(".desktop-identity-words")
        ?.getBoundingClientRect()
      const row = button.closest(rowSel)?.getBoundingClientRect() ?? null
      return {
        text: (button.textContent ?? "").trim(),
        height: box.height,
        expectedSize: scale.size,
        radius: style.borderTopLeftRadius,
        expectedRadius: scale.radius,
        productMuted: product ? getComputedStyle(product).color === scale.muted : false,
        ariaLabel: button.getAttribute("aria-label") ?? "",
        words: words ? { x: words.left, y: words.top + words.height / 2 } : null,
        chevron: button.querySelector(".desktop-identity-back") !== null,
        row: row ? { y: row.y, height: row.height } : null,
      }
    },
    [selector, IDENTITY_ROW, IDENTITY_PRODUCT],
  )
}

export default story(
  {
    rule: "SHAREDCTL-001",
    scenario: "shared-controls-identity-empty-state-keycaps-rows-and-segmented",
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
      "shared controls chat one",
      "shared controls reply one",
      abort,
    )
    await createChatInWindow(
      page,
      client,
      agent,
      "shared controls chat two",
      "shared controls reply two",
      abort,
    )

    const scale = await readWindowScale(page)
    assert.ok(scale, "window scale tokens resolved")

    const inWindow = await measureIdentity(page, STUDIO)
    assert.ok(inWindow, "identity rendered at sidebar foot")
    assert.ok(
      Math.abs(inWindow.height - inWindow.expectedSize) <= 0.5,
      `identity height ${inWindow.height} != ${inWindow.expectedSize}`,
    )
    assert.equal(inWindow.radius, inWindow.expectedRadius)
    assert.match(inWindow.text, /^nessa \S/)
    assert.equal(inWindow.productMuted, true)
    assert.ok(inWindow.ariaLabel.length > 0)
    assert.equal(inWindow.chevron, false)

    await openSettings(page, abort, "Appearance")
    const inSettings = await measureIdentity(page, `${SETTINGS} ${IDENTITY_BUTTON}`)
    assert.ok(inSettings, "identity rendered at Settings foot")
    assert.equal(inSettings.text, "nessa Studio")
    assert.equal(inSettings.chevron, true)
    assert.ok(inWindow.words && inSettings.words)
    assert.ok(Math.abs(inSettings.words.x - inWindow.words.x) <= 0.5)
    assert.ok(Math.abs(inSettings.words.y - inWindow.words.y) <= 0.5)
    await closeSettings(page, abort)

    await page.getByRole("button", { name: "Show Panel" }).first().click()
    await waitFor(
      () => page.locator(`#workspace-panel ${EMPTY_STATE}`).count(),
      (count) => count > 0,
      abort,
      "right panel kit EmptyState to appear",
    )
    const emptyCheck = await page.evaluate(
      ([emptySel, titleSel]) => {
        const panel = document.querySelector("#workspace-panel")
        const empty = panel?.querySelector(emptySel)
        const title = empty?.querySelector(titleSel)
        return {
          slot: empty?.getAttribute("data-slot") ?? "",
          text: title?.textContent?.trim() ?? "",
        }
      },
      [EMPTY_STATE, EMPTY_TITLE],
    )
    assert.equal(emptyCheck.slot, "empty-state")
    assert.match(emptyCheck.text, /Nothing open/)
    await page.getByRole("button", { name: "Hide Panel" }).first().click()

    await page.keyboard.press("ControlOrMeta+KeyK")
    await waitFor(
      () => page.locator(`${SWITCHER_RESULTS} ${KEY_CAP}`).count(),
      (count) => count > 0,
      abort,
      "switcher key caps to render",
    )
    const keyCaps = await page.evaluate((selector) => {
      const caps = Array.from(document.querySelectorAll(selector)).filter((cap) => {
        const box = cap.getBoundingClientRect()
        return (
          box.width > 0 && box.height > 0 && getComputedStyle(cap).visibility !== "hidden"
        )
      })
      return caps.map((cap) => {
        const style = getComputedStyle(cap)
        const size = cap as HTMLElement
        return {
          slot: cap.getAttribute("data-slot") ?? "",
          height: size.offsetHeight,
          width: size.offsetWidth,
          fontSize: style.fontSize,
          fontWeight: style.fontWeight,
        }
      })
    }, `${SWITCHER_RESULTS} ${KEY_CAP}`)
    assert.ok(keyCaps.length > 0, "visible key caps measured in switcher")
    for (const cap of keyCaps) {
      assert.equal(cap.slot, "kbd")
      assert.ok(Math.abs(cap.height - 18) <= 0.5)
      assert.ok(cap.width >= 17.5)
      assert.equal(cap.fontSize, "11px")
      assert.equal(cap.fontWeight, "500")
    }
    await page.keyboard.press("Escape")

    const rows = await page.evaluate(
      ({ sidebarSel, kitRowSel, listRowSel, sessionListRowSel, rowLabelSel }) => {
        const found = Array.from(
          document.querySelectorAll(
            [
              `${sidebarSel} [data-row]`,
              `${sidebarSel} ${kitRowSel}`,
              sessionListRowSel,
            ].join(", "),
          ),
        ).filter(
          (row) =>
            row.getBoundingClientRect().height > 0 && !row.hasAttribute("data-section"),
        )
        return found.map((row) => ({
          component: row.matches(kitRowSel)
            ? "kit"
            : row.matches(listRowSel)
              ? "list-row"
              : "other",
          text: (
            row.querySelector(rowLabelSel)?.textContent ??
            row.textContent ??
            ""
          ).trim(),
          background: getComputedStyle(row).backgroundColor,
          current:
            (row.getAttribute("data-active") === "true" ||
              row.hasAttribute("data-selected")) &&
            (!row.closest(sidebarSel) || row.getAttribute("aria-current") === "page"),
        }))
      },
      {
        sidebarSel: SIDEBAR,
        kitRowSel: KIT_ROW,
        listRowSel: LIST_ROW,
        sessionListRowSel: SESSION_LIST_ROW,
        rowLabelSel: ROW_LABEL,
      },
    )
    assert.ok(rows.length > 0, "sidebar and list rows rendered")
    assert.ok(
      rows.some((row) => row.current),
      "at least one current row rendered for selection check",
    )
    for (const row of rows) {
      assert.notEqual(row.component, "other", `row "${row.text}" uses shared component`)
      if (row.current) {
        assert.equal(row.background, scale.selected, `current row "${row.text}" fill`)
      }
    }

    await page.keyboard.press("ControlOrMeta+Shift+KeyA")
    await page.getByRole("button", { name: "Show All", exact: true }).click()
    await waitFor(
      () => page.locator(OVERVIEW_COUNT).count(),
      (count) => count >= 1,
      abort,
      "overview segmented control counts to render",
    )
    const readSegmented = () =>
      page.evaluate(
        ([countSel, segmentedSel]) => {
          const options = Array.from(document.querySelectorAll(countSel))
          return {
            role: options[0]?.closest(segmentedSel)?.getAttribute("role") ?? "",
            options: options.map((option) => ({
              kit: option.getAttribute("data-slot") === "segmented-control-option",
              pressed: option.getAttribute("aria-pressed") === "true",
              fill: getComputedStyle(option).backgroundColor,
              box: Array.from(Object.values(option.getBoundingClientRect().toJSON())).map(
                (n) => Math.round(Number(n) * 10) / 10,
              ),
            })),
          }
        },
        [OVERVIEW_COUNT, SEGMENTED_CONTROL],
      )

    const beforeSeg = await readSegmented()
    assert.equal(beforeSeg.role, "group")
    assert.equal(
      beforeSeg.options.every((option) => option.kit),
      true,
    )
    assert.equal(
      beforeSeg.options.some((option) => option.pressed),
      false,
    )

    const firstOption = page.locator(OVERVIEW_COUNT).first()
    await firstOption.click()
    await page.mouse.move(1, 1)
    await waitFor(
      async () => {
        const current = await readSegmented()
        return (
          current.options[0]?.pressed === true &&
          current.options[0]?.fill === scale.selected
        )
      },
      (settled) => settled,
      abort,
      "segmented option to become pressed and settle on selected fill",
    )
    const pressedSeg = await readSegmented()
    assert.equal(pressedSeg.options[0]?.fill, scale.selected)
    assert.deepEqual(
      pressedSeg.options.map((option) => option.box),
      beforeSeg.options.map((option) => option.box),
      "toggling segmented option must not shift option boxes",
    )

    await firstOption.click()
    await waitFor(
      async () => (await readSegmented()).options.every((option) => !option.pressed),
      (released) => released,
      abort,
      "clicking pressed segmented option again to release it",
    )

    await page.keyboard.press("Escape")
    assert.deepEqual(windowHandle.errors(), [])
  },
)
