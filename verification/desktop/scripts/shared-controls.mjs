#!/usr/bin/env node
/**
 * The window's shared controls (#632): patterns the app used to draw several
 * ways, each now drawn by one component of the kit (`@nessa-ui/react`) and
 * given the window's inks in one rule. Every instance on the page is held to
 * that component's measured contract.
 */
import { openPage, need, waitUntilSettled, withEngines } from "./lib/browser.mjs"
import { hoverFailures, sampleHover } from "./lib/hover-state.mjs"
import { attempt, chosen } from "./lib/cli.mjs"
import { waitFor } from "./lib/gateway-stack.mjs"
import { main } from "./lib/run.mjs"
import { css, keys, names } from "./lib/selectors.mjs"

/**
 * Measures every key cap on the page against the kit's `Kbd` as the window
 * skins it (`chrome.css`): 18px tall, at least as wide, 11px medium type, the
 * window's small corner, a 7% fill and the muted ink. In the page.
 */
function measureKeyCaps(selector) {
  const probe = (property, value) => {
    const element = document.createElement("div")
    element.style.setProperty(property, value)
    document.querySelector("[data-surface]").append(element)
    const style = getComputedStyle(element)
    const read = {
      background: style.backgroundColor,
      color: style.color,
      "border-radius": style.borderTopLeftRadius,
    }[property]
    element.remove()
    return read
  }
  const want = {
    fill: probe("background", "color-mix(in oklab, var(--foreground) 7%, transparent)"),
    ink: probe("color", "var(--desktop-muted)"),
    radius: probe("border-radius", "var(--desktop-radius-xs)"),
  }
  const failures = []
  const caps = [...document.querySelectorAll(selector)].filter((cap) => {
    const box = cap.getBoundingClientRect()
    return (
      box.width > 0 && box.height > 0 && getComputedStyle(cap).visibility !== "hidden"
    )
  })
  const seen = []
  for (const cap of caps) {
    const box = cap.getBoundingClientRect()
    const style = getComputedStyle(cap)
    const name = cap.textContent.trim()
    seen.push({ key: name, width: +box.width.toFixed(2), height: box.height })
    if (cap.dataset.slot !== "kbd") {
      failures.push(`${name}: a <kbd> that is not the kit's Kbd`)
      continue
    }
    if (Math.abs(box.height - 18) > 0.5)
      failures.push(`${name}: ${box.height}px tall, not 18`)
    if (box.width < 17.5) failures.push(`${name}: ${box.width}px wide, under 18`)
    if (style.fontSize !== "11px" || style.fontWeight !== "500")
      failures.push(`${name}: type ${style.fontSize} ${style.fontWeight}, not 11px 500`)
    if (style.backgroundColor !== want.fill)
      failures.push(`${name}: fill ${style.backgroundColor}, not ${want.fill}`)
    if (style.color !== want.ink)
      failures.push(`${name}: ink ${style.color}, not ${want.ink}`)
    if (style.borderTopLeftRadius !== want.radius)
      failures.push(`${name}: corner ${style.borderTopLeftRadius}, not ${want.radius}`)
  }
  return { failures, caps: seen }
}

/**
 * What the window's scale resolves to on this page, read through a probe in
 * a surface: the fills a row answers with and the unread weight. In the page.
 */
