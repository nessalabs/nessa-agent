import { css, keys, names } from "../lib/selectors.mjs"
import { join } from "node:path"
import { connectApp, waitFor } from "../lib/gateway-stack.mjs"
import { INSTANCE, closeSettings } from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "outsideKeys",
  default: 1,
  what: "a key made in Settings › Apps › Outside apps: its secret is shown once, the outside dashboard example signs in with it and reads only what it may, and Revoke stops the dashboard for good",
  after: 285,
}

/**
 * outsideKey: a key made in Settings › Apps › Outside apps: its secret
 * is shown once and gone after Done; the outside dashboard example
 * signs in with it, sees the gateway healthy and is refused the chat
 * list its key does not allow; Revoke in Settings stops the dashboard,
 * which never connects again
 */
export default async function outsideKeyStep(run, step, failures) {
  const page = run.page
  const name = `o${step.index}s${run.knobs.seed}`
  const typed = `${name} ${"🦊".repeat(60)}`
  const { register } = await import("tsx/esm/api")
  register()
  const { Dashboard } =
    await import("../../../../packages/nessa-client/examples/outside-dashboard/dashboard.ts")
  let secret
  await run.exclusive(async () => {
    if (!(await page.$(css.settings))) await page.keyboard.press(keys.settings)
    await page.locator(css.settingsCategory, { hasText: names.workspaceSettings }).click()
    await page.locator(css.settingsTab, { hasText: names.installedApps }).click()
    await page.locator("[data-outside-key-open]").click({ timeout: 10_000 })
    await page.locator("[data-outside-key-name]").fill(typed)
    await page.locator("[data-outside-key-make]").click()
    const shown = page.locator("[data-outside-key-secret]")
    secret = await shown
      .innerText({ timeout: 10_000 })
      .catch(() => failures.push("making a key showed no secret"))
    if (run.evidence)
      await page.screenshot({
        path: join(run.evidence, `outside-key-${run.engine}-made.png`),
      })
    await page.locator("[data-outside-key-done]").click()
    if (await shown.count()) failures.push("the key's secret is still shown after Done")
    await page
      .locator("[data-outside-key]", { hasText: name })
      .waitFor({ timeout: 10_000 })
      .catch(() => failures.push("the new key is not listed"))
    await closeSettings(page)
  })
  if (typeof secret !== "string" || secret === "") return

  let opened = 0
  const dashboard = new Dashboard(
    (key) => {
      opened += 1
      return connectApp(run.stack.gateway, `${INSTANCE}-outside`, key)
    },
    () => 3,
  )
  await dashboard.connect(secret)
  const linked = await dashboard.summary()
  if (linked.link !== "connected" || linked.nessa?.healthy !== true)
    failures.push(`the dashboard linked with its key says ${JSON.stringify(linked)}`)
  if (linked.nessa?.chats !== undefined)
    failures.push("a key that may only check health listed chats")

  await run.exclusive(async () => {
    if (!(await page.$(css.settings))) await page.keyboard.press(keys.settings)
    await page.locator(css.settingsCategory, { hasText: names.workspaceSettings }).click()
    await page.locator(css.settingsTab, { hasText: names.installedApps }).click()
    const row = page.locator("[data-outside-key]", { hasText: name })
    await row.locator("[data-outside-key-revoke]").click({ timeout: 10_000 })
    await row
      .waitFor({ state: "detached", timeout: 10_000 })
      .catch(() => failures.push("the revoked key is still listed"))
    await closeSettings(page)
  })
  const stopped = await waitFor(
    async () => ((await dashboard.summary()).link === "stopped" ? true : null),
    20_000,
  )
  if (!stopped)
    failures.push(
      `after Revoke the dashboard says ${JSON.stringify(await dashboard.summary())}`,
    )
  await dashboard.connect(secret)
  if (opened !== 1) failures.push("the dashboard connected again with a revoked key")
  dashboard.disconnect()
}
