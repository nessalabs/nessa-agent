import { css, keys, names, storage } from "../lib/selectors.mjs"
import { overviewFilterKeys } from "../lib/selectors/desktop.mjs"
import { join } from "node:path"
import { openStressConversation } from "../lib/stress-conversation.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"
import replyStep from "./reply.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "menus",
  default: 1,
  what: "times the pane's ⋯ menu and the overview's filter are opened: rows lead with their icons, a chosen filter's check sits before its number, and a number picks it",
  shuffled: 520,
}

/**
 * menu: the pane's ⋯ menu opens with every row leading with its
 * icon at the menu recipe's row height; in the overview's
 * filter the chosen scope and span each show their check
 * before their number, the numbers stand in one column, and
 * pressing a number picks that choice and closes the menu;
 * the message sent in the window after it is answered
 */
export default async function menuStep(run, step, failures) {
  await run.exclusive(async () => {
    const page = run.page
    const menu = page.locator(css.menu)
    const menuGone = () => menu.waitFor({ state: "detached", timeout: 5_000 })
    // The pane's ⋯ menu: every row leads with its icon, one row height.
    await page.locator(css.paneActions).first().click()
    const pane = await menuRows(page)
    if (run.evidence)
      await page.screenshot({ path: join(run.evidence, `menu-${run.engine}-pane.png`) })
    if (pane.length === 0) failures.push("the pane's ⋯ menu showed no rows")
    for (const row of pane) {
      if (!row.leads) failures.push(`the pane menu's ${row.name} row leads with no icon`)
      if (row.height !== MENU_ROW)
        failures.push(
          `the pane menu's ${row.name} row is ${row.height}px, not ${MENU_ROW}`,
        )
    }
    await page.keyboard.press(keys.escape)
    await menuGone()
    // The access menu ends where the composer ends, not past it toward the
    // window's edge (UI audit #26).
    const access = page
      .locator(css.focusedPane)
      .locator('.workspace-dock [data-slot="composer-access-mode"]')
    await access.click({ timeout: 10_000 })
    const accessMenu = page.locator('[data-slot="composer-access-mode-content"]')
    await accessMenu.waitFor({ timeout: 5_000 })
    const edges = await access.evaluate((control) => ({
      menu: document
        .querySelector('[data-slot="composer-access-mode-content"]')
        ?.getBoundingClientRect().right,
      composer: control.closest(".desktop-composer")?.getBoundingClientRect().right,
    }))
    if (
      typeof edges.menu !== "number" ||
      typeof edges.composer !== "number" ||
      Math.abs(edges.menu - edges.composer) > 1
    )
      failures.push(
        `the access menu ends at ${edges.menu}, not at the composer's edge ${edges.composer}`,
      )
    if (run.evidence)
      await page.screenshot({
        path: join(run.evidence, `menu-${run.engine}-access.png`),
      })
    await page.keyboard.press(keys.escape)
    await accessMenu.waitFor({ state: "detached", timeout: 5_000 })
    // The overview's filter: the chosen choice's check before its number,
    // the numbers in one column, and a number picks its choice.
    const had = await page.evaluate((key) => {
      try {
        return JSON.parse(localStorage.getItem(key) ?? "null")
      } catch {
        return null
      }
    }, storage.overviewFilter)
    await page.keyboard.press(keys.overview)
    await page.locator(css.overviewListed).waitFor({ timeout: 10_000 })
    const filter = page.locator(css.overviewFilter)
    // The filter shows only over a list: a view that keeps every session
    // out (an idle one under Ongoing) offers Show All instead.
    if (!(await filter.isVisible())) {
      await page.getByRole("button", { name: names.overviewShowAll }).click()
      await page.locator(css.overviewListed).waitFor({ timeout: 10_000 })
    }
    // The first group starts right under the header; a row waiting on a
    // command is its title and that command, with no line of why above it;
    // a reply from the peek is the composer in its compact size (UI audit
    // #22, #23).
    const overview = await page.evaluate(() => {
      const header = document
        .querySelector(".agents-overview-header")
        ?.getBoundingClientRect()
      const group = document
        .querySelector(".agents-overview-group")
        ?.getBoundingClientRect()
      return {
        gap: header && group ? Math.round(group.top - header.bottom) : null,
        doubled: [...document.querySelectorAll(".agents-request")].filter(
          (row) =>
            row.querySelector(".agents-request-command") &&
            row.querySelector(".agents-request-why"),
        ).length,
        pills: [...document.querySelectorAll(".agents-reply-pill")].map((pill) =>
          pill.matches('.desktop-composer[data-size="compact"]'),
        ),
      }
    })
    if (overview.gap !== null && overview.gap > 32)
      failures.push(
        `the overview's first group starts ${overview.gap}px under its header`,
      )
    if (overview.doubled)
      failures.push(`${overview.doubled} overview rows say why above their command`)
    if (overview.pills.some((compact) => !compact))
      failures.push("a reply from the overview is not the composer's compact size")
    const pick = async (key) => {
      await filter.click({ timeout: 10_000 })
      await page.keyboard.press(key)
      await menuGone().catch(() => failures.push(`pressing ${key} left the filter open`))
    }
    await filter.click({ timeout: 10_000 })
    const rows = await menuRows(page)
    if (run.evidence)
      await page.screenshot({
        path: join(run.evidence, `menu-${run.engine}-filter.png`),
      })
    const chosen = rows.filter((row) => row.checked)
    if (chosen.length !== 2)
      failures.push(`the filter checked ${chosen.length} choices, not a scope and a span`)
    for (const row of rows.filter((each) => each.radio)) {
      if (!row.leads) failures.push(`the filter's ${row.name} row leads with no icon`)
      if (row.shortcutRight !== rows.find((each) => each.radio)?.shortcutRight)
        failures.push(`the filter's ${row.name} number is out of the column`)
    }
    for (const row of chosen)
      if (!(row.checkRight !== null && row.checkRight <= row.shortcutLeft))
        failures.push(`the filter's ${row.name} check is not before its number`)
    await page.keyboard.press(keys.escape)
    await menuGone()
    // Any time, then Today: both keep this session (it changed just now)
    // and so the filter on the page. Each number names its span on the chip.
    for (const [key, label] of [
      [overviewFilterKeys.today, "Today"],
      [overviewFilterKeys.any, null],
    ]) {
      await pick(key)
      const named = await waitFor(async () => {
        const text = (await filter.textContent())?.trim() ?? ""
        return label ? text.endsWith(`· ${label}`) : !text.includes("·")
      }, 5_000)
      if (!named) failures.push(`pressing ${key} did not choose its span in the filter`)
    }
    // Put the filter back as the person had it, the scope last: it may
    // leave nothing listed, and the filter with it.
    const keyFor = (choice, fallback) =>
      typeof choice === "string" && Object.hasOwn(overviewFilterKeys, choice)
        ? overviewFilterKeys[choice]
        : overviewFilterKeys[fallback]
    await pick(keyFor(had?.range, "any"))
    await pick(keyFor(had?.scope, "ongoing"))
    await page.keyboard.press(keys.escape)
    await page.locator(css.overview).waitFor({ state: "detached", timeout: 10_000 })
    await openStressConversation(page, run.main.id, run.main.title)
    if (failures.length === 0) await replyStep(run, step, failures)
  })
}

/** A menu row's height in nessa_ui's menu recipe, at the default scale. */
const MENU_ROW = 30

/**
 * The open menu's rows as drawn: whether each leads with its icon, its
 * height, whether it is checked, and where its check and shortcut sit.
 */
function menuRows(page) {
  return page
    .locator(css.menu)
    .first()
    .evaluate((menu) =>
      [...menu.querySelectorAll('[role^="menuitem"]')].map((row) => {
        const shortcut = row.querySelector('[data-slot$="menu-shortcut"]')
        const check = row.querySelector('[data-slot$="menu-item-indicator"] svg')
        const box = (element) => element?.getBoundingClientRect()
        return {
          name: row.textContent?.trim() ?? "",
          leads: row.firstElementChild?.tagName.toLowerCase() === "svg",
          height: Math.round(box(row).height),
          radio: row.getAttribute("role") === "menuitemradio",
          checked: row.getAttribute("aria-checked") === "true",
          shortcut: shortcut?.textContent?.trim() ?? null,
          shortcutLeft: shortcut ? Math.round(box(shortcut).left) : null,
          shortcutRight: shortcut ? Math.round(box(shortcut).right) : null,
          checkRight: check ? Math.round(box(check).right) : null,
        }
      }),
    )
}
