#!/usr/bin/env node
/**
 * Columns: the window's columns never overlap, and the window draws no side
 * rail.
 *
 *   no-overlap       in each layout, at each size, with the sidebar and session
 *                    list shown and hidden, and the Agents overview open and
 *                    closed, every drawn column — the sidebar, the session
 *                    list, then the chat area or the overview — stands left to
 *                    right, each beginning where the one before it ends or
 *                    later, none past the window's edges.
 *   chat-layout      the chats have no tabs: with the side columns folded and
 *                    two panes side by side, no tab strip is drawn; each pane
 *                    has one header, in the titlebar's row, its controls clear
 *                    of the window's own (the cluster on the left, the panel's
 *                    toggle on the right); each pane's picture runs up to the
 *                    window's top edge.
 *   pane-clipping    focusing an overflowing fixture cannot scroll the pane
 *                    root or move its header; the transcript owns scrolling.
 *   quiet-composer   three stacked panes: in a short window a pane you are not
 *                    in has a one-line composer, Stop alone while its turn
 *                    runs, and a circle alone while nothing is typed; going
 *                    into one grows its composer out of the corner over
 *                    several frames while the others stay quiet; a pane left
 *                    with a draft keeps its line; pressing a circle puts the
 *                    caret in that pane's field; in a tall window every
 *                    composer is whole.
 *   overview-narrow  the Agents overview at the size checked: its cover meets
 *                    the sidebar with no strip of what lies beneath; at rest
 *                    each group's card starts below the list's top fade; a
 *                    row opened beneath itself keeps everything inside its
 *                    card.
 *   sidebar-motion   ⌘B folds and unfolds the sidebar as a drawer, on
 *                    --desktop-drawer's curve: what stands beside it (the session
 *                    list, or the panes) and the pane's composer — its left
 *                    edge and its centre — move over several frames, one way,
 *                    to where they rest; with reduced motion they land at once.
 *   split-motion     after reclaiming side-column room,
 *                    ⌘D splits the chat in front and ⌘W closes the new pane:
 *                    each pane's edges and the first composer's centre move
 *                    over several frames, one way, to where they rest; the
 *                    new pane slides in at its size; with reduced motion
 *                    each change lands at once.
 *   titlebar-row     the titlebar's controls are centred 24px below the window's
 *                    top, the line the host centres the traffic lights on
 *                    (`src-tauri/src/platform/macos/traffic_lights.rs`), in
 *                    every frame of a sidebar toggle.
 *   no-rail          the side rail is gone: no rail, no toggle, no `data-rail`
 *                    on the frame, the workspace starts at the window's edge,
 *                    and "nessa Studio" is in the sidebar's foot.
 */
import { sessionRowForRemoval } from "./lib/session-row-target.mjs"
import { attempt, CannotRun } from "./lib/cli.mjs"
import { need, openPage, withEngines } from "./lib/browser.mjs"
import { main } from "./lib/run.mjs"
import { css, keys, names } from "./lib/selectors.mjs"
import {
  flatSurfaceFailures,
  frames,
  hideColumns,
  openPanes,
  paneCountIs,
  settled,
} from "./lib/workspace.mjs"

const sessionListChecks = ["waiting-rows"]

const checks = [
  "pane-clipping",
  "channels-alone",
  ...sessionListChecks,
  "quiet-composer",
  "overview-narrow",
  "sidebar-motion",
  "split-motion",
  "chat-layout",
  "shell-chrome",
  "no-overlap",
  "content-visible",
  "pane-level",
  "titlebar-row",
  "no-rail",
  "overview-covers",
  "draft-held",
  "reply-held",
  "stop-held",
]

const meta = {
  name: "columns",
  summary: "no two columns overlap; the window draws no side rail",
  defaults: { engine: "chromium,webkit" },
  options: {
    only: { type: "string" },
    sizes: { type: "string", default: "1440x900,1000x700,760x700" },
  },
  help: `
Usage: node verification/desktop/scripts/columns.mjs [options]

  --only <list>    Checks, comma-separated: ${checks.join(", ")}
  --sizes <list>   Window sizes (default 1440x900,1000x700,760x700; --quick: the first).

The waiting-rows check requires the columns layout. In sidebar layout it is
reported as not run because that layout has no separate session list.

Checks, per engine, layout and size:
  pane-clipping   focusing an overflowing fixture leaves each pane root at
                  offset zero and its header in place (#1184)
  waiting-rows    three columns: a waiting row in Needs you is a plain session
                  row, the same height as any other, with no answers or
                  question form in the list; clicking it opens the chat, where
                  the request is shown
  channels-alone  three columns: the sidebar lists channels and no session
                  under them; the chosen channel's pinned sessions lead its
                  list under "Pinned", each listed once. Sessions in sidebar:
                  a channel still discloses its sessions
  pane-level      the panes are one flat surface, divided by hairlines, and focus
                  changes no pane's fill or elevation, in both themes, beside and
                  stacked
  content-visible pane bodies and fill stay visible through toggles and a new pane mounts fully opaque at unit scale
  no-overlap       every combination of the sidebar, the session list
                   (columns layout) and the overview leaves the drawn columns in
                   order, none overlapping the next, none past the window's edges
  titlebar-row     the titlebar's controls are centred 24px down, on the traffic
                   lights' line, in every frame of ⌘B closing and opening the sidebar
  no-rail          no side rail, no toggle, the workspace at the window's edge
  overview-covers  with the Agents overview open, the session list and the
                   panes under it are inert
  draft-held       closing a new session that is not the last pane keeps its
                   home and unsent text on the next frame, until the box goes
  reply-held       the source removing an established session that is not the
                   last pane keeps its unsent reply on the next frame
  stop-held        the source removing a session whose agent is at work, and
                   that is not the last pane, keeps Stop and that turn on the
                   next frame`,
}

/** The columns in the order they stand; the chat area and the overview share the last place. */
const columnSelectors = [
  ["sidebar", css.sidebar],
  ["list", css.sessionList],
  ["chat", css.chat],
  ["overview", css.overview],
]

