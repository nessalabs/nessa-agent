import { motionSwitch, overviewFold } from "../lib/see-through.mjs"
import { selectorFor } from "../lib/selectors.mjs"
import { leaveTerminalSettings } from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "seeThroughs",
  default: 1,
  what: "times nothing a cover hides shows through it, sampled on every frame: Settings › Appearance › Motion switched from Reduced to Full, Reduced, System and Full keeps Settings opaque and replays no entrance on what is shown, and ⌘B folding and unfolding the sidebar under the Agents overview keeps what the overview covers under it",
  after: 210,
}

/**
 * seeThrough: nothing a cover hides shows through it, sampled on every
 * frame (`lib/see-through.mjs`): Settings › Appearance ›
 * Motion from Reduced to Full, Reduced, System and Full keeps
 * Settings opaque and replays no entrance on what is already
 * shown, and the choice is put back as it was; with the Agents
 * overview up, ⌘B folds and unfolds the sidebar and what the
 * overview covers stays under it on every frame
 */
// A window-only step: covers are drawn by the window, and the gateway's
// view has nothing of them to agree with.
export default async function seeThroughStep(run, step, failures) {
  await run.exclusive(async () => {
    const page = run.page
    const motionBefore = await page.evaluate(() =>
      localStorage.getItem("nessa.desktop.motion"),
    )
    try {
      failures.push(...(await motionSwitch(page)))
    } finally {
      // As it was: the choice stored before, or System where none was.
      const label = { full: "Full", reduced: "Reduced" }[motionBefore] ?? "System"
      await page
        .locator(`${selectorFor.settingRow("animations")}`)
        .getByText(label, { exact: true })
        .click()
        .catch(() => failures.push(`Motion could not be put back to ${label}`))
      await leaveTerminalSettings(page)
    }
    const motionAfter = await page.evaluate(() =>
      localStorage.getItem("nessa.desktop.motion"),
    )
    if ((motionAfter ?? "system") !== (motionBefore ?? "system"))
      failures.push(`Motion was left at ${motionAfter}, not ${motionBefore ?? "system"}`)
    failures.push(...(await overviewFold(page)))
    if ((await page.locator(".workspace-overview-layer[data-open]").count()) > 0)
      failures.push("Escape did not leave the Agents overview after the folds")
  })
}
