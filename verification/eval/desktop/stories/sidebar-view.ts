import assert from "node:assert/strict"
import type { Page } from "playwright"
import { gateway, mock, openSettings, story, waitFor } from "../../src/index.ts"
import { closeSettings, settingsPanel } from "../../src/window-settings.ts"
import { chatRow } from "../pages/rows.ts"
import {
  LIGHTS_END,
  createChatInWindow,
  sendAndExpectReply,
  titlebarStart,
} from "../pages/workspace.ts"

async function sidebarState(page: Page) {
  return page.evaluate(() => {
    const toggle = document.querySelector(".sidebar-view-toggle")
    const lit = (tile: string) => {
      const rect = toggle?.querySelector(`.${tile}`)
      return rect ? getComputedStyle(rect).fill !== "none" : false
    }
    const content = document.querySelector(".workspace-content")
    const tasks = document.querySelector(".workspace-sidebar-tasks") as HTMLElement | null
    return {
      view: toggle?.getAttribute("data-view") ?? null,
      pressed: toggle?.getAttribute("aria-pressed") ?? null,
      lit: ["tile-a", "tile-b", "tile-c", "tile-d"].filter(lit),
      tasksMounted: tasks !== null,
      tasksHidden: tasks?.hidden ?? null,
      places: Array.from(document.querySelectorAll(".sidebar-place")).map((row) => ({
        name: row.textContent?.trim() ?? "",
        current: row.getAttribute("aria-current"),
      })),
      cover:
        document.querySelector('[data-cover="place-view"]')?.getAttribute("data-place") ??
        null,
      covered: content?.hasAttribute("inert") ?? null,
      studio:
        document
          .querySelector('.desktop-identity-button[aria-label="nessa Studio Settings"]')
          ?.textContent?.trim() ?? null,
    }
  })
}

export default story(
  {
    rule: "SIDEBAR-001",
    scenario: "sidebar-flips-between-tasks-and-places",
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
      "open sidebar test chat",
      "sidebar ready",
      abort,
    )

    const seen = await page.evaluate(() => ({
      rail:
        document.querySelector(
          ".side-rail, .side-rail-toggle, .side-rail-studio, [data-rail-item], [data-cover='rail-view']",
        ) !== null,
      mode:
        (document.querySelector(".workspace-window") as HTMLElement | null)?.dataset
          .rail ?? null,
      workspace: document.querySelector("[data-workspace]")?.getBoundingClientRect().left,
    }))
    assert.equal(seen.rail, false)
    assert.equal(seen.mode, null)
    assert.equal(seen.workspace, 0)

    const at = await titlebarStart(page)
    assert.ok(Math.abs(at.control - at.inset) <= 0.5 && at.control >= LIGHTS_END)

    await openSettings(page, abort, "Advanced")
    const experimental = page
      .locator(".settings-tabs")
      .getByRole("tab", { name: "Experimental", exact: true })
    if ((await experimental.count()) > 0) await experimental.click()
    assert.equal(
      await page.locator(`${settingsPanel} [data-setting="side-rail"]`).count(),
      0,
    )
    await closeSettings(page, abort)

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

    const waitState = (expected: Readonly<Record<string, unknown>>, what: string) =>
      waitFor(
        () => sidebarState(page),
        (now) =>
          Object.entries(expected).every(
            ([key, value]) =>
              JSON.stringify((now as Record<string, unknown>)[key]) ===
              JSON.stringify(value),
          ),
        abort,
        what,
      )

    await waitState(tasksView, "sidebar on Tasks")
    await page.locator(".sidebar-view-toggle").click()
    await waitState(placesView, "sidebar on Places")
    await page.locator('[data-devices-action="add"]').waitFor()
    await page.locator(".sidebar-view-toggle").click()
    await waitState(tasksView, "sidebar back on Tasks")

    await page.locator(".sidebar-view-toggle").click()
    await waitState(placesView, "sidebar on Places again")

    const panelToggle = page.getByRole("button", { name: /^(Show|Hide) Panel/ })
    await panelToggle.click()
    await waitState(tasksView, "panel toggle to flip sidebar back to Tasks")
    const panelShown = await page.getByRole("button", { name: /^Hide Panel/ }).count()
    if (panelShown > 0) {
      const inert = await page.evaluate(
        () => document.querySelector("#workspace-panel")?.closest("[inert]") !== null,
      )
      assert.equal(inert, false)
    }
    await panelToggle.click()

    await page.locator(".sidebar-view-toggle").click()
    await waitState(placesView, "sidebar on Places before Agents overview")
    await page.keyboard.press("ControlOrMeta+Shift+KeyA")
    await waitState(
      { view: "tasks", tasksHidden: false, cover: null },
      "Agents overview to flip sidebar back to Tasks",
    )
    await page.keyboard.press("Escape")

    await chatRow(page, chatId).first().click()
    await sendAndExpectReply(
      page,
      agent,
      "after sidebar flip",
      "sidebar flip answered",
      abort,
    )
    assert.deepEqual(window.errors(), [])
  },
)
