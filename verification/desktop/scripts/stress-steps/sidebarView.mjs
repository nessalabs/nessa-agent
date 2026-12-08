import { css, keys, names, selectorFor } from "../lib/selectors.mjs"
import {
  openPlace,
  openStressConversation,
  showTasks,
} from "../lib/stress-conversation.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"
import { closeSettings } from "../lib/stress-shared.mjs"
import { LIGHTS_END, titlebarStart } from "../lib/stress-shared/desktop.mjs"
import replyStep from "./reply.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "sidebarViews",
  default: 1,
  what: "times the window is checked for no side rail (no rail, toggle or data-rail, the workspace at the window's edge, the titlebar's controls past the lights, no switch in Settings) and nessa's mark flips the sidebar to Places — Tasks hidden but mounted, Devices the one row, its page covering the inert content, the lit tile moved, \"nessa Studio\" unchanged — and back; the Agents overview from Places turns it back to Tasks; a message is still answered",
  shuffled: 280,
}

/**
 * sidebarView: the window draws no side rail (no rail, toggle or
 * data-rail, the workspace at the window's edge, the titlebar's
 * controls past the lights, no side rail switch in Settings);
 * nessa's mark at the sidebar's foot flips it to Places — Tasks
 * kept mounted but hidden, Devices the one row, its page a
 * cover over the content, which is inert, the lit tile moved,
 * "nessa Studio" unchanged — and back to Tasks; the panel
 * shown or hidden from the titlebar, and the Agents overview,
 * opened from Places turn the sidebar back to Tasks;
 * a message is still answered
 */
export default async function sidebarViewStep(run, step, failures) {
  await run.exclusive(async () => {
    const page = run.page
    const seen = await page.evaluate(
      ({ frame, workspace }) => ({
        rail:
          document.querySelector(
            ".side-rail, .side-rail-toggle, .side-rail-studio, [data-rail-item], [data-cover='rail-view']",
          ) !== null,
        mode: document.querySelector(frame)?.dataset.rail ?? null,
        workspace: document.querySelector(workspace)?.getBoundingClientRect().left,
      }),
      { frame: css.workspaceWindow, workspace: css.workspace },
    )
    if (seen.rail) failures.push("the window still draws the side rail or its toggle")
    if (seen.mode !== null) failures.push(`the window says data-rail=${seen.mode}`)
    if (seen.workspace !== 0)
      failures.push(`the workspace starts at ${seen.workspace}, not the window's edge`)
    const at = await titlebarStart(page)
    if (Math.abs(at.control - at.inset) > 0.5 || at.control < LIGHTS_END)
      failures.push(
        `the titlebar's first control starts at ${at.control}, not past the lights at ${at.inset}`,
      )
    if (!(await page.$(css.settings))) await page.keyboard.press(keys.settings)
    await page.locator(css.settingsCategory, { hasText: names.advanced }).click()
    const tab = page.locator(css.settingsTab, { hasText: names.experimental })
    if (await tab.count()) await tab.click()
    if (await page.locator(selectorFor.settingRow("side-rail")).count())
      failures.push("Settings › Advanced › Experimental still offers the side rail")
    await closeSettings(page)
    // The mark flips the sidebar to Places, and Devices' page covers the content.
    const sidebarState = () =>
      page.evaluate(
        ({ mark, tasks, place, cover, studio }) => {
          const toggle = document.querySelector(mark)
          const lit = (tile) => {
            const rect = toggle?.querySelector(`.${tile}`)
            return rect ? getComputedStyle(rect).fill !== "none" : false
          }
          const content = document.querySelector(".workspace-content")
          return {
            view: toggle?.getAttribute("data-view") ?? null,
            pressed: toggle?.getAttribute("aria-pressed") ?? null,
            lit: ["tile-a", "tile-b", "tile-c", "tile-d"].filter(lit),
            tasksMounted: document.querySelector(tasks) !== null,
            tasksHidden: document.querySelector(tasks)?.hidden ?? null,
            places: [...document.querySelectorAll(place)].map((row) => ({
              name: row.textContent?.trim(),
              current: row.getAttribute("aria-current"),
            })),
            cover: document.querySelector(cover)?.getAttribute("data-place") ?? null,
            covered: content?.hasAttribute("inert") ?? null,
            studio: document.querySelector(studio)?.textContent?.trim() ?? null,
          }
        },
        {
          mark: css.sidebarViewToggle,
          tasks: css.sidebarTasks,
          place: css.sidebarPlace,
          cover: css.placeView,
          studio: css.studio,
        },
      )
    const want = (label, now, expected) => {
      for (const [key, value] of Object.entries(expected))
        if (JSON.stringify(now[key]) !== JSON.stringify(value))
          failures.push(
            `${label}: ${key} is ${JSON.stringify(now[key])}, not ${JSON.stringify(value)}`,
          )
    }
    const tasksView = {
      view: "tasks",
      pressed: "false",
      lit: ["tile-b"],
      tasksMounted: true,
      tasksHidden: false,
      places: [],
      cover: null,
      covered: false,
      studio: "nessa Studio",
    }
    const placesView = {
      view: "places",
      pressed: "true",
      lit: ["tile-c"],
      tasksMounted: true,
      tasksHidden: true,
      places: [{ name: "Devices", current: "page" }],
      cover: "devices",
      covered: true,
      studio: "nessa Studio",
    }
    const settled = async (expected) => {
      await waitFor(async () => {
        const now = await sidebarState(page)
        return Object.entries(expected).every(
          ([key, value]) => JSON.stringify(now[key]) === JSON.stringify(value),
        )
      }, 5_000)
      return sidebarState(page)
    }
    want("on Tasks", await settled(tasksView), tasksView)
    await openPlace(page, names.devicesPlace)
    want("on Places", await settled(placesView), placesView)
    await page.locator(css.devicesAddAction).waitFor({ timeout: 15_000 })
    await page.locator(css.sidebarViewToggle).click()
    want("back on Tasks", await settled(tasksView), tasksView)
    // The mark again: Places opens on the place left.
    await page.locator(css.sidebarViewToggle).click()
    want("on Places again", await settled(placesView), placesView)
    // The panel shown or hidden from the titlebar changes what the place
    // covers, so the sidebar turns back to Tasks with the panel in reach.
    const panelToggle = page.getByRole("button", { name: /^(Show|Hide) Panel/ })
    await panelToggle.click()
    want("after the panel toggled", await settled(tasksView), tasksView)
    const panelInReach = await page.evaluate(
      () => document.querySelector("#workspace-panel")?.closest("[inert]") ?? null,
    )
    // A hidden panel is inert by itself, so only a shown one is asked.
    const panelShown = await page.getByRole("button", { name: /^Hide Panel/ }).count()
    if (panelShown && panelInReach !== null)
      failures.push("the panel shown from Places stayed under the place's cover")
    await panelToggle.click()
    await page.locator(css.sidebarViewToggle).click()
    want("on Places after the panel", await settled(placesView), placesView)
    // Whatever comes in front of the workspace turns the sidebar back to Tasks.
    await page.keyboard.press(keys.overview)
    // The overview covers the content itself, so only the sidebar is asked.
    const overview = { view: "tasks", tasksHidden: false, cover: null }
    want("after the Agents overview", await settled(overview), overview)
    await page.keyboard.press("Escape")
    await showTasks(page)
    await openStressConversation(page, run.main.id, run.main.title)
    if (failures.length) return
    await replyStep(run, step, failures)
  })
}
