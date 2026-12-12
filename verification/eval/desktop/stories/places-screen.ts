import assert from "node:assert/strict"
import type { Page } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { createChatInWindow } from "../pages/workspace.ts"

async function screen(page: Page) {
  return page.evaluate(() => {
    const workspace = document.querySelector<HTMLElement>("[data-workspace]")
    const panel = document.querySelector<HTMLElement>("#workspace-panel")
    const cover = document.querySelector<HTMLElement>('[data-cover="place-view"]')
    const sidebar = document.querySelector<HTMLElement>(".workspace-sidebar")
    return {
      view:
        document.querySelector(".sidebar-view-toggle")?.getAttribute("data-view") ?? null,
      place: cover?.getAttribute("data-place") ?? null,
      page: workspace?.dataset.page ?? null,
      sidebar: workspace?.dataset.sidebar ?? null,
      titlebar: Array.from(
        document.querySelectorAll(".workspace-titlebar button[aria-label]"),
        (button) => (button.getAttribute("aria-label") ?? "").replace(/ \(.*\)$/, ""),
      ),
      panelOpen: workspace?.dataset.panel ?? null,
      panelVisible: panel ? getComputedStyle(panel).visibility : null,
      coverLeft: cover ? Math.round(cover.getBoundingClientRect().left) : null,
      coverRight: cover ? Math.round(cover.getBoundingClientRect().right) : null,
      sidebarRight: sidebar ? Math.round(sidebar.getBoundingClientRect().right) : null,
      windowWidth: window.innerWidth,
    }
  })
}

const frames = (page: Page) =>
  page.evaluate(
    () =>
      new Promise<void>((resolve) =>
        requestAnimationFrame(() => requestAnimationFrame(() => resolve())),
      ),
  )

export default story(
  {
    rule: "SIDEBAR-002",
    scenario: "places-keeps-its-screen",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const window = await people.owner.window("chromium")
    const page = window.page
    await page.setViewportSize({ width: 1440, height: 900 })
    await createChatInWindow(
      page,
      client,
      agent,
      "places screen chat",
      "places ready",
      abort,
    )

    const until = (
      test: (now: Awaited<ReturnType<typeof screen>>) => boolean,
      what: string,
    ) => waitFor(() => screen(page), test, abort, what)
    const onDevices = (now: Awaited<ReturnType<typeof screen>>) =>
      now.view === "places" && now.place === "devices" && now.page === "true"

    await page.getByRole("button", { name: /^Show Panel/ }).click()
    await until((now) => now.panelOpen === "open", "the right panel open on Tasks")

    await page.locator(".sidebar-view-toggle").click()
    const entered = await until(onDevices, "Devices in front")
    assert.deepEqual(entered.titlebar, ["Hide Sidebar"])
    assert.equal(entered.panelVisible, "hidden")
    assert.ok(
      entered.coverRight !== null && entered.coverRight >= entered.windowWidth - 24,
    )
    assert.ok(
      entered.coverLeft !== null && entered.coverLeft >= (entered.sidebarRight ?? 0),
    )

    await page.getByRole("button", { name: /^Hide Sidebar/ }).click()
    const hidden = await until(
      (now) => now.sidebar === "closed" && onDevices(now),
      "Devices kept with the sidebar hidden",
    )
    assert.deepEqual(hidden.titlebar, ["Show Sidebar"])
    await page.getByRole("button", { name: /^Show Sidebar/ }).click()
    await until(
      (now) => now.sidebar === "open" && onDevices(now),
      "Devices kept with the sidebar shown",
    )

    await page.waitForFunction(
      () =>
        document
          .getAnimations()
          .filter(
            (animation) =>
              animation.playState === "running" &&
              animation.effect?.getTiming().iterations !== Infinity,
          ).length === 0,
    )
    const before = await screen(page)
    const edge = page.locator('[role="separator"][aria-label="Resize Sidebar"]')
    const box = await edge.boundingBox()
    assert.ok(box)
    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2)
    await page.mouse.down()
    await page.mouse.move(box.x + 60, box.y + box.height / 2, { steps: 6 })
    await page.mouse.up()
    await until(
      (now) =>
        now.sidebarRight !== null && now.sidebarRight > (before.sidebarRight ?? 0) + 30,
      "the sidebar dragged wider",
    )
    await frames(page)
    await until(onDevices, "Devices kept after dragging the sidebar's edge")

    await page.setViewportSize({ width: 700, height: 760 })
    await until((now) => now.windowWidth === 700, "the window narrowed")
    await frames(page)
    const narrow = await until(onDevices, "Devices kept in a narrow window")
    console.log("NARROW", JSON.stringify(narrow))
    assert.equal(narrow.sidebar, "open")
    await page.setViewportSize({ width: 1440, height: 900 })
    await until((now) => now.windowWidth === 1440, "the window widened")
    await frames(page)
    await until(onDevices, "Devices kept when the window widens again")

    await page.keyboard.press("ControlOrMeta+Alt+KeyB")
    await frames(page)
    const declined = await until(onDevices, "Devices kept after the panel's key")
    assert.equal(declined.panelOpen, "open")
    assert.equal(declined.panelVisible, "hidden")

    await page.locator(".sidebar-view-toggle").click()
    const back = await until(
      (now) => now.view === "tasks" && now.page === null,
      "Tasks back by the mark",
    )
    assert.equal(back.panelOpen, "open")
    assert.equal(back.panelVisible, "visible")
    assert.ok(back.titlebar.some((label) => label.startsWith("Hide Panel")))
    assert.deepEqual(window.errors(), [])
  },
)
