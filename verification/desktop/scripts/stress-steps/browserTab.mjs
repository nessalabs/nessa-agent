import { css } from "../lib/selectors.mjs"
import { windowRead } from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "browserTabs",
  default: 1,
  what: "browser tabs opened in the focused conversation, hidden and restored with the right panel, then closed while the agent reads the same window",
  after: 270,
}

export default async function browserTabStep(run, step, failures) {
  await run.exclusive(async () => {
    const page = run.page
    const panel = page.locator("#workspace-panel")
    const showing = async () => (await panel.getAttribute("aria-hidden")) === null
    const wasOpen = await showing()
    const pane = page.locator(css.focusedPane)
    await pane.getByRole("button", { name: "Pane Actions", exact: true }).click()
    await page.getByRole("menuitem", { name: "Open Browser Tab" }).click()
    const field = panel.getByRole("textbox", { name: "Web address" })
    await field.waitFor({ state: "visible" })
    const tab = panel.getByRole("tab", { name: "Browser", selected: true, exact: true })
    const id = await tab.getAttribute("id")
    try {
      // The native spec checks page paint. This conversation checks what the
      // person and their agent see as the same open tab is hidden and closed.
      const read = (label, holds) =>
        windowRead(run, run.main.id, step, label, failures, (said) =>
          holds(said.windows?.[0]?.panel),
        )
      const opened = await read(
        "browser tab open",
        (p) => p?.open === "open" && p.front?.plugin === "desktop-browser",
      )
      if (!opened) return
      const widget = opened.windows[0].panel.front
      await page.keyboard.press("Meta+Alt+KeyB")
      await field.waitFor({ state: "hidden" })
      if (
        !(await read(
          "browser tab hidden",
          (p) => p?.open === "closed" && p.front?.id === widget.id,
        ))
      )
        return
      await page.keyboard.press("Meta+Alt+KeyB")
      await field.waitFor({ state: "visible" })
      if ((await tab.getAttribute("id")) !== id)
        failures.push("showing the panel returned to another browser tab")
      await tab.focus()
      await page.keyboard.press("Delete")
      await field.waitFor({ state: "hidden" })
      await read(
        "browser tab closed",
        (p) => p?.open === "open" && !p.tabs.some((t) => t.id === widget.id),
      )
    } finally {
      if ((await showing()) !== wasOpen) await page.keyboard.press("Meta+Alt+KeyB")
    }
  })
}
