import assert from "node:assert/strict"
import type { Page } from "playwright"
import { advancedMode, gateway, mock, story, waitFor } from "../../src/index.ts"
import { closeSettings } from "../../src/window-settings.ts"
import { chatRow } from "../pages/rows.ts"
import { createChatInWindow, sendAndExpectReply } from "../pages/workspace.ts"

const FOCUSED_PANE = "[data-pane-key][data-pane-focused]"
const MENU = '[role="menu"]'
const PANE_ACTIONS = '[aria-label^="Pane Actions"]'
const OVERVIEW = ".agents-overview"
const OVERVIEW_LISTED = "[data-overview-listed]"
const OVERVIEW_FILTER = ".agents-filter"
const OVERVIEW_FILTER_KEY = "nessa.desktop.workspace.overview-filter"
const MENU_ROW = 30

const OVERVIEW_FILTER_KEYS: Readonly<Record<string, string>> = {
  ongoing: "1",
  all: "2",
  any: "3",
  today: "4",
  week: "5",
  month: "6",
}

type MenuRowSnapshot = {
  readonly name: string
  readonly leads: boolean
  readonly height: number
  readonly radio: boolean
  readonly checked: boolean
  readonly shortcut: string | null
  readonly shortcutLeft: number | null
  readonly shortcutRight: number | null
  readonly checkRight: number | null
}

async function readMenuRows(page: Page): Promise<MenuRowSnapshot[]> {
  return page
    .locator(MENU)
    .first()
    .evaluate((menu) =>
      Array.from(menu.querySelectorAll('[role^="menuitem"]')).map((row) => {
        const shortcut = row.querySelector('[data-slot$="menu-shortcut"]')
        const check = row.querySelector('[data-slot$="menu-item-indicator"] svg')
        const box = (element: Element | null) => element?.getBoundingClientRect()
        return {
          name: row.textContent?.trim() ?? "",
          leads: row.firstElementChild?.tagName.toLowerCase() === "svg",
          height: Math.round(box(row)?.height ?? 0),
          radio: row.getAttribute("role") === "menuitemradio",
          checked: row.getAttribute("aria-checked") === "true",
          shortcut: shortcut?.textContent?.trim() ?? null,
          shortcutLeft: shortcut ? Math.round(box(shortcut)?.left ?? 0) : null,
          shortcutRight: shortcut ? Math.round(box(shortcut)?.right ?? 0) : null,
          checkRight: check ? Math.round(box(check)?.right ?? 0) : null,
        }
      }),
    )
}