function windowScale() {
  const probe = document.createElement("div")
  document.querySelector("[data-surface]").append(probe)
  const read = (value) => {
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
}

/**
 * Every row of the window's lists, by kind, as the two row components draw
 * them: the kit's `SidebarMenuItem` (its control carries `data-size`) or the
 * window's `ListRow` (`.desktop-list-row`). In the page.
 */
function rowsOnPage(sel) {
  const kit = (element) => element.matches(sel.kitRow)
  const listRow = (element) => element.matches(sel.listRow)
  const label = (element) => element.querySelector(sel.rowLabel)
  const rows = [
    ...document.querySelectorAll(
      [
        `${sel.sidebar} [data-row]`,
        `${sel.sidebar} ${sel.kitRow}`,
        sel.sessionListRow,
        `${sel.overviewItem}:not(${sel.overviewRequest})`,
        `${sel.switcherResults} [role='option']`,
      ].join(", "),
    ),
  ].filter((row) => row.getBoundingClientRect().height > 0 && !row.dataset.section)
  return rows.map((row) => {
    // What a kit row lays beside its control (a count, a glyph) is said once, in
    // the control's name: the thing beside it stays silent.
    const beside = kit(row)
      ? row
          .closest(sel.kitRowFrame)
          ?.querySelector(`${sel.countBadge}, .workspace-status`)
      : null
    const name = row.getAttribute("aria-label") ?? ""
    const words = label(row)?.textContent.trim() ?? ""
    const shown = beside?.textContent.trim() || beside?.dataset.status
    const besideFailure = !beside
      ? null
      : beside.getAttribute("aria-hidden") !== "true"
        ? `"${shown}" beside it is said again`
        : beside.matches(sel.countBadge)
          ? name.includes(beside.textContent.trim())
            ? null
            : `its name does not say "${shown}"`
          : name.startsWith(words) && name !== words
            ? null
            : `its name does not say its ${shown} glyph`
    return {
      text: (words || row.textContent.trim()).slice(0, 40),
      component: kit(row) ? "kit" : listRow(row) ? "list-row" : "other",
      background: getComputedStyle(row).backgroundColor,
      weight: label(row) ? getComputedStyle(label(row)).fontWeight : null,
      unread: row.hasAttribute("data-unread"),
      // A sidebar row is current by its page; with the overview open the
      // channel and the session keep their marks but are painted quiet (#642).
      current:
        (row.getAttribute("data-active") === "true" ||
          row.hasAttribute("data-selected")) &&
        (!row.closest(sel.sidebar) || row.getAttribute("aria-current") === "page"),
      beside: besideFailure,
      besides: beside ? (beside.matches(sel.countBadge) ? "count" : "glyph") : null,
    }
  })
}

/** Rows that are neither of the two components, and current or unread rows off the scale. */
function rowFailures(rows, scale, where) {
  const failures = []
  for (const row of rows) {
    if (row.component === "other")
      failures.push(`${where}: "${row.text}" is neither the kit's row nor ListRow`)
    if (row.unread && row.weight !== scale.unread)
      failures.push(
        `${where}: unread "${row.text}" weighs ${row.weight}, not ${scale.unread}`,
      )
    if (row.beside) failures.push(`${where}: "${row.text}": ${row.beside}`)
    if (row.current && row.background !== scale.selected)
      failures.push(
        `${where}: chosen "${row.text}" is filled ${row.background}, not ${scale.selected}`,
      )
  }
  return failures
}

/** The sidebar publishes its quiet metadata after the complete overview paint. */
async function overviewReady(page) {
  await page.waitForFunction(
    (sel) => {
      const entry = document.querySelector(sel.overviewEntry)
      const current = [
        ...document.querySelectorAll(`${sel.sidebar} [aria-current="page"]`),
      ]
      return Boolean(
        document.querySelector(sel.overviewListed) &&
        entry &&
        current.length === 1 &&
        current[0] === entry,
      )
    },
    css,
    { timeout: 2_000, polling: "raf" },
  )
  await waitUntilSettled(page)
}

/** Points at the first row a selector finds that is neither chosen nor open, and reads its fill. */
async function hovered(page, selector) {
  const row = page
    .locator(selector)
    .filter({ hasNot: page.locator("[data-never]") })
    .and(page.locator(':not([data-active="true"]):not([data-selected]):not([data-open])'))
    .first()
  if (!(await row.count())) return null
  return sampleHover(page, row)
}

/**
 * The window's name at a sidebar's foot (`ui/identity.tsx`): its pill, its
 * words and its row, against the corner controls' scale. In the page.
 */
function measureIdentity([selector, sel]) {
  // On screen: a folded sidebar waits off it, for its edge reveal.
  const button = [...document.querySelectorAll(selector)].find((candidate) => {
    const box = candidate.getBoundingClientRect()
    return (
      candidate.getClientRects().length > 0 &&
      candidate.checkVisibility() &&
      box.right > 0 &&
      box.left < innerWidth
    )
  })
  if (!button) return null
  const probe = document.createElement("div")
  document.querySelector("[data-surface]").append(probe)
  probe.style.position = "absolute"
  probe.style.width = "var(--desktop-control-size)"
  probe.style.borderRadius = "var(--desktop-control-radius)"
  probe.style.color = "var(--desktop-muted)"
  const want = getComputedStyle(probe)
  const scale = {
    size: want.width,
    radius: want.borderTopLeftRadius,
    muted: want.color,
  }
  probe.remove()
  const style = getComputedStyle(button)
  const box = button.getBoundingClientRect()
  const product = button.querySelector(sel.identityProduct)
  const failures = []
  if (Math.abs(box.height - Number.parseFloat(scale.size)) > 0.5)
    failures.push(`its pill is ${box.height}px tall, not ${scale.size}`)
  if (style.borderTopLeftRadius !== scale.radius)
    failures.push(`its corner is ${style.borderTopLeftRadius}, not ${scale.radius}`)
  if (!/^nessa \S/.test(button.textContent.trim()))
    failures.push(`it reads "${button.textContent.trim()}", not "nessa" and a word`)
  if (!product || getComputedStyle(product).color !== scale.muted)
    failures.push(`its product word is not --desktop-muted at rest`)
  if (!button.getAttribute("aria-label")) failures.push("it has no accessible name")
  const row = button.closest(sel.identityRow)?.getBoundingClientRect() ?? null
  // The words, and what stands in the mark's slot: Studio's square, the way
  // back's chevron, or the sidebar's view toggle in the slot.
  const words = button.querySelector(".desktop-identity-words").getBoundingClientRect()
  const square = button
    .closest(sel.identityRow)
    ?.querySelector(".desktop-mark, .sidebar-view-toggle")
  const shown = (e) =>
    e &&
    getComputedStyle(e).visibility !== "hidden" &&
    e.getBoundingClientRect().width > 0
  const markBox = shown(square)
    ? square.getBoundingClientRect()
    : (button.querySelector(".desktop-identity-back")?.getBoundingClientRect() ?? null)
  const centre = (r) => r.top + r.height / 2
  if (markBox && Math.abs(centre(markBox) - centre(words)) > 1)
    failures.push(`its mark's centre is ${centre(markBox)}, its words' ${centre(words)}`)
  return {
    failures,
    text: button.textContent.trim(),
    box: { x: box.x, y: box.y, height: box.height },
    words: { x: words.left, y: centre(words) },
    square: Boolean(shown(square)),
    chevron: button.querySelector(".desktop-identity-back") !== null,
    row: row && { x: row.x, y: row.y, height: row.height },
  }
}

/** The identity's fill under the pointer, against `--desktop-hover`. */
async function identityHover(page, scale, selector) {
  const button = page.locator(`${selector}:visible`).first()
  await button.hover()
  await waitUntilSettled(page)
  const fill = await button.evaluate(
    (element) => getComputedStyle(element).backgroundColor,
  )
  await page.mouse.move(400, 400)
  return fill === scale.hover
    ? []
    : [`under the pointer it is ${fill}, not ${scale.hover}`]
}

/**
 * Every empty state on the page against the window's skin of the kit's
 * `EmptyState` (`styles.css` › Empty states): a quiet one's line faint
 * footnote type, a titled one's title at reading size. In the page.
 */
function measureEmptyStates(sel) {
  const probe = document.createElement("div")
  document.querySelector("[data-surface]").append(probe)
  const read = (property, value) => {
    probe.style.setProperty(property, value)
    return getComputedStyle(probe).getPropertyValue(property)
  }
  const want = {
    faint: read("color", "var(--desktop-faint)"),
    footnote: read("font-size", "var(--desktop-text-footnote)"),
    foreground: read("color", "var(--foreground)"),
    read: read("font-size", "var(--desktop-text-read)"),
  }
  probe.remove()
  const failures = []
  const seen = []
  const shown = (element) => element.getClientRects().length > 0
  for (const empty of document.querySelectorAll(sel.emptyState)) {
    if (!shown(empty)) continue
    const title = empty.querySelector(sel.emptyTitle)
    const style = getComputedStyle(title)
    const words = title.textContent.trim()
    const quiet = empty.dataset.variant === "compact"
    seen.push({ words, variant: empty.dataset.variant, color: style.color })
    const [color, size, weight] = quiet
      ? [want.faint, want.footnote, "400"]
      : [want.foreground, want.read, "600"]
    if (style.color !== color)
      failures.push(`"${words}": ink ${style.color}, not ${color}`)
    if (style.fontSize !== size)
      failures.push(`"${words}": ${style.fontSize}, not ${size}`)
    if (style.fontWeight !== weight)
      failures.push(`"${words}": weight ${style.fontWeight}, not ${weight}`)
  }
  // The classes the window drew its own empty states with, before the kit's.
  for (const old of document.querySelectorAll(
    ".workspace-list-empty, .workspace-empty, .desktop-empty-note, .agents-overview-resting, .agents-clear",
  ))
    if (shown(old) && old.dataset.slot !== "empty-state")
      failures.push(`"${old.textContent.trim()}" is not the kit's EmptyState`)
  return { failures, seen }
}

/**
 * The empty list: one quiet line and no button, since the composer beside it
 * already starts a session (UI audit #14). The sample's writing channel has
 * one session; archiving it is the list with nothing in it and no query.
 */
async function emptyListPill(page) {
  await page.locator(css.sidebar).getByText("writing", { exact: true }).click()
  await page.waitForFunction(
    (selector) => document.querySelectorAll(selector).length === 1,
    css.sessionListRow,
  )
  await page.locator(css.sessionListRow).click({ button: "right" })
  await page.getByRole("menuitem", { name: "Archive" }).click()
  await need(page, ".workspace-list-empty", "the empty list's note")
  const failures = []
  const said = (await page.locator(".workspace-list-empty").innerText()).trim()
  if (said !== "No sessions yet") failures.push(`the empty list says "${said}"`)
  if ((await page.locator(".workspace-list-empty button").count()) > 0)
    failures.push("the empty list still offers a button beside the composer")
  return failures
}

/**
 * The window's counts and lit points: a count is the kit's `Badge` skinned as
 * a row's caption (`source-list.css`), a point is `StatusGlyph`'s — 6px, in
 * the needs or the running light, wherever it stands. In the page.
 */
function measureBadges(sel) {
  const probe = document.createElement("div")
  document.querySelector("[data-surface]").append(probe)
  const read = (value) => {
    probe.style.background = value
    return getComputedStyle(probe).backgroundColor
  }
  const light = {
    "needs-you": read("var(--desktop-needs)"),
    unread: read("var(--desktop-run)"),
  }
  probe.remove()
  const failures = []
  const shown = (element) => element.getClientRects().length > 0
  const counts = [...document.querySelectorAll(sel.countBadge)].filter(shown)
  for (const count of counts) {
    const box = count.getBoundingClientRect()
    const style = getComputedStyle(count)
    const words = count.textContent.trim()
    if (Math.abs(box.height - 16) > 0.5)
      failures.push(`count ${words}: ${box.height}px tall, not 16`)
    if (box.width < 17.5) failures.push(`count ${words}: ${box.width}px wide, under 18`)
    if (style.borderTopWidth !== "0px")
      failures.push(`count ${words}: a ${style.borderTopWidth} border`)
    if (count.dataset.tone === "needs" && style.color !== light["needs-you"])
      failures.push(`count ${words}: ink ${style.color}, not the needs light`)
  }
  const points = [...document.querySelectorAll(sel.litPoint)].filter(shown)
  for (const point of points) {
    const dot = getComputedStyle(point, "::before")
    const where = point.closest("h2, [data-session-row], [data-row], [role='option']")
    const name = `${point.dataset.status} point in "${(where?.textContent ?? "").trim().slice(0, 30)}"`
    if (dot.width !== "6px" || dot.height !== "6px")
      failures.push(`${name}: ${dot.width} by ${dot.height}, not 6px`)
    if (dot.backgroundColor !== light[point.dataset.status])
      failures.push(`${name}: ${dot.backgroundColor}, not its light`)
  }
  // The classes the window drew its own point and count with, before.
  for (const old of document.querySelectorAll(".workspace-unread"))
    failures.push(`"${old.outerHTML.slice(0, 60)}" is not StatusGlyph`)
  const header = document.querySelector(sel.needsYouHeading)
  if (header && getComputedStyle(header, "::before").content !== "none")
    failures.push("the overview's Needs you heading draws its own point")
  return {
    failures,
    headerPoint: Boolean(header?.querySelector(sel.litPoint)),
    counts: counts.length,
    points: points.map((point) => point.dataset.status),
  }
}

/** The cards set into a surface, which share one edge (`--desktop-card-rim`). */
const cards = [css.codeBlock, css.approvalCommand, css.widgetCard, css.allClear]

/** Every card on the page against `--desktop-card-rim`, by kind. In the page. */
function measureCardRims(selectors) {
  const probe = document.createElement("div")
  document.querySelector("[data-surface]").append(probe)
  probe.style.boxShadow = "var(--desktop-card-rim)"
  const want = getComputedStyle(probe).boxShadow
  probe.remove()
  const failures = []
  const seen = {}
  for (const selector of selectors)
    for (const card of document.querySelectorAll(selector)) {
      if (card.getClientRects().length === 0) continue
      seen[selector] = (seen[selector] ?? 0) + 1
      const rim = getComputedStyle(card).boxShadow
      if (rim !== want) failures.push(`${selector}: its edge is ${rim}, not ${want}`)
    }
  return { failures, seen, want }
}

const rowKinds = {
  columns: {
    "sidebar row": `${css.sidebar} ${css.kitRow}`,
    // Pinned sessions lead the list in three columns, never the sidebar.
    "pinned session": `[data-list-group="pinned"] [data-session-row]`,
    "session list row": css.sessionListRow,
  },
  sidebar: {
    "channel row": `${css.sidebar} [data-row='channel']`,
    "branch session": `${css.sidebar} [data-row='session']`,
  },
}

const checks = {
  identity: async (page) => {
    const scale = await page.evaluate(windowScale)
    const failures = []
    const inWindow = await page.evaluate(measureIdentity, [css.studio, css])
    if (!inWindow) return { failures: ["no identity at the sidebar's foot"] }
    failures.push(...inWindow.failures.map((f) => `"${inWindow.text}": ${f}`))
    failures.push(
      ...(await identityHover(page, scale, css.studio)).map(
        (f) => `"${inWindow.text}": ${f}`,
      ),
    )
    await page.keyboard.press(keys.settings)
    await need(page, css.settings, "Settings")
    await page.waitForTimeout(500)
    // Measured inside Settings: the window under it keeps its own, inert but drawn.
    const inSettings = await page.evaluate(measureIdentity, [
      `${css.settings} ${css.identityButton}`,
      css,
    ])
    if (!inSettings) failures.push("no identity at Settings' foot")
    else {
      failures.push(...inSettings.failures.map((f) => `"${inSettings.text}": ${f}`))
      if (inSettings.text !== "nessa Studio")
        failures.push(`Settings' foot reads "${inSettings.text}", not "nessa Studio"`)
      failures.push(
        ...(
          await identityHover(page, scale, `${css.settings} ${css.identityButton}`)
        ).map((f) => `"${inSettings.text}": ${f}`),
      )
      // Where "nessa Studio" opened Settings, the way back stands in the same
      // row: "nessa" starts where it did and sits on the same line, so the
      // switch moves nothing; its mark is the destination's — Studio's square
      // there, the chevron back here, never the square.
      for (const side of ["x", "y"])
        if (Math.abs(inSettings.words[side] - inWindow.words[side]) > 0.5)
          failures.push(
            `Settings' "nessa" is at ${side} ${inSettings.words[side]}, the window's at ${inWindow.words[side]}`,
          )
      if (!inSettings.chevron || inSettings.square)
        failures.push("the way back is not its chevron alone in the mark's slot")
      if (inWindow.chevron) failures.push('"nessa Studio" leads with a chevron')
      if (!inSettings.row || !inWindow.row) failures.push("an identity outside its row")
      else
        for (const side of ["y", "height"])
          if (Math.abs(inSettings.row[side] - inWindow.row[side]) > 0.5)
            failures.push(
              `Settings' row is at ${side} ${inSettings.row[side]}, the window's at ${inWindow.row[side]}`,
            )
    }
    return { failures, measured: { inWindow, inSettings } }
  },
  badges: async (page, { layout }) => {
    const failures = []
    const onLoad = await page.evaluate(measureBadges, css)
    failures.push(...onLoad.failures)
    if (onLoad.counts === 0) failures.push("no count in the sidebar")
    // The session list, a column only in this layout, holds the sample's unread session.
    if (layout === "columns" && !onLoad.points.includes("unread"))
      failures.push("no unread point in the session list")
    await page.keyboard.press(keys.overview)
    await need(page, css.needsYouHeading, "the overview's Needs you heading")
    const inOverview = await page.evaluate(measureBadges, css)
    failures.push(...inOverview.failures.map((f) => `in the overview: ${f}`))
    if (!inOverview.headerPoint)
      failures.push("the overview's Needs you heading has no point")
    return { failures, measured: { onLoad, inOverview } }
  },
  segmented: async (page) => {
    const failures = []
    const scale = await page.evaluate(windowScale)
    await page.keyboard.press(keys.overview)
    await need(page, css.overviewCount, "the overview's counts")
    await overviewReady(page)
    const read = () =>
      page.evaluate((sel) => {
        const options = [...document.querySelectorAll(sel.overviewCount)]
        return {
          group: options[0]?.closest(sel.segmentedControl)?.getAttribute("role"),
          options: options.map((option) => ({
            kit: option.dataset.slot === "segmented-control-option",
            pressed: option.getAttribute("aria-pressed") === "true",
            fill: getComputedStyle(option).backgroundColor,
            box: [...Object.values(option.getBoundingClientRect().toJSON())].map(
              (n) => Math.round(n * 10) / 10,
            ),
          })),
        }
      }, css)
    const before = await read()
    if (before.group !== "group")
      failures.push("the counts are not the kit's segmented control")
    if (before.options.some((option) => !option.kit))
      failures.push("a count is not the kit's segmented option")
    if (before.options.some((option) => option.pressed))
      failures.push("a count is pressed while every group shows")
    const second = page.locator(css.overviewCount).nth(1)
    const hoverEvidence = await sampleHover(page, second)
    const hover = hoverEvidence.settled.fill
    failures.push(...hoverFailures(hoverEvidence.settled, [scale.hover]))
    await second.click()
    await page.mouse.move(1, 1)
    await page.waitForTimeout(400)
    const pressed = await read()
    const chosen = pressed.options[1]
    if (!chosen?.pressed) failures.push("the chosen count is not pressed")
    else if (chosen.fill !== scale.selected)
      failures.push(`the pressed count is ${chosen.fill}, not ${scale.selected}`)
    // Every count has the same box pressed or not, so choosing one moves nothing.
    if (
      JSON.stringify(pressed.options.map((o) => o.box)) !==
      JSON.stringify(before.options.map((o) => o.box))
    )
      failures.push("choosing a count moved the counts")
    await page.locator(css.overviewCount).nth(1).click()
    await page.waitForTimeout(400)
    const released = await read()
    if (released.options.some((option) => option.pressed))
      failures.push("choosing the pressed count again did not let it go")
    return {
      failures,
      measured: {
        counts: before.options.length,
        hover,
        hoverEvidence,
        pressed: chosen?.fill,
      },
    }
  },
  rims: async (page) => {
    const failures = []
    const seen = {}
    const measure = async (where) => {
      const result = await page.evaluate(measureCardRims, cards)
      failures.push(...result.failures.map((f) => `${where}: ${f}`))
      for (const [kind, count] of Object.entries(result.seen))
        seen[kind] = (seen[kind] ?? 0) + count
    }
    await measure("on load")
    // The sample's widget cards, in a conversation.
    await page.keyboard.press(keys.switcher)
    await page.waitForSelector(css.switcherField, { state: "visible" })
    await page.keyboard.type(names.widgetSession)
    await page.keyboard.press(keys.enter)
    await need(page, css.widgetCard, "a widget's card")
    await measure("in the widget sample")
    // An agent's command, in the overview's peek.
    await page.keyboard.press(keys.overview)
    await need(page, css.overviewRequest, "a request in the overview")
    await page.locator(css.overviewRequest).first().click()
    await need(page, css.peekCommand, "the command in the peek")
    await measure("in the overview")
    // "Nothing needs you" shows only with nothing listed, which the sample never is.
    for (const kind of [css.codeBlock, css.approvalCommand, css.widgetCard])
      if (!seen[kind]) failures.push(`no ${kind} was shown to measure`)
    return { failures, measured: seen }
  },
  empty: async (page, { layout }) => {
    const failures = []
    let inList = { seen: [] }
    // The session list is a column of its own only in the three-column layout.
    if (layout === "columns") {
      await page
        .locator(css.listSearch)
        .locator("input")
        .fill("no session is called this")
      await need(page, `${css.listScroll} > *`, "the list's empty state")
      inList = await page.evaluate(measureEmptyStates, css)
      failures.push(...inList.failures)
      if (inList.seen.length === 0) failures.push("no kit EmptyState in the session list")
      failures.push(...(await emptyListPill(page)))
    }
    // The right panel's "Nothing open", in either layout.
    await page.getByRole("button", { name: "Show Panel" }).click()
    await need(page, "#workspace-panel [data-slot='empty-state']", "the panel's note")
    const inPanel = await page.evaluate(measureEmptyStates, css)
    failures.push(...inPanel.failures.map((f) => `panel ${f}`))
    if (!inPanel.seen.some((each) => /Nothing open/.test(JSON.stringify(each))))
      failures.push('the right panel\'s "Nothing open" is not shown')
    await page.getByRole("button", { name: "Hide Panel" }).click()
    return { failures, measured: { inList: inList.seen, inPanel: inPanel.seen } }
  },
  keys: async (page) => {
    await need(page, `${css.keyCap}:visible`, "a key cap")
    const onLoad = await page.evaluate(measureKeyCaps, css.keyCap)
    await page.keyboard.press(keys.switcher)
    await need(page, `${css.switcherResults} ${css.keyCap}`, "the switcher's keys")
    await switcherSettled(page)
    const inSwitcher = await page.evaluate(
      measureKeyCaps,
      `${css.switcherResults} ${css.keyCap}`,
    )
    const failures = [...onLoad.failures, ...inSwitcher.failures]
    if (onLoad.caps.length === 0) failures.push("no key cap on load")
    return { failures, measured: { onLoad: onLoad.caps, inSwitcher: inSwitcher.caps } }
  },
  rows: async (page, { layout }) => {
    const scale = await page.evaluate(windowScale)
    const failures = []
    const measured = { scale, hover: {}, hoverEvidence: {} }
    const onLoad = await page.evaluate(rowsOnPage, css)
    failures.push(...rowFailures(onLoad, scale, "on load"))
    // The sample's unread session shows in the session list and in the tree.
    if (!onLoad.some((row) => row.unread)) failures.push("no unread row on load to weigh")
    // A count and a glyph beside a kit row, each said once (the sample has both).
    for (const kind of ["count", "glyph"])
      if (!onLoad.some((row) => row.besides === kind))
        failures.push(`no kit row with a ${kind} beside it on load`)
    // Pointed at, a count or a running glyph at a row's end leaves the row its fill.
    for (const kind of ["count", "glyph"]) {
      // A row with actions first, where they swap with the count or glyph.
      const mark = kind === "count" ? css.countBadge : ".workspace-status"
      const trailing = `+ [data-slot="sidebar-menu-item-trailing"] ${mark}`
      const withActions = page.locator(`${css.sidebar} [data-row-actions] ${trailing}`)
      const beside = (
        (await withActions.count())
          ? withActions
          : page.locator(`${css.sidebar} [data-trailing="${kind}"] ${trailing}`)
      ).first()
      if (!(await beside.count())) {
        // The tree lays its folded summary in the kit's own badge slot, with no `data-trailing`.
        measured.hover[`kit row under its ${kind}`] = "none on this layout"
        if (kind === "count" || layout === "columns")
          failures.push(`no kit row with a ${kind} at its end to point at`)
        continue
      }
      const sample = await sampleHover(page, beside, {
        frame: css.kitRowFrame,
        row: css.kitRow,
        force: true,
        pointerOwner: "frame",
        actions: layout === "columns" ? ".workspace-row-actions" : undefined,
      })
      measured.hover[`kit row under its ${kind}`] = sample.settled.fill
      measured.hoverEvidence[`kit row under its ${kind}`] = sample
      failures.push(
        ...hoverFailures(sample.settled, [scale.hover, scale.selected]).map(
          (failure) => `kit row under its ${kind}: ${failure}`,
        ),
      )
      // Under the pointer a row's actions take the count's or glyph's cell, so
      // a click there is theirs; a row without actions passes it through.
      if (layout === "columns") {
        const hit = sample.settled.hit
        measured.hover[`kit row's ${kind} cell clicks`] = hit
        if (hit === "elsewhere")
          failures.push(
            `a click on a row's ${kind} reaches neither the row nor its actions`,
          )
      }
      await page.mouse.move(1, 1)
    }
    if (layout === "columns") {
      // A channel's settings show only under the pointer (or keyboard focus),
      // in the place of its count or running glyph.
      const settings = page.locator(`${css.sidebar} ${css.channelSettingsOpen}`)
      const shown = () =>
        settings.evaluateAll((buttons) =>
          buttons.map((button) => {
            let opacity = 1
            for (let at = button; at; at = at.parentElement)
              opacity *= Number(getComputedStyle(at).opacity)
            return opacity
          }),
        )
      // Hit-testing at each button's centre: the row's own, or the button's.
      const reached = () =>
        settings.evaluateAll((buttons) =>
          buttons.map((button) => {
            const box = button.getBoundingClientRect()
            const hit = document.elementFromPoint(
              box.x + box.width / 2,
              box.y + box.height / 2,
            )
            return hit === button || button.contains(hit)
          }),
        )
      // Settled, not after a fixed wait: the kit fades them over its transition.
      const settle = async (wanted) => {
        let now = await shown()
        await waitFor(async () => wanted((now = await shown())), 5_000)
        return now
      }
      await page.mouse.move(1, 1)
      const atRest = await settle((all) => all.every((opacity) => opacity === 0))
      measured.settingsAtRest = atRest
      if (atRest.some((opacity) => opacity > 0))
        failures.push(`a channel's settings show at rest: ${JSON.stringify(atRest)}`)
      if ((await reached()).some(Boolean))
        failures.push("a channel's hidden settings still take clicks")
      await settings
        .first()
        .locator(`xpath=ancestor::*[@data-slot="sidebar-menu-item-row"][1]`)
        .locator(":scope > [data-size]")
        .hover()
      const pointed = (await settle((all) => all[0] === 1))[0]
      measured.settingsPointedAt = pointed
      if (pointed !== 1)
        failures.push(`a channel pointed at shows its settings at ${pointed}`)
      if (!(await reached())[0])
        failures.push("a channel pointed at cannot receive its settings click")
      const actions = await settings.evaluateAll(
        (buttons, sel) =>
          buttons.map((button) => {
            const frame = button.closest(sel.kitRowFrame)
            const label = frame.querySelector(sel.rowLabel)
            const band = button.closest('[data-slot="sidebar-menu-item-trailing"]')
            return {
              labelClear:
                label.getBoundingClientRect().right <= band.getBoundingClientRect().left,
            }
          }),
        css,
      )
      await page.mouse.move(1, 1)
      if (!actions.length) failures.push("no channel settings action beside the row")
      if (actions.some((action) => !action.labelClear))
        failures.push("a channel settings action overlaps its label")
      measured.actions = actions
    }
    for (const [kind, selector] of Object.entries(rowKinds[layout] ?? {})) {
      const sample = await hovered(page, selector)
      measured.hover[kind] = sample?.settled.fill ?? null
      measured.hoverEvidence[kind] = sample
      if (sample === null) failures.push(`no ${kind} to point at`)
      else
        failures.push(
          ...hoverFailures(sample.settled, [scale.hover]).map(
            (failure) => `${kind}: ${failure}`,
          ),
        )
    }
    await page.keyboard.press(keys.overview)
    await need(page, css.overviewRow, "an overview row")
    await overviewReady(page)
    const inOverview = await page.evaluate(rowsOnPage, css)
    failures.push(...rowFailures(inOverview, scale, "in the overview"))
    const finished = inOverview.filter((row) => row.unread)
    if (finished.length === 0) failures.push("no finished row in the overview to weigh")
    const overviewFill = await hovered(page, `${css.overviewRow}:not(:focus)`)
    measured.hover["overview row"] = overviewFill?.settled.fill ?? null
    measured.hoverEvidence["overview row"] = overviewFill
    if (!overviewFill) failures.push("no overview row to point at")
    else
      failures.push(
        ...hoverFailures(overviewFill.settled, [scale.hover]).map(
          (failure) => `overview row: ${failure}`,
        ),
      )
    await page.keyboard.press(keys.switcher)
    await need(page, css.switcherResults, "the switcher")
    await switcherSettled(page)
    const inSwitcher = await page.evaluate(rowsOnPage, css)
    failures.push(...rowFailures(inSwitcher, scale, "in the switcher"))
    if (!inSwitcher.some((row) => row.current))
      failures.push("no chosen row in the switcher")
    // The switcher's choice follows the pointer, so a result draws no hover of its
    // own: pointed at, then left behind by the keys, a row is back at rest.
    const results = page.locator(`${css.switcherResults} [role='option']`)
    await results.nth(2).hover()
    await page.keyboard.press(keys.down)
    await page.keyboard.press(keys.down)
    await page.waitForTimeout(250)
    const left = await results
      .nth(2)
      .evaluate((row) => [
        row.getAttribute("aria-selected"),
        getComputedStyle(row).backgroundColor,
      ])
    measured.hover["switcher row left by the keys"] = left[1]
    if (left[0] === "true")
      failures.push("the keys did not move the switcher's choice off the row pointed at")
    else if (left[1] !== "rgba(0, 0, 0, 0)")
      failures.push(
        `a switcher row the keys left is ${left[1]} under the pointer, not at rest`,
      )
    measured.rows = onLoad.length + inOverview.length + inSwitcher.length
    return { failures, measured }
  },
  // Columns only: the sidebar layout folds this list. Search and captions are
  // the kit's; the rows stay ListRow (#668), which `rows` already weighs.
  list: async (page, { layout }) => {
    if (layout !== "columns")
      return { failures: [], measured: { skipped: "the session list is folded" } }
    await need(page, css.listSearch, "the list search")
    const list = await page.evaluate(measureAdopted, css.sessionList)
    await page.keyboard.press(keys.switcher)
    await need(page, css.switcherResults, "the switcher's list")
    await switcherSettled(page)
    const switcher = await page.evaluate(() => {
      const header = document.querySelector(".workspace-results-group")
      const failures = []
      const named = header?.closest("[role=group]")
      if (!header || header.getAttribute("data-slot") !== "group-header") {
        failures.push("switcher caption is not the kit's GroupHeader")
        return { failures, height: 0 }
      }
      if (
        header.getAttribute("aria-hidden") !== "true" ||
        !named?.getAttribute("aria-label")
      )
        failures.push(
          "switcher caption is exposed in the listbox instead of naming its group",
        )
      const box = header.getBoundingClientRect()
      if (Math.abs(box.height - 27) > 1)
        failures.push(`switcher caption ${box.height}px tall, not 27`)
      const label = header.querySelector("[data-slot=group-header-label]")
      const style = label ? getComputedStyle(label) : null
      if (!style || style.fontSize !== "11px" || style.fontWeight !== "600")
        failures.push(
          `switcher caption type ${style?.fontSize} ${style?.fontWeight}, not 11px 600`,
        )
      return { failures, height: +box.height.toFixed(2) }
    })
    return {
      failures: [...list.failures, ...switcher.failures],
      measured: { search: list.search, rows: list.rows, switcher: switcher.height },
    }
  },
}

/**
 * The session list's search and captions (#657), in the page. Widths follow
 * the layout, so only the kit's slot and the sizes that do not.
 */
function measureAdopted(root) {
  const failures = []
  const scope = document.querySelector(root)
  const read = (selector) => scope?.querySelector(selector) ?? null
  const search = read("[data-slot=search-field]")
  if (!search) failures.push("session list search is not the kit's SearchField")
  else {
    const box = search.getBoundingClientRect()
    const radius = getComputedStyle(search).borderTopLeftRadius
    const probe = document.createElement("div")
    probe.style.borderRadius = "var(--desktop-radius-md)"
    document.querySelector("[data-surface]").append(probe)
    const want = getComputedStyle(probe).borderTopLeftRadius
    probe.remove()
    if (Math.abs(box.height - 32) > 0.5)
      failures.push(`search ${box.height}px tall, not 32`)
    if (radius !== want) failures.push(`search corner ${radius}, not ${want}`)
  }
  const input = read("[data-slot=search-field-input]")
  if (!input) failures.push("session list search has no input")
  else if (getComputedStyle(input).fontSize !== "13px")
    failures.push(`search type ${getComputedStyle(input).fontSize}, not 13px`)
  const group = read("[data-slot=group-header]")
  if (!group) failures.push("session list caption is not the kit's GroupHeader")
  else {
    if (
      group.getAttribute("aria-hidden") !== "true" ||
      !group.closest("[data-list-group]")?.getAttribute("aria-label")
    )
      failures.push(
        "session list caption is exposed in the list instead of naming its group",
      )
    const label = group.querySelector("[data-slot=group-header-label]")
    const style = label ? getComputedStyle(label) : null
    const box = group.getBoundingClientRect()
    if (Math.abs(box.height - 16.5) > 1)
      failures.push(`caption ${box.height}px tall, not 16.5`)
    if (!style || style.fontSize !== "11px" || style.fontWeight !== "600")
      failures.push(`caption type ${style?.fontSize} ${style?.fontWeight}, not 11px 600`)
  }
  const rows = [...(scope?.querySelectorAll("[data-session-row]") ?? [])]
  if (rows.length === 0) failures.push("no session row")
  for (const row of rows) {
    if (!row.classList.contains("desktop-list-row"))
      failures.push("a session row is not ListRow")
    // A row is its group's option, waiting or not.
    if (row.getAttribute("role") !== "option")
      failures.push("a session row is not an option")
    if (row.closest("[data-list-group]")?.getAttribute("role") !== "listbox")
      failures.push("a session row's group is not a listbox")
    if (!row.getAttribute("data-drag-item"))
      failures.push("a session row cannot be carried")
  }
  return {
    failures,
    search: search ? +search.getBoundingClientRect().height.toFixed(2) : 0,
    rows: rows.length,
  }
}

/** Waits for the switcher to finish scaling in (a running glyph spins forever, so only its own). */
function switcherSettled(page) {
  return page.evaluate((selector) => {
    const switcher = document.querySelector(selector)?.closest('[role="dialog"]')
    return Promise.all(
      (switcher?.getAnimations({ subtree: true }) ?? [])
        .filter((animation) => animation.effect?.getTiming().iterations !== Infinity)
        .map((animation) => animation.finished.catch(() => {})),
    )
  }, css.switcherResults)
}

await main(
  {
    name: "shared-controls",
    summary: "the window's repeated patterns: one component each, measured",
    defaults: { engine: "chromium,webkit" },
    options: {
      only: { type: "string" },
    },
    help: `
Checks, per engine and layout (--only badges,empty,identity,keys,list,rims,rows,segmented):
  badges     every count is the kit's Badge as a row's caption (16px tall, at
             least 18 wide, no border, the needs light for what waits); every
             lit point — unread, needs you, the overview's heading included —
             is StatusGlyph's 6px point in its light. On load and in the overview.
  empty      every empty state — the session list's with no match, the right
             panel's "Nothing open" — is the kit's EmptyState in the window's type: a
             quiet one faint footnote, a titled one at reading size, 600.
             Columns: the writing channel's one session is archived, and New
             Session is the kit's tinted pill (28px, fully round,
             --desktop-selected, press scale 0.97). A missing button, the old
             button, another corner, another fill, or a press that does not
             scale fails.
  identity   "nessa Studio" at the sidebar's foot and "‹ nessa Studio" at
             Settings' are one control (ui/identity.tsx): a pill
             the corner controls' size and radius, "nessa" and a word in
             --desktop-muted, named, filled with --desktop-hover under the
             pointer; Settings' row stands where the window's does.
  keys       every <kbd> in the window (the sidebar's search, the session list's
             search, the quick switcher's rows) is the kit's Kbd: 18px tall and at
             least as wide, 11px medium type, --desktop-radius-xs, a 7% fill and
             --desktop-muted ink. Measured on load and with the switcher open.
  list       columns only (the sidebar layout folds the list, and the check
             holds without measuring it). The list's search is the kit's
             SearchField (32px, 13px type, the window's 12px corner); a missing
             input fails. Captions are GroupHeader (11px/600), hidden from the
             listbox, naming a group. Rows are ListRow. The switcher's group
             caption is a GroupHeader 27px tall, hidden the same way.
  rims       every card set into a surface — a code block, an agent's command,
             a widget's card, "Nothing needs you" — has --desktop-card-rim for
             its edge. On load, in the widget sample, in the overview's peek.
  rows       every row of the window's lists — the sidebar's, the session list's,
             the overview's sessions and the switcher's — is the kit's
             SidebarMenuItem or ListRow; under the pointer each kind fills with
             --desktop-hover, a chosen row with --desktop-selected, and an unread
             title weighs --desktop-unread-weight. On load, in the overview and
             with the switcher open.
  segmented  the overview's counts are the kit's SegmentedControl (bare): none
             pressed while every group shows, --desktop-hover under the pointer,
             --desktop-selected pressed, nothing moves as one is chosen, and the
             pressed one chosen again lets go.

Settings' own controls are left out (#632 › Settings is redesigned on its own
branch); its identity at the foot is measured.`,
  },
  async ({ options, rep, url }) => {
    const names = chosen(options.only, Object.keys(checks), options.list)
    await withEngines(options, rep, async (engine, browser) => {
      for (const layout of options.layouts)
        for (const name of names)
          await attempt(rep, { name, engine, layout }, async () => {
            const { page, close } = await openPage(browser, { url, layout })
            const open = async (other) =>
              (await openPage(browser, { url, layout: other })).page
            try {
              await need(page, css.anyReady, "the window")
              return await checks[name](page, { layout, open })
            } finally {
              await close().catch(() => {})
            }
          })
    })
  },
)