/** Each drawn column's left and right edge, in window pixels. */
function measure(columns) {
  const drawn = []
  for (const [name, selector] of columns) {
    const element = document.querySelector(selector)
    if (!element) continue
    const style = getComputedStyle(element)
    const box = element.getBoundingClientRect()
    if (style.display === "none" || style.visibility === "hidden") continue
    // Under the open overview the list and the chat area keep their layout,
    // covered rather than hidden (`data-overview-covered`, `overview-layer.tsx`).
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
}

/** What is wrong with one arrangement: an overlap, or a column past the window. */
function faults({ drawn, width }) {
  const failures = []
  const overview = drawn.some((c) => c.name === "overview")
  const ordered = drawn.filter((c) => c.name !== "chat" || !overview)
  for (let i = 1; i < ordered.length; i++) {
    const before = ordered[i - 1]
    const after = ordered[i]
    if (after.left < before.right - 1)
      failures.push(
        `${after.name} begins at ${after.left}, inside ${before.name} (ends ${before.right})`,
      )
  }
  for (const column of ordered)
    if (column.left < -1 || column.right > width + 1)
      failures.push(
        `${column.name} [${column.left}, ${column.right}] leaves the window (${width})`,
      )
  return failures
}

/** What is drawn, named as it is — not as it was asked for. */
const describe = ({ drawn }) => drawn.map((c) => c.name).join(" | ") || "nothing"

/** Waits out a change's motion, the pointer parked where it reveals nothing. */
async function rest(page, size) {
  await page.mouse.move(size.width - 40, size.height / 2)
  await settled(page)
  await page.waitForTimeout(450)
}

/** Shows or hides the sidebar. */
async function arrange(page, size, { sidebar }) {
  if (!(await page.locator(css.sidebar).isVisible()))
    await page.keyboard.press(keys.toggleSidebar)
  await settled(page)
  if (!sidebar) await page.keyboard.press(keys.toggleSidebar)
  await rest(page, size)
}

/** The short gateway request fixture lives behind a sidebar folded at 760px. */
async function selectGateway(page) {
  if (!(await page.locator(css.sidebar).isVisible())) {
    await page.keyboard.press(keys.toggleSidebar)
    await settled(page)
  }
  await page
    .locator(css.sidebar)
    .getByRole("button", { name: /^gateway\b/ })
    .first()
    .click()
}

/** Removal is driven from the list, even when a split folded it out of view. */
async function showSessionRows(page, layout) {
  const column = layout === "columns" ? css.sessionList : css.sidebar
  if (!(await page.locator(column).isVisible())) {
    await page.keyboard.press(
      layout === "columns" ? keys.toggleSessionList : keys.toggleSidebar,
    )
    await settled(page)
  }
}

const body = {
  "pane-clipping": async ({ page }) => {
    await openPanes(page, 2)
    await settled(page)
    const states = []
    const failures = []
    for (const pane of await page.locator(css.pane).all()) {
      const state = await pane.evaluate(async (element, headerSelector) => {
        const header = element.querySelector(headerSelector)
        const before = header.getBoundingClientRect().top
        // Isolate #1184's scroll-container mechanism without replaying the
        // whole stress history. Only this owned fixture overflows; the pane's
        // actual stylesheet and the browser's focus scrolling stay untouched.
        const fixture = document.createElement("button")
        fixture.textContent = "Pane overflow focus fixture"
        fixture.style.position = "absolute"
        fixture.style.top = `${element.clientHeight * 3}px`
        element.append(fixture)
        try {
          const outside =
            fixture.getBoundingClientRect().top > element.getBoundingClientRect().bottom
          fixture.focus()
          await new Promise(requestAnimationFrame)
          return {
            outside,
            focused: document.activeElement === fixture,
            top: element.scrollTop,
            left: element.scrollLeft,
            headerShift: header.getBoundingClientRect().top - before,
          }
        } finally {
          fixture.remove()
        }
      }, css.paneHeader)
      states.push(state)
      if (!state.outside || !state.focused)
        failures.push(
          `the overflowing focus fixture did not run: ${JSON.stringify(state)}`,
        )
      if (state.top !== 0 || state.left !== 0 || Math.abs(state.headerShift) > 0.5)
        failures.push(
          `focus scrolled the pane root or its header: ${JSON.stringify(state)}`,
        )
    }
    return { states, failures }
  },
  "chat-layout": async ({ page, size }) => {
    const failures = []
    const states = []
    {
      await arrange(page, size, { sidebar: false })
      if (await page.locator(css.sessionList).isVisible())
        await page.keyboard.press(keys.toggleSessionList)
      await openPanes(page, 2)
      await rest(page, size)
      const state = await page.evaluate(
        (sel) => {
          const box = (e) => {
            const b = e.getBoundingClientRect()
            return { left: b.left, top: b.top, right: b.right, bottom: b.bottom }
          }
          const bar = document.querySelector(sel.titlebar).getBoundingClientRect().height
          const controls = [
            ...document.querySelectorAll(
              `${sel.titlebar} .workspace-titlebar-navigation button, ${sel.titlebar} .workspace-titlebar-trailing button`,
            ),
          ]
            .filter((e) => e.getClientRects().length > 0)
            .map(box)
          const panes = [...document.querySelectorAll(sel.pane)].map((pane) => ({
            box: box(pane),
            headers: [...pane.querySelectorAll(sel.paneHeader)].map((header) => ({
              box: box(header),
              // What a header draws: its name, menu and close, never its padding.
              parts: [
                ...header.querySelectorAll("button, [data-slot], .workspace-pane-name"),
              ]
                .filter((e) => e.getClientRects().length > 0)
                .map(box),
            })),
            picture: [...pane.querySelectorAll(".desktop-header, .desktop-header-image")]
              .filter((e) => e.getClientRects().length > 0)
              .map(box)[0],
            composer: (() => {
              const c = pane.querySelector(sel.composer)?.closest(".desktop-composer")
              return c ? box(c) : null
            })(),
          }))
          return {
            bar,
            // Any tab list outside the right panel would be tabs for the chats.
            tabStrip: [...document.querySelectorAll('[role="tablist"]')].filter(
              (list) => !list.closest("#workspace-panel"),
            ).length,
            controls,
            panes,
          }
        },
        {
          titlebar: css.titlebar,
          pane: css.pane,
          paneHeader: css.paneHeader,
          composer: css.composer,
        },
      )
      states.push(state)
      const when = "two panes"
      if (state.tabStrip) failures.push(`${when}: a tab strip is drawn for the chats`)
      const overlaps = (a, b) =>
        a.left < b.right - 1 &&
        b.left < a.right - 1 &&
        a.top < b.bottom - 1 &&
        b.top < a.bottom - 1
      for (const [index, pane] of state.panes.entries()) {
        if (pane.headers.length !== 1)
          failures.push(`${when}: pane ${index + 1} has ${pane.headers.length} headers`)
        const header = pane.headers[0]
        if (header && (header.box.top < -1 || header.box.bottom > state.bar + 1))
          failures.push(
            `${when}: pane ${index + 1}'s header is not in the titlebar row: ${JSON.stringify(header.box)}`,
          )
        for (const part of header?.parts ?? [])
          for (const control of state.controls)
            if (overlaps(part, control))
              failures.push(
                `${when}: pane ${index + 1}'s header sits on a window control: ${JSON.stringify({ part, control })}`,
              )
        // From the window's top and its pane's own left edge: the corner
        // pane's runs behind the window's controls, cut by nothing.
        if (
          !pane.picture ||
          pane.picture.top > 0.5 ||
          pane.picture.left > pane.box.left + 0.5
        )
          failures.push(
            `${when}: pane ${index + 1}'s picture does not reach the window's top and its pane's left: ${JSON.stringify({ picture: pane.picture, pane: pane.box })}`,
          )
      }
    }
    return { states, failures }
  },

  "shell-chrome": async ({ page, layout, size }) => {
    const failures = []
    const states = []
    for (const sidebar of [true, false]) {
      await arrange(page, size, { sidebar })
      const state = await page.evaluate((sel) => {
        const rect = (e) => {
          const b = e?.getBoundingClientRect()
          return b
            ? {
                x: b.x,
                y: b.y,
                right: b.right,
                bottom: b.bottom,
                width: b.width,
                height: b.height,
              }
            : null
        }
        const titlebar = document.querySelector(sel.titlebar)
        const sidebar = document.querySelector(sel.sidebar)
        return {
          titlebar: rect(titlebar),
          // The pane runs up behind the titlebar; its header is that row.
          pane: rect(document.querySelector(`${sel.pane} ${sel.paneHeader}`)),
          newSessionControl:
            titlebar.querySelector('[aria-label^="New Session"]') !== null,
          sidebar: sidebar?.getAttribute("aria-hidden") === "true" ? null : rect(sidebar),
          drawnSidebar:
            document.querySelector(sel.workspaceWindow).dataset.sidebar === "open",
        }
      }, css)
      states.push({ requestedSidebar: sidebar, ...state })
      const label = `sidebar ${sidebar}`
      // New Session is in the window's top row only where no session list
      // has it at its head.
      if (state.newSessionControl !== (layout !== "columns"))
        failures.push(
          `${label}: New Session ${state.newSessionControl ? "is" : "is not"} in the window toolbar in ${layout}`,
        )
      if (state.titlebar?.x !== 0 || state.titlebar?.right !== size.width)
        failures.push(`${label}: titlebar does not span the window`)
      if (state.sidebar && state.sidebar.y !== 0)
        failures.push(`${label}: sidebar has an extra top row (${state.sidebar.y}px)`)
      if (
        state.pane &&
        (state.pane.y < state.titlebar.y || state.pane.bottom > state.titlebar.bottom + 1)
      )
        failures.push(`${label}: a pane's header is not in the window's top row`)
    }
    if (failures.length) return { states, failures }
    await arrange(page, size, { sidebar: true })
    // The window can fold the sidebar for room; only a drawn footer can be clicked.
    const footerDrawn = await page.locator(css.studio).isVisible()
    if (footerDrawn) {
      await page.locator(css.studio).click()
      await need(page, css.settings, "Settings opened from the footer")
      await page.getByRole("button", { name: names.leaveSettings }).first().click()
      await page.locator(css.settings).waitFor({ state: "hidden" })
    }
    await page.keyboard.press(keys.newSession)
    await need(page, css.paneHome, "New Session opened with its keyboard shortcut")
    return { states, footerDrawn, failures }
  },

  "no-overlap": async ({ page, layout, size }) => {
    const failures = []
    const states = []
    const lists = layout === "columns" ? [true, false] : [true]
    for (const list of lists)
      for (const sidebar of [true, false])
        for (const overview of [false, true]) {
          if (!(await page.locator(css.sidebar).isVisible()))
            await page.keyboard.press(keys.toggleSidebar)
          await settled(page)
          if (layout === "columns") {
            const shown = await page.locator(css.sessionList).isVisible()
            if (shown !== list) await page.keyboard.press(keys.toggleSessionList)
          }
          if (!sidebar) await page.keyboard.press(keys.toggleSidebar)
          if (overview) {
            // Focused, not clicked: at narrow sizes a click lands on what covers it.
            await page.locator(css.composer).first().focus()
            await page.keyboard.press(keys.overview)
            await need(page, css.overview, "the Agents overview")
          }
          await rest(page, size)
          const seen = await page.evaluate(measure, columnSelectors)
          const label = describe(seen)
          states.push({ label, drawn: seen.drawn })
          for (const f of faults(seen)) failures.push(`${label}: ${f}`)
          if (overview) {
            await page.keyboard.press(keys.escape)
            await settled(page)
          }
        }
    return { states: states.length, failures, detail: states }
  },

  "quiet-composer": async ({ page }) => {
    const failures = []
    const composers = () =>
      page.evaluate(() =>
        [...document.querySelectorAll("article.workspace-pane")].map((pane) => {
          const form = pane.querySelector(".desktop-composer")
          const field = form?.querySelector("textarea")
          return {
            key: pane.dataset.paneKey,
            focused: pane.hasAttribute("data-focused"),
            running: form?.hasAttribute("data-running") ?? false,
            empty: form?.hasAttribute("data-empty") ?? false,
            width: form?.getBoundingClientRect().width ?? 0,
            height: form?.getBoundingClientRect().height ?? 0,
            wake: (() => {
              const wake = form?.querySelector(".desktop-composer-wake")
              return wake ? getComputedStyle(wake).display : "none"
            })(),
            typing: document.activeElement === field,
            field: field
              ? getComputedStyle(field.closest(".desktop-composer-body")).display
              : "none",
            choices: [...(form?.querySelectorAll(".desktop-chip") ?? [])].some(
              (chip) => chip.getBoundingClientRect().width > 0,
            ),
          }
        }),
      )
    const stack = async (height) => {
      await page.setViewportSize({ width: 1200, height })
      await page.locator(css.composer).first().click()
      for (let i = 0; i < 2; i++) {
        const count = await page.locator(css.pane).count()
        await page.keyboard.press(keys.splitDown)
        await page
          .waitForFunction(
            ([sel, n]) => document.querySelectorAll(sel).length > n,
            [css.pane, count],
            { timeout: 2000 },
          )
          .catch(() => {})
      }
      await settled(page)
      await frames(page, 6)
    }
    await stack(760)
    const short = await composers()
    if (short.length < 3) throw new CannotRun(`only ${short.length} panes stacked`)
    for (const c of short.filter((c) => !c.focused)) {
      if (c.choices) failures.push(`pane ${c.key}, not focused, still shows its choices`)
      if (c.running && c.field !== "none")
        failures.push(`pane ${c.key}, running and not focused, shows more than Stop`)
      if (!c.running && c.height > 48)
        failures.push(
          `pane ${c.key}, not focused, has a ${c.height}px composer, not one line`,
        )
      // Nothing typed: a circle alone, its mark the only thing on it.
      if (!c.running && c.empty && (c.wake === "none" || c.width > 40 || c.height > 40))
        failures.push(
          `pane ${c.key}, empty and not focused, is a ${c.width}x${c.height}px composer, not a circle`,
        )
      if (!c.running && c.empty && c.field !== "none")
        failures.push(`pane ${c.key}, folded to a circle, still shows its field`)
    }
    if (short.some((c) => c.focused && c.wake !== "none"))
      failures.push("the focused pane shows the circle")
    // Into a quiet pane: its composer grows, over several frames, from the corner.
    const quiet = short.find((c) => !c.focused)
    await page.evaluate((key) => {
      window.__grow = []
      const form = () =>
        document.querySelector(`[data-pane-key="${key}"] .desktop-composer`)
      const start = performance.now()
      const tick = () => {
        const f = form()
        window.__grow.push(f ? getComputedStyle(f).clipPath : "none")
        if (performance.now() - start < 600) requestAnimationFrame(tick)
      }
      requestAnimationFrame(tick)
    }, quiet.key)
    await page.locator(`[data-pane-key="${quiet.key}"] ${css.paneHeader}`).click()
    await page.waitForTimeout(650)
    const clips = new Set(await page.evaluate(() => window.__grow))
    if (clips.size < 3)
      failures.push(`its composer grew in ${clips.size - 1} frames, not several`)
    const after = await composers()
    const grown = after.find((c) => c.key === quiet.key)
    if (!grown?.choices)
      failures.push(`pane ${quiet.key}, focused, does not show its whole composer`)
    if (after.filter((c) => !c.focused).some((c) => c.choices))
      failures.push("a pane left behind kept its whole composer")
    // A draft keeps its line when the pane is left: only an empty one folds.
    // A pane whose turn runs shows Stop alone whatever is typed, so the draft
    // goes in one that is not running.
    const focusOn = async (key) => {
      await page.locator(`[data-pane-key="${key}"] ${css.paneHeader}`).click()
      await settled(page)
      await frames(page, 6)
    }
    const idle = after.filter((c) => !c.running)
    if (idle.length < 2) throw new CannotRun(`only ${idle.length} idle panes stacked`)
    const [drafted, away] = idle
    await focusOn(drafted.key)
    const field = page.locator(`[data-pane-key="${drafted.key}"] textarea`)
    await field.fill("kept")
    try {
      await focusOn(away.key)
      const left = (await composers()).find((c) => c.key === drafted.key)
      if (left?.wake !== "none" || !(left.width > 100))
        failures.push(
          `pane ${drafted.key}, left with a draft, is a ${left?.width}px composer showing ${left?.wake === "none" ? "its line" : "the circle"}`,
        )
      // Pressing a circle: the caret lands in that pane's field. Leave the pane
      // just used for one with a turn, or the draft, so it folds to a circle.
      await focusOn(
        after.find((c) => c.key !== away.key && c.key !== drafted.key)?.key ??
          drafted.key,
      )
      const circled = (await composers()).find(
        (c) => !c.focused && c.empty && c.wake !== "none",
      )
      if (!circled) failures.push("no empty pane left to press the circle of")
      else {
        await page
          .locator(`[data-pane-key="${circled.key}"] .desktop-composer-wake`)
          .click()
        await settled(page)
        await frames(page, 6)
        const pressed = (await composers()).find((c) => c.key === circled.key)
        if (!pressed?.focused || !pressed.typing || !pressed.choices)
          failures.push(
            `pressing pane ${circled.key}'s circle left it ${JSON.stringify(pressed)}`,
          )
      }
    } finally {
      // The draft goes again, whatever happened above.
      await focusOn(drafted.key)
      await field.fill("")
    }
    // Tall: room for every composer.
    await page.setViewportSize({ width: 1200, height: 1500 })
    await settled(page)
    await frames(page, 6)
    const tall = await composers()
    if (tall.some((c) => !c.choices && !c.running))
      failures.push("in a tall window a composer is still quiet")
    return { short, after, tall, failures }
  },

  "waiting-rows": async ({ page }) => {
    const failures = []
    await selectGateway(page)
    const waiting = page.locator('[data-list-group="needs-you"] [data-session-row]')
    await waiting
      .first()
      .waitFor({ timeout: 10_000 })
      .catch(() => {})
    if (!(await waiting.count())) throw new CannotRun("nothing is in Needs you")
    const seen = await page.evaluate(() => {
      const group = document.querySelector('[data-list-group="needs-you"]')
      const rows = [...document.querySelectorAll(".workspace-list [data-session-row]")]
      const height = (row) => Math.round(row.getBoundingClientRect().height)
      return {
        role: group?.getAttribute("role"),
        // Anything in the group that is not a row: a card, a form, an answer.
        extra: [
          ...(group?.querySelectorAll("button, input, textarea, [role=radio]") ?? []),
        ]
          .filter((control) => !control.closest("[data-session-row]"))
          .map((control) => control.getAttribute("aria-label") ?? control.textContent),
        waiting: [...(group?.querySelectorAll("[data-session-row]") ?? [])].map(height),
        others: rows.filter((row) => !group?.contains(row)).map(height),
      }
    })
    if (seen.role !== "listbox")
      failures.push(`Needs you is a ${seen.role}, not a listbox`)
    if (seen.extra.length)
      failures.push(`Needs you draws controls beside its rows: ${seen.extra.join(", ")}`)
    const tallest = Math.max(...seen.others, ...seen.waiting.slice(0, 1))
    if (seen.waiting.some((height) => height > tallest))
      failures.push(`a waiting row is ${Math.max(...seen.waiting)}px, taller than a row`)
    // What it asks is in its chat.
    await waiting.first().click()
    const asked = await page
      .locator(".workspace-approval, .workspace-question")
      .first()
      .waitFor({ timeout: 10_000 })
      .then(() => true)
      .catch(() => false)
    if (!asked) failures.push("the waiting session's chat shows no request")
    return { failures, detail: seen }
  },

  "channels-alone": async ({ page, layout }) => {
    const failures = []
    await settled(page)
    const seen = await page.evaluate(() => {
      const rows = (scope) =>
        [...document.querySelectorAll(`${scope} [data-session-row]`)].map((row) =>
          row.getAttribute("data-session-row"),
        )
      const groups = [...document.querySelectorAll(".workspace-list [data-list-group]")]
      return {
        sidebar: rows(".workspace-sidebar"),
        list: rows(".workspace-list"),
        first: groups[0]?.getAttribute("data-list-group") ?? null,
        pinned: rows('.workspace-list [data-list-group="pinned"]'),
      }
    })
    if (layout === "columns") {
      if (seen.sidebar.length)
        failures.push(
          `the sidebar lists ${seen.sidebar.length} sessions under its channels`,
        )
      if (seen.first !== "pinned" || seen.pinned.length === 0)
        failures.push(`the list starts with ${seen.first}, not the pinned sessions`)
      if (new Set(seen.list).size !== seen.list.length)
        failures.push("a session is listed twice")
    } else if (seen.sidebar.length === 0) {
      failures.push("sessions in sidebar discloses no session under its channels")
    }
    return { failures, detail: seen }
  },

  "overview-narrow": async ({ page }) => {
    const failures = []
    await page.keyboard.press(keys.overview)
    await page.locator(".agents-overview-list").first().waitFor({ timeout: 5000 })
    await settled(page)
    const at = await page.evaluate(() => {
      const box = (e) => e?.getBoundingClientRect() ?? null
      const sidebar = box(document.querySelector(".workspace-sidebar"))
      const cover = box(document.querySelector(".workspace-overview-layer"))
      const scroll = document.querySelector(
        ".agents-overview-side > .agents-overview-scroll",
      )
      const fade = scroll
        ? parseFloat(getComputedStyle(scroll).maskImage.match(/(\d+)px/)?.[1] ?? "0")
        : 0
      const top = box(scroll)?.top ?? 0
      const cards = [...document.querySelectorAll(".agents-overview-list")]
        .map((e) => box(e).top)
        .filter((y) => y < top + 200)
      return {
        sidebar:
          sidebar && document.querySelector('.workspace[data-sidebar="open"]')
            ? sidebar.right
            : null,
        cover: cover?.left ?? null,
        fadeEnd: top + fade,
        cards,
        scrolled: scroll?.scrollTop ?? 0,
      }
    })
    if (at.sidebar !== null && Math.abs(at.sidebar - at.cover) > 1)
      failures.push(
        `the overview's cover starts at ${at.cover}, the sidebar ends at ${at.sidebar}`,
      )
    if (at.scrolled === 0)
      for (const y of at.cards)
        if (y < at.fadeEnd - 1)
          failures.push(`a card's top (${y}) is under the list's fade (to ${at.fadeEnd})`)
    // A row opened beneath itself: nothing in it past its card.
    const row = page.locator(".agents-row").first()
    await row.click()
    await page
      .locator(".agents-inline-peek")
      .first()
      .waitFor({ timeout: 3000 })
      .catch(() => {})
    await settled(page)
    const over = await page.evaluate(() => {
      const peek = document.querySelector(".agents-inline-peek")
      if (!peek) return null
      const card = peek.closest(".agents-overview-list").getBoundingClientRect()
      return [...peek.querySelectorAll("*")]
        .filter((e) => {
          if (e.closest(".agents-truncate, [data-slot='code-block']")) return false
          const b = e.getBoundingClientRect()
          return b.width > 0 && (b.right > card.right + 0.5 || b.left < card.left - 0.5)
        })
        .map((e) => `${e.tagName.toLowerCase()}.${String(e.className).split(" ")[0]}`)
    })
    if (over?.length)
      failures.push(`inside an opened row, past its card: ${over.slice(0, 4).join(", ")}`)
    return { at, failures }
  },

  "sidebar-motion": async ({ page, layout }) => {
    const failures = []
    const runs = []
    // What stands just right of the sidebar — the list's content, or the
    // first pane — and that pane's composer: its left edge and its centre.
    const watched = {
      beside: layout === "columns" ? ".workspace-list-inner" : css.pane,
      composer: css.composer,
    }
    const measure = () =>
      page.evaluate((sel) => {
        const box = (s) => document.querySelector(s)?.getBoundingClientRect()
        const beside = box(sel.beside)
        const composer = box(sel.composer)
        return {
          beside: beside?.left ?? null,
          composer: composer?.left ?? null,
          centre: composer ? composer.left + composer.width / 2 : null,
        }
      }, watched)
    const toggle = async (step) => {
      const before = await measure()
      await page.evaluate((sel) => {
        window.__sidebarFrames = []
        const start = performance.now()
        const box = (s) => document.querySelector(s)?.getBoundingClientRect()
        const tick = () => {
          const beside = box(sel.beside)
          const composer = box(sel.composer)
          window.__sidebarFrames.push({
            beside: beside?.left ?? null,
            composer: composer?.left ?? null,
            centre: composer ? composer.left + composer.width / 2 : null,
          })
          if (performance.now() - start < 900) requestAnimationFrame(tick)
        }
        requestAnimationFrame(tick)
      }, watched)
      await page.keyboard.press(keys.toggleSidebar)
      await page.waitForFunction(() => window.__sidebarFrames.length > 0)
      await settled(page)
      await frames(page, 4)
      const seen = await page.evaluate(() => window.__sidebarFrames)
      return { step, before, seen, rest: await measure() }
    }
    const judge = ({ step, before, seen, rest }, reduced) => {
      const name = `${step}${reduced ? " (reduced)" : ""}`
      for (const part of ["beside", "composer", "centre"]) {
        const values = seen
          .map((frame) => frame[part])
          .filter((x) => typeof x === "number")
        const from = before[part]
        const to = values.at(-1)
        if (typeof from !== "number" || typeof to !== "number") {
          failures.push(`${name}: ${part} was not measured`)
          continue
        }
        const between = new Set(
          values
            .filter((x) => x > Math.min(from, to) + 1 && x < Math.max(from, to) - 1)
            .map(Math.round),
        )
        runs.push({
          step,
          reduced,
          part,
          from,
          to,
          rest: rest[part],
          between: between.size,
        })
        if (Math.abs(to - rest[part]) > 1)
          failures.push(`${name}: ${part} ended at ${to}, rests at ${rest[part]}`)
        if (part === "beside" && Math.abs(from - to) < 40)
          failures.push(`${name}: nothing beside the sidebar moved`)
        if (part === "beside" && !reduced && between.size < 3)
          failures.push(
            `${name}: moved in ${between.size} in-between frames, not over several`,
          )
        if (reduced && between.size > 0)
          failures.push(
            `${name}: ${part} drew ${between.size} in-between frames, not at once`,
          )
        // One way only: never back by more than a pixel.
        const back = values.slice(1).filter((x, i) => {
          const previous = values[i]
          return to > from ? x < previous - 1 : x > previous + 1
        })
        if (back.length) failures.push(`${name}: ${part} moved back ${back.length} times`)
      }
    }
    for (const step of ["close", "open"]) judge(await toggle(step), false)
    await page.emulateMedia({ reducedMotion: "reduce" })
    await frames(page, 4)
    for (const step of ["close", "open"]) judge(await toggle(step), true)
    await page.emulateMedia({ reducedMotion: "no-preference" })
    return { runs, failures }
  },

  "split-motion": async ({ page, layout }) => {
    // The split must be admitted before its motion can be measured. Side-column
    // motion has its own check; leave room for two readable panes at 760px too.
    await hideColumns(page, layout)
    const failures = []
    const runs = []
    // Each pane's edges, and the composer's centre in the pane that was there.
    const sample = () => {
      const boxes = {}
      for (const pane of document.querySelectorAll("[data-pane-key]")) {
        if (pane.closest(".split-panes-ghost")) continue
        const b = pane.getBoundingClientRect()
        boxes[`pane ${pane.dataset.paneKey} left`] = b.left
        boxes[`pane ${pane.dataset.paneKey} right`] = b.right
      }
      const field = document.querySelector('[data-pane-key="1"] textarea')
      if (field) {
        const b = field.getBoundingClientRect()
        boxes["composer centre"] = b.left + b.width / 2
      }
      return boxes
    }
    // Every step starts at rest: the last one's flights have landed.
    const atRest = () =>
      page.waitForFunction(
        () =>
          !document
            .getAnimations()
            .some(
              (a) =>
                (a.playState === "running" || a.pending) &&
                a.effect?.getTiming?.().iterations !== Infinity,
            ),
        null,
        { timeout: 3000, polling: "raf" },
      )
    const run = async (step, key, reduced) => {
      await atRest()
      const before = await page.evaluate(sample)
      await page.evaluate((source) => {
        const measure = new Function(`return (${source})()`)
        window.__splitFrames = []
        window.__splitOn = true
        const tick = () => {
          window.__splitFrames.push(measure())
          if (window.__splitOn) requestAnimationFrame(tick)
        }
        requestAnimationFrame(tick)
      }, sample.toString())
      const panes = await page.locator(css.pane).count()
      await page.keyboard.press(key)
      // The grid draws the new arrangement a few frames on; then it moves.
      await page
        .waitForFunction(
          ([sel, count]) => document.querySelectorAll(sel).length !== count,
          [css.pane, panes],
          { timeout: 2000 },
        )
        .catch(() => {})
      await settled(page)
      await frames(page, 2)
      await atRest()
      await frames(page, 4)
      const seen = await page.evaluate(() => {
        window.__splitOn = false
        return window.__splitFrames
      })
      if (step.startsWith("⌘D") && (await page.locator(css.pane).count()) === panes)
        throw new CannotRun("no room for a pane beside at this size")
      const rest = await page.evaluate(sample)
      const name = `${step}${reduced ? " (reduced)" : ""}`
      let moved = 0
      for (const part of Object.keys(rest)) {
        const values = seen
          .map((frame) => frame[part])
          .filter((x) => typeof x === "number")
        // A new pane is judged from its first frame; what was there, from before.
        const from = before[part] ?? values[0]
        const to = rest[part]
        if (typeof from !== "number" || Math.abs(from - to) < 2) continue
        moved++
        const between = new Set(
          values
            .filter((x) => x > Math.min(from, to) + 1 && x < Math.max(from, to) - 1)
            .map(Math.round),
        )
        runs.push({ step, reduced, part, from, to, between: between.size })
        if (Math.abs((values.at(-1) ?? to) - to) > 1)
          failures.push(`${name}: ${part} ended at ${values.at(-1)}, rests at ${to}`)
        if (!reduced && between.size < 3)
          failures.push(`${name}: ${part} moved in ${between.size} in-between frames`)
        // With reduced motion nothing travels. A close that gives a folded side
        // column its room back puts it back the frame before the grid draws its
        // new boxes (`paint-with-panes.ts`): one staged frame, not motion.
        if (reduced && between.size > 1)
          failures.push(
            `${name}: ${part} drew ${between.size} in-between frames, not at once`,
          )
        const back = values.slice(1).filter((x, i) => {
          const previous = values[i]
          return to > from ? x < previous - 1 : x > previous + 1
        })
        if (back.length)
          failures.push(
            `${name}: ${part} moved back ${back.length} times: ${values.map(Math.round).join(" ")}`,
          )
      }
      if (moved === 0) failures.push(`${name}: nothing moved`)
    }
    for (const reduced of [false, true]) {
      await page.emulateMedia({ reducedMotion: reduced ? "reduce" : "no-preference" })
      await frames(page, 4)
      // ⌘D splits the chat the caret is in.
      await page.locator(css.composer).first().click()
      await run("⌘D split", keys.splitRight, reduced)
      await run("⌘W close", keys.closePane, reduced)
    }
    await page.emulateMedia({ reducedMotion: "no-preference" })
    return { runs, failures }
  },

  "pane-level": async ({ page }) => {
    await openPanes(page, 2)
    const failures = []
    const runs = []
    for (const theme of ["dark", "light"]) {
      await page.evaluate(
        (theme) => document.documentElement.classList.toggle("dark", theme === "dark"),
        theme,
      )
      for (const focused of [0, 1]) {
        await page.locator(css.composer).nth(focused).focus()
        await settled(page)
        const surfaces = await page.evaluate(
          (selector) =>
            [...document.querySelectorAll(selector)].map((element) => {
              const style = getComputedStyle(element)
              return {
                fill: style.backgroundColor,
                shadow: style.boxShadow
                  .split(/,(?![^()]*\))/)
                  .filter((part) => !part.includes("inset"))
                  .map((part) => part.trim())
                  .join(","),
              }
            }),
          css.pane,
        )
        runs.push({ theme, focused, surfaces })
        if (
          surfaces.length !== 2 ||
          surfaces[0].fill !== surfaces[1].fill ||
          surfaces[0].shadow !== surfaces[1].shadow
        )
          failures.push(
            `${theme}, focus ${focused}: panes have different fill or elevation`,
          )
      }
    }
    // Beside, and one of the two split in a row: every hairline meets an edge,
    // in both themes.
    const flatIn = async (shape) => {
      for (const theme of ["dark", "light"]) {
        await page.evaluate(
          (theme) => document.documentElement.classList.toggle("dark", theme === "dark"),
          theme,
        )
        await settled(page)
        for (const broken of await flatSurfaceFailures(page))
          failures.push(`${theme}, ${shape}: ${broken}`)
      }
    }
    await flatIn("beside")
    await page.locator(css.composer).nth(1).focus()
    await page.keyboard.press(keys.splitDown)
    await paneCountIs(page, 3)
    await settled(page)
    // A narrow window stacks every pane, so there may be more than one row.
    const rows = await page.locator(`${css.chat} ${css.paneEdge}[data-axis="y"]`).count()
    if (rows < 1) failures.push(`⇧⌘\\ left no row hairline`)
    await flatIn("stacked")
    return { runs, failures }
  },

  "content-visible": async ({ page, layout }) => {
    const runs = []
    const failures = []
    const actions = [keys.toggleSidebar, keys.toggleSidebar]
    if (layout === "columns") actions.push(keys.toggleSessionList, keys.toggleSessionList)
    actions.push("mount filled pane")
    for (const key of actions) {
      const mounting = key === "mount filled pane"
      await settled(page)
      await page.evaluate(
        ({ pane, body, header, flight, mounting }) => {
          // Each pane with the opacity of every box from its body up to it, so a
          // partial dim fails as surely as a blackout.
          const observed = [...document.querySelectorAll(pane)].map((element) => {
            const chain = []
            for (
              let at = element.querySelector(body);
              at && at !== element.parentElement;
              at = at.parentElement
            )
              chain.push({ at, opacity: Number(getComputedStyle(at).opacity) })
            return { element, fill: getComputedStyle(element).backgroundColor, chain }
          })
          const initialPanes = new Set(observed.map(({ element }) => element))
          const chrome = document.querySelector("[data-sidebar]")
          window.__contentFrames = {
            running: true,
            frames: 0,
            failures: [],
            before: `${chrome?.dataset.sidebar}/${document.querySelector("[data-list]")?.dataset.list}`,
            geometry: new Set(),
            flights: 0,
            mounted: new Set(),
            mountedFrames: 0,
            minimumMountedOpacity: 1,
          }
          const sample = () => {
            const result = window.__contentFrames
            if (!result.running) return
            result.frames++
            if (document.querySelector(flight)) result.flights++
            const first = observed[0]?.element.getBoundingClientRect()
            if (first)
              result.geometry.add(`${first.left.toFixed(1)},${first.width.toFixed(1)}`)
            for (const { element, fill, chain } of observed) {
              if (!element.isConnected) {
                result.failures.push("pane was replaced during a chrome toggle")
                continue
              }
              const contents = element.querySelector(body)
              if (!contents) {
                result.failures.push("pane body disappeared")
                continue
              }
              for (
                let at = contents;
                at && at !== element.parentElement;
                at = at.parentElement
              ) {
                const style = getComputedStyle(at)
                if (
                  style.contentVisibility === "hidden" ||
                  style.visibility === "hidden" ||
                  style.display === "none" ||
                  Number(style.opacity) === 0
                )
                  result.failures.push(
                    `${at.className}: content hidden during transition`,
                  )
              }
              for (const { at, opacity } of chain)
                if (at.isConnected && Number(getComputedStyle(at).opacity) < opacity)
                  result.failures.push(
                    `${at.className}: content dimmed during transition`,
                  )
              if (getComputedStyle(element).backgroundColor !== fill)
                result.failures.push("pane fill changed during transition")
            }
            if (mounting)
              for (const element of document.querySelectorAll(pane)) {
                if (initialPanes.has(element)) continue
                result.mounted.add(element.dataset.paneKey)
                result.mountedFrames++
                for (const target of [
                  element.querySelector(body),
                  element.querySelector(header),
                ]) {
                  if (!target) {
                    result.failures.push("mounted pane body or header is missing")
                    continue
                  }
                  let opacity = 1
                  for (let at = target; at; at = at.parentElement) {
                    const style = getComputedStyle(at)
                    opacity *= Number(style.opacity)
                    if (
                      style.display === "none" ||
                      style.visibility !== "visible" ||
                      style.contentVisibility === "hidden"
                    )
                      result.failures.push("mounted pane body or header is hidden")
                  }
                  result.minimumMountedOpacity = Math.min(
                    result.minimumMountedOpacity,
                    opacity,
                  )
                  if (opacity !== 1)
                    result.failures.push("mounted pane body or header is dimmed")
                }
                // It may slide in from the edge it lands against, never be
                // scaled: its content is drawn at its own size throughout.
                for (const target of [element, element.querySelector(header)]) {
                  if (!target) continue
                  const transform = getComputedStyle(target).transform
                  if (transform === "none") continue
                  const m = new DOMMatrixReadOnly(transform)
                  if (
                    Math.abs(m.a - 1) > 0.001 ||
                    Math.abs(m.d - 1) > 0.001 ||
                    Math.abs(m.b) > 0.001 ||
                    Math.abs(m.c) > 0.001
                  )
                    result.failures.push("mounted pane root or header is scaled")
                }
              }
            requestAnimationFrame(sample)
          }
          sample()
        },
        {
          pane: css.pane,
          body: css.paneBody,
          header: css.paneHeader,
          flight: css.workspaceFlight,
          mounting,
        },
      )
      try {
        if (mounting) await openPanes(page, 2)
        else await page.keyboard.press(key)
        await settled(page)
        await frames(page)
        const result = await page.evaluate(() => {
          const result = window.__contentFrames
          result.running = false
          const chrome = document.querySelector("[data-sidebar]")
          return {
            frames: result.frames,
            failures: result.failures,
            before: result.before,
            after: `${chrome?.dataset.sidebar}/${document.querySelector("[data-list]")?.dataset.list}`,
            positions: result.geometry.size,
            flights: result.flights,
            mounted: [...result.mounted],
            mountedFrames: result.mountedFrames,
            minimumMountedOpacity: result.minimumMountedOpacity,
          }
        })
        runs.push({
          key,
          frames: result.frames,
          positions: result.positions,
          flights: result.flights,
          mounted: result.mounted,
          mountedFrames: result.mountedFrames,
          minimumMountedOpacity: result.minimumMountedOpacity,
        })
        if (mounting && (result.mounted.length !== 1 || result.mountedFrames < 2))
          failures.push("split did not mount and sample one new filled pane")
        if (result.frames < 2) failures.push(`${key}: no transition frames sampled`)
        // A column toggle and a split each move the panes on the drawer's
        // curve, their content painted throughout (above): never dimmed,
        // hidden or rescaled, as #914 asked.
        if (!mounting && result.before === result.after)
          failures.push(`${key}: the toggle changed nothing`)
        else if (!mounting && result.positions < 2)
          failures.push(`${key}: the pane bounds changed nothing`)
        failures.push(
          ...[...new Set(result.failures)].map((message) => `${key}: ${message}`),
        )
      } finally {
        await page.evaluate(() => {
          window.__contentFrames.running = false
        })
      }
    }
    try {
      // The pane already open still shows a finished scene. The one just
      // mounted is still taking its frames. Returning on the first finished
      // scene would read the new one before it is ready.
      await page.waitForFunction(
        () => {
          const shown = [...document.querySelectorAll(".desktop-night-scene")].filter(
            (scene) => {
              const box = scene.getBoundingClientRect()
              return box.width > 0 && box.height > 0
            },
          )
          return (
            shown.length > 0 &&
            shown.every((scene) => scene.hasAttribute("data-scene-complete"))
          )
        },
        null,
        { timeout: 1000, polling: "raf" },
      )
    } catch {
      failures.push("night scene did not finish laying out after the split settled")
    }
    const scenes = await page.evaluate(() =>
      [...document.querySelectorAll(".desktop-night-scene")].map((scene) => {
        const box = scene.getBoundingClientRect()
        const layers = scene.querySelector(".desktop-night-scene-layers")
        return {
          shown: box.width > 0 && box.height > 0,
          ready: scene.hasAttribute("data-scene-ready"),
          complete: scene.hasAttribute("data-scene-complete"),
          skipped: getComputedStyle(scene).contentVisibility === "hidden",
          width: layers ? layers.getBoundingClientRect().width : 0,
        }
      }),
    )
    const shown = scenes.filter((scene) => scene.shown)
    if (shown.length === 0) failures.push("no night scene was shown after the split")
    for (const scene of shown) {
      if (!scene.ready || !scene.complete)
        failures.push("night scene stayed unready after the split settled")
      if (scene.skipped)
        failures.push("night scene text stayed skipped after the split settled")
      if (scene.width < 1) failures.push("night scene text has no width")
    }
    return { runs, failures }
  },

  "titlebar-row": async ({ page, size }) => {
    const failures = []
    const runs = []
    {
      await arrange(page, size, { sidebar: true })
      for (const step of ["close", "open"]) {
        await page.evaluate(
          (sel) => {
            window.__titlebarRows = []
            const start = performance.now()
            const tick = () => {
              const titlebar = document.querySelector(sel.titlebar)
              const half = titlebar ? titlebar.getBoundingClientRect().height / 2 : null
              const centres = [...document.querySelectorAll(sel.controls)]
                .filter((button) => getComputedStyle(button).visibility !== "hidden")
                .map((button) => {
                  const box = button.getBoundingClientRect()
                  return {
                    name: button.getAttribute("aria-label"),
                    y: box.top + box.height / 2,
                  }
                })
              window.__titlebarRows.push({ half, centres })
              if (performance.now() - start < 700) requestAnimationFrame(tick)
            }
            requestAnimationFrame(tick)
          },
          {
            titlebar: css.titlebar,
            controls: `${css.titlebar} .workspace-titlebar-navigation .desktop-icon-button, ${css.titlebar} .workspace-titlebar-trailing > .desktop-icon-button`,
          },
        )
        await page.keyboard.press(keys.toggleSidebar)
        await rest(page, size)
        const frames = await page.evaluate(() => window.__titlebarRows)
        if (!frames.length || frames.some((frame) => frame.centres.length === 0))
          throw new Error(`${step}: no titlebar control measured`)
        runs.push({ step, frames: frames.length })
        // 24px is the native row centre too: the host reads the same height
        // from styles.css (`src-tauri/titlebar_geometry.rs`).
        for (const frame of frames) {
          if (frame.half !== 24)
            failures.push(
              `${step}: ` +
                (frame.half === null
                  ? "no titlebar"
                  : `the titlebar is ${frame.half * 2}px tall, not 48`),
            )
          for (const { name, y } of frame.centres)
            if (Math.abs(y - 24) > 0.5)
              failures.push(`${step}: ${name} centred at ${y.toFixed(1)}px, not 24`)
        }
      }
    }
    return { runs, failures: [...new Set(failures)] }
  },

  "no-rail": async ({ page }) => {
    const seen = await page.evaluate(
      ({ frame, workspace }) => ({
        rail:
          document.querySelector(".side-rail, .side-rail-toggle, .side-rail-studio") !==
          null,
        mode: document.querySelector(frame)?.dataset.rail ?? null,
        workspaceLeft: document.querySelector(workspace)?.getBoundingClientRect().left,
        studio:
          document.querySelector(
            ".workspace-sidebar .workspace-identity .desktop-identity-button",
          ) !== null,
      }),
      { frame: css.workspaceWindow, workspace: css.workspace },
    )
    const failures = []
    if (seen.rail) failures.push("the window draws a side rail or its toggle")
    if (seen.mode !== null) failures.push(`the frame says data-rail=${seen.mode}`)
    if (seen.workspaceLeft !== 0)
      failures.push(
        `the workspace begins at ${seen.workspaceLeft}, not the window's edge`,
      )
    if (!seen.studio) failures.push(`"nessa Studio" is not in the sidebar's foot`)
    return { ...seen, failures }
  },

  "overview-covers": async ({ page, size }) => {
    await arrange(page, size, { sidebar: true })
    await page.locator(css.composer).first().focus()
    await page.keyboard.press(keys.overview)
    await need(page, css.overview, "the Agents overview")
    await rest(page, size)
    const reachable = await page.evaluate(
      (selectors) =>
        selectors.flatMap((selector) =>
          [...document.querySelectorAll(selector)]
            .filter((element) => !element.closest("[inert]"))
            .map(() => selector),
        ),
      [css.sessionList, css.pane],
    )
    const cardTop = await page
      .locator(".agents-overview-surface")
      .evaluate((e) => e.getBoundingClientRect().top)
    const toolbarBottom = await page
      .locator(css.titlebar)
      .evaluate((e) => e.getBoundingClientRect().bottom)
    const failures = reachable.length
      ? [`under the overview, not inert: ${[...new Set(reachable)].join(", ")}`]
      : []
    if (cardTop < toolbarBottom) failures.push("Agents card overlaps the window toolbar")
    return { reachable, cardTop, toolbarBottom, failures }
  },

  "draft-held": async ({ page, layout }) => {
    await hideColumns(page, layout)
    const text = "unsent line"
    const before = await page.locator(css.pane).count()
    await page.keyboard.press(keys.newSessionBeside)
    await need(page, css.paneHome, "a new session's home")
    const field = page.locator(`${css.paneHome} textarea`)
    await field.fill(text)
    await frames(page, 2)
    const typed = await field.inputValue()
    if (typed !== text) throw new CannotRun(`the home field reads "${typed}"`)
    await page.evaluate(
      ({ pane, home }) => {
        window.__heldDraft = null
        window.addEventListener(
          "keydown",
          (event) => {
            if (event.code !== "KeyW" || !event.metaKey) return
            requestAnimationFrame(() => {
              window.__heldDraft = [...document.querySelectorAll(pane)].map((item) => ({
                label: item.getAttribute("aria-label"),
                home: item.querySelector(home) !== null,
                text: item.querySelector("textarea")?.value ?? "",
              }))
            })
          },
          true,
        )
      },
      { pane: css.pane, home: css.paneHome },
    )
    await page.keyboard.press(keys.closePane)
    await page.waitForFunction(() => window.__heldDraft !== null)
    const sample = await page.evaluate(() => window.__heldDraft)
    await settled(page)
    await frames(page, 4)
    const after = await page.locator(css.pane).count()
    const failures = []
    const kept = sample?.find((item) => item.text === text)
    if (!sample) failures.push("the close did not sample the next frame")
    else if (!kept)
      failures.push(`the next frame has no unsent text: ${JSON.stringify(sample)}`)
    else {
      if (!kept.home) failures.push("the held box has the text but not the home")
      if (kept.label !== "New session")
        failures.push(`the held box is labelled ${kept.label}`)
      if (sample.length < before + 1)
        failures.push(
          `the next frame has ${sample.length} panes; the close started from ${before + 1}`,
        )
    }
    if (after !== before)
      failures.push(`after the box goes, ${after} panes remain; started from ${before}`)
    return { sample, before, after, failures }
  },

  /**
   * The source removes an established session while another pane stays.
   * The box keeps the unsent reply on the next frame.
   *
   * The reply goes in the pane that was already open. The session the
   * switcher opens beside it can belong to another channel, and the list
   * shows only the channel in view.
   */
  "reply-held": async ({ page, layout }) => {
    await hideColumns(page, layout)
    const text = "unsent reply"
    const before = await page.locator(css.pane).count()
    const open = page.locator(css.focusedPane).first()
    const label = await open.getAttribute("aria-label")
    const key = await open.getAttribute("data-pane-key")
    if (!label || !key) throw new CannotRun("the open pane has no label")
    await openPanes(page, before + 1)
    const opened = await page.locator(css.pane).count()
    const field = page.locator(`[data-pane-key="${key}"] textarea`).first()
    await field.click()
    await field.fill(text)
    await frames(page, 2)
    const typed = await field.inputValue()
    if (typed !== text) throw new CannotRun(`the composer reads "${typed}"`)
    await settled(page)
    await frames(page, 2)
    await page.evaluate((pane) => {
      window.__heldReply = null
      window.addEventListener(
        "click",
        (event) => {
          const target = event.target instanceof Element ? event.target : null
          const removal = target?.closest(
            "[data-session-action='archive'], [data-delete-action='confirm']",
          )
          if (!removal) return
          requestAnimationFrame(() => {
            window.__heldReply = [...document.querySelectorAll(pane)].map((item) => ({
              label: item.getAttribute("aria-label"),
              text: item.querySelector("textarea")?.value ?? "",
            }))
          })
        },
        true,
      )
    }, css.pane)
    await showSessionRows(page, layout)
    const row = await sessionRowForRemoval(page, label)
    await row.hover()
    const archive = row.locator('[data-session-action="archive"]')
    if ((await archive.count()) > 0) await archive.click()
    else {
      await row.click({ button: "right" })
      await page.getByRole("menuitem", { name: "Delete…" }).click()
      await page.locator('[data-delete-action="confirm"]').click()
    }
    await page.waitForFunction(() => window.__heldReply !== null)
    const sample = await page.evaluate(() => window.__heldReply)
    await settled(page)
    await frames(page, 4)
    const after = await page.locator(css.pane).count()
    const failures = []
    const kept = sample?.find((item) => item.text === text)
    if (!sample) failures.push("the removal did not sample the next frame")
    else if (!kept)
      failures.push(`the next frame has no unsent reply: ${JSON.stringify(sample)}`)
    else if (kept.label !== label)
      failures.push(`the held box is labelled ${kept.label}, was ${label}`)
    if (after !== opened - 1)
      failures.push(
        `after the box goes, ${after} panes remain; the removal started from ${opened}`,
      )
    return { sample, label, before, opened, after, failures }
  },

  /**
   * The source removes a session whose agent is at work, while another
   * pane stays. The box keeps Stop and that turn on the next frame.
   * Send in its place, while the turn is still showing, is the bug.
   */
  "stop-held": async ({ page, layout }) => {
    await showSessionRows(page, layout)
    const title = "Split panes for the chat workspace"
    const activity = "Editing workspace-panes.tsx"
    const before = await page.locator(css.pane).count()
    let row = await sessionRowForRemoval(page, title)
    await row.click()
    await page.waitForFunction(
      ({ pane, turn }) =>
        [...document.querySelectorAll(pane)].some((item) => {
          const stop =
            item.querySelector("button.desktop-send")?.getAttribute("aria-label") ===
            "Stop"
          const live = item.querySelector(".workspace-live")?.textContent ?? ""
          return stop && live.includes(turn)
        }),
      { pane: css.pane, turn: activity },
    )
    await openPanes(page, before + 1)
    const opened = await page.locator(css.pane).count()
    const showing = await page.evaluate(
      ({ pane, turn }) =>
        [...document.querySelectorAll(pane)].some((item) => {
          const stop =
            item.querySelector("button.desktop-send")?.getAttribute("aria-label") ===
            "Stop"
          const live = item.querySelector(".workspace-live")?.textContent ?? ""
          return stop && live.includes(turn)
        }),
      { pane: css.pane, turn: activity },
    )
    if (!showing) throw new CannotRun("the open turn left the pane before the removal")
    await page.evaluate((pane) => {
      window.__heldTurn = null
      window.addEventListener(
        "click",
        (event) => {
          const target = event.target instanceof Element ? event.target : null
          const removal = target?.closest(
            "[data-session-action='archive'], [data-delete-action='confirm']",
          )
          if (!removal) return
          requestAnimationFrame(() => {
            window.__heldTurn = [...document.querySelectorAll(pane)].map((item) => ({
              label: item.getAttribute("aria-label"),
              stop:
                item.querySelector("button.desktop-send")?.getAttribute("aria-label") ??
                "",
              live: item.querySelector(".workspace-live")?.textContent ?? "",
            }))
          })
        },
        true,
      )
    }, css.pane)
    await showSessionRows(page, layout)
    row = await sessionRowForRemoval(page, title)
    await row.hover()
    const archive = row.locator('[data-session-action="archive"]')
    if ((await archive.count()) > 0) await archive.click()
    else {
      await row.click({ button: "right" })
      await page.getByRole("menuitem", { name: "Delete…" }).click()
      await page.locator('[data-delete-action="confirm"]').click()
    }
    await page.waitForFunction(() => window.__heldTurn !== null)
    const sample = await page.evaluate(() => window.__heldTurn)
    await settled(page)
    await frames(page, 4)
    const after = await page.locator(css.pane).count()
    const failures = []
    const kept = sample?.find((item) => item.live.includes(activity))
    if (!sample) failures.push("the removal did not sample the next frame")
    else if (!kept)
      failures.push(`the next frame has no running turn: ${JSON.stringify(sample)}`)
    else {
      if (kept.stop !== "Stop")
        failures.push(`the held box offers ${kept.stop} while the turn is still showing`)
      if (kept.label !== title)
        failures.push(`the held box is labelled ${kept.label}, was ${title}`)
    }
    if (after !== opened - 1)
      failures.push(
        `after the box goes, ${after} panes remain; the removal started from ${opened}`,
      )
    return { sample, title, before, opened, after, failures }
  },
}

await main(meta, async ({ options, rep, url }) => {
  const only = options.only ? options.list(options.only) : checks
  const sizes = options.choices("sizes").map((s) => {
    const [width, height] = s.split("x").map(Number)
    return { width, height }
  })
  await withEngines(options, rep, async (engine, browser) => {
    for (const layout of options.layouts)
      for (const size of sizes)
        for (const name of only) {
          const base = { engine, layout, size: `${size.width}x${size.height}` }
          if (layout !== "columns" && sessionListChecks.includes(name)) {
            rep.add({
              ...base,
              name,
              skipped: "no session list in this layout",
              failures: [],
            })
            continue
          }
          await attempt(rep, { ...base, name }, async () => {
            const opened = await openPage(browser, {
              url,
              layout,
              ...size,
            })
            try {
              await need(opened.page, css.pane, "a pane")
              return await body[name]({ page: opened.page, layout, size })
            } finally {
              await opened.close()
            }
          })
        }
  })
})