export default story(
  {
    rule: "MENU-001",
    scenario: "pane-access-and-overview-filter-menus",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const window = await people.owner.window("chromium")
    const page = window.page

    const chatId = await createChatInWindow(
      page,
      client,
      agent,
      "open chat for workspace menus check",
      "workspace menus ready",
      abort,
    )

    await advancedMode(page, abort)
    await closeSettings(page, abort)

    const menu = page.locator(MENU)
    const waitMenuGone = (what: string) =>
      waitFor(
        () => menu.count(),
        (count) => count === 0,
        abort,
        what,
      )

    await page.locator(PANE_ACTIONS).first().click()
    await menu.first().waitFor()
    const paneRows = await readMenuRows(page)
    assert.ok(paneRows.length > 0, "pane actions menu shows rows")
    for (const row of paneRows) {
      assert.ok(row.leads, `pane menu row ${row.name} leads with an icon`)
      assert.equal(
        row.height,
        MENU_ROW,
        `pane menu row ${row.name} height is ${MENU_ROW}px`,
      )
    }
    await page.keyboard.press("Escape")
    await waitMenuGone("Escape to close pane actions menu")

    const access = page.locator(
      `${FOCUSED_PANE} .workspace-dock [data-slot="composer-access-mode"]`,
    )
    await access.click()
    const accessMenu = page.locator('[data-slot="composer-access-mode-content"]')
    await accessMenu.waitFor()
    const edges = await access.evaluate((control) => ({
      menu: document
        .querySelector('[data-slot="composer-access-mode-content"]')
        ?.getBoundingClientRect().right,
      composer: control.closest(".desktop-composer")?.getBoundingClientRect().right,
    }))
    assert.ok(
      typeof edges.menu === "number" &&
        typeof edges.composer === "number" &&
        Math.abs(edges.menu - edges.composer) <= 1,
      `access menu right edge aligns with composer: ${JSON.stringify(edges)}`,
    )
    await page.keyboard.press("Escape")
    await waitFor(
      () => accessMenu.count(),
      (count) => count === 0,
      abort,
      "Escape to close composer access menu",
    )

    const initialFilter = await page.evaluate((key) => {
      try {
        return JSON.parse(localStorage.getItem(key) ?? "null") as {
          readonly scope?: unknown
          readonly range?: unknown
        } | null
      } catch {
        return null
      }
    }, OVERVIEW_FILTER_KEY)

    await page.keyboard.press("ControlOrMeta+Shift+KeyA")
    await page.locator(OVERVIEW_LISTED).waitFor()
    const filter = page.locator(OVERVIEW_FILTER)
    if (!(await filter.isVisible())) {
      await page.getByRole("button", { name: "Show All" }).click()
      await page.locator(OVERVIEW_LISTED).waitFor()
    }

    const overview = await page.evaluate(() => {
      const header = document
        .querySelector(".agents-overview-header")
        ?.getBoundingClientRect()
      const group = document
        .querySelector(".agents-overview-group")
        ?.getBoundingClientRect()
      return {
        gap: header && group ? Math.round(group.top - header.bottom) : null,
        doubled: Array.from(document.querySelectorAll(".agents-request")).filter(
          (row) =>
            row.querySelector(".agents-request-command") &&
            row.querySelector(".agents-request-why"),
        ).length,
        pills: Array.from(document.querySelectorAll(".agents-reply-pill")).map((pill) =>
          pill.matches('.desktop-composer[data-size="compact"]'),
        ),
      }
    })
    assert.ok(
      overview.gap === null || overview.gap <= 32,
      `overview first group starts within 32px of header: ${overview.gap}`,
    )
    assert.equal(overview.doubled, 0, "overview rows do not show why above command")
    assert.equal(
      overview.pills.some((compact) => !compact),
      false,
      "overview reply pills use compact composer size",
    )

    await filter.click()
    await menu.first().waitFor()
    const filterRows = await readMenuRows(page)
    const chosen = filterRows.filter((row) => row.checked)
    assert.equal(chosen.length, 2, "overview filter checks one scope and one span")
    const radioRows = filterRows.filter((row) => row.radio)
    const expectedShortcutRight = radioRows[0]?.shortcutRight
    for (const row of radioRows) {
      assert.ok(row.leads, `filter row ${row.name} leads with an icon`)
      assert.equal(
        row.shortcutRight,
        expectedShortcutRight,
        `filter row ${row.name} shortcut aligns in column`,
      )
    }
    for (const row of chosen) {
      assert.ok(
        row.checkRight !== null &&
          row.shortcutLeft !== null &&
          row.checkRight <= row.shortcutLeft,
        `filter row ${row.name} check sits before its shortcut`,
      )
    }
    await page.keyboard.press("Escape")
    await waitMenuGone("Escape to close overview filter menu")

    const pickByKey = async (key: string) => {
      await filter.click()
      await menu.first().waitFor()
      await page.keyboard.press(key)
      await waitMenuGone(`pressing ${key} to close overview filter menu`)
    }

    for (const [key, label] of [
      [OVERVIEW_FILTER_KEYS.today, "Today"],
      [OVERVIEW_FILTER_KEYS.any, null],
    ] as const) {
      await pickByKey(key)
      await waitFor(
        async () =>
          (await filter.count()) > 0
            ? ((await filter.textContent())?.trim() ?? "")
            : null,
        (text) =>
          text !== null && (label ? text.endsWith(`· ${label}`) : !text.includes("·")),
        abort,
        `filter key ${key} to select ${label ?? "Any time"}`,
      )
    }

    const keyFor = (choice: unknown, fallback: keyof typeof OVERVIEW_FILTER_KEYS) =>
      typeof choice === "string" && Object.hasOwn(OVERVIEW_FILTER_KEYS, choice)
        ? OVERVIEW_FILTER_KEYS[choice]
        : OVERVIEW_FILTER_KEYS[fallback]
    await pickByKey(keyFor(initialFilter?.range, "any"))
    await pickByKey(keyFor(initialFilter?.scope, "ongoing"))

    await page.keyboard.press("Escape")
    await waitFor(
      () => page.locator(OVERVIEW).count(),
      (count) => count === 0,
      abort,
      "Escape to close Agents overview",
    )

    await chatRow(page, chatId).first().click()
    await sendAndExpectReply(
      page,
      agent,
      "after menu checks",
      "menu checks answered",
      abort,
    )

    assert.deepEqual(window.errors(), [])
  },
)
